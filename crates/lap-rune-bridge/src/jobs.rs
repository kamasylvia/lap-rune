use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub enum JobKind {
    AiEmbed,
    FaceIndex,
}

pub struct JobSpec {
    pub kind: JobKind,
    pub db_path: PathBuf,
    pub items: Vec<(i64, PathBuf)>,
    pub cancel_after: Option<usize>,
    pub vision_model: PathBuf,
    pub det_model: PathBuf,
    pub emb_model: PathBuf,
}

#[derive(Clone, Debug)]
pub struct JobState {
    pub kind: &'static str,
    pub total: usize,
    pub done: usize,
    pub stored: usize,
    pub discarded: usize,
    pub cancelled: bool,
    pub finished: bool,
    pub phase: String,
    pub error: Option<String>,
    pub elapsed_ms: u128,
}

#[derive(Clone)]
pub struct JobHandle {
    state: Arc<Mutex<JobState>>,
    cancel: Arc<AtomicBool>,
}

impl JobHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_finished(&self) -> bool {
        self.state.lock().map(|s| s.finished).unwrap_or(true)
    }

    pub fn summary(&self) -> String {
        let Ok(state) = self.state.lock() else {
            return "state unavailable".to_string();
        };
        let error = state
            .error
            .as_ref()
            .map(|e| format!(" error={e:?}"))
            .unwrap_or_default();
        format!(
            "kind={} phase={:?} done={}/{} stored={} discarded={} cancelled={} finished={} elapsed_ms={}{}",
            state.kind,
            state.phase,
            state.done,
            state.total,
            state.stored,
            state.discarded,
            state.cancelled,
            state.finished,
            state.elapsed_ms,
            error
        )
    }
}

pub fn spawn(spec: JobSpec) -> JobHandle {
    let kind_name = match spec.kind {
        JobKind::AiEmbed => "ai-embed",
        JobKind::FaceIndex => "face-index",
    };
    let state = Arc::new(Mutex::new(JobState {
        kind: kind_name,
        total: spec.items.len(),
        done: 0,
        stored: 0,
        discarded: 0,
        cancelled: false,
        finished: false,
        phase: "starting".to_string(),
        error: None,
        elapsed_ms: 0,
    }));
    let cancel = Arc::new(AtomicBool::new(false));
    let handle = JobHandle {
        state: state.clone(),
        cancel: cancel.clone(),
    };
    std::thread::spawn(move || {
        let started = Instant::now();
        let result = match spec.kind {
            JobKind::AiEmbed => run_ai_embed(&spec, &state, &cancel),
            JobKind::FaceIndex => run_face_index(&spec, &state, &cancel),
        };
        if let Ok(mut s) = state.lock() {
            s.elapsed_ms = started.elapsed().as_millis();
            s.finished = true;
            if let Err(error) = result {
                s.error = Some(error);
                if s.phase != "cancelled" {
                    s.phase = "error".to_string();
                }
            } else if !s.cancelled {
                s.phase = "done".to_string();
            }
        }
    });
    handle
}

fn should_cancel(spec: &JobSpec, state: &Mutex<JobState>, cancel: &AtomicBool) -> bool {
    if cancel.load(Ordering::SeqCst) {
        return true;
    }
    if let Some(limit) = spec.cancel_after {
        let done = state.lock().map(|s| s.done).unwrap_or(0);
        if done >= limit {
            cancel.store(true, Ordering::SeqCst);
            return true;
        }
    }
    false
}

fn run_ai_embed(
    spec: &JobSpec,
    state: &Mutex<JobState>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut results: Vec<(i64, Vec<f32>)> = Vec::new();
    for (file_id, path) in &spec.items {
        if should_cancel(spec, state, cancel) {
            if let Ok(mut s) = state.lock() {
                s.cancelled = true;
                s.discarded = results.len();
                s.phase = "cancelled".to_string();
            }
            return Ok(());
        }
        if let Ok(mut s) = state.lock() {
            s.phase = format!("embed {file_id}");
        }
        let embedding =
            crate::ai::embed_image_clip(&spec.vision_model, path).map_err(|e| e.to_string())?;
        results.push((*file_id, embedding));
        if let Ok(mut s) = state.lock() {
            s.done += 1;
        }
        // Yield between inference calls so a UI cancel is observed promptly.
        std::thread::yield_now();
    }
    if should_cancel(spec, state, cancel) {
        if let Ok(mut s) = state.lock() {
            s.cancelled = true;
            s.discarded = results.len();
            s.phase = "cancelled".to_string();
        }
        return Ok(());
    }
    let stored = lap_core::store_file_embeddings_batch(&spec.db_path, &results)
        .map_err(|e| format!("commit embeddings: {e}"))?;
    if let Ok(mut s) = state.lock() {
        s.stored = stored;
        s.phase = "done".to_string();
    }
    Ok(())
}

fn run_face_index(
    spec: &JobSpec,
    state: &Mutex<JobState>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut rows: Vec<(i64, String, Vec<f32>)> = Vec::new();
    for (file_id, path) in &spec.items {
        if should_cancel(spec, state, cancel) {
            if let Ok(mut s) = state.lock() {
                s.cancelled = true;
                s.discarded = rows.len();
                s.phase = "cancelled".to_string();
            }
            return Ok(());
        }
        if let Ok(mut s) = state.lock() {
            s.phase = format!("detect {file_id}");
        }
        let faces = crate::ai::detect_faces_retinaface(&spec.det_model, path)
            .map_err(|e| format!("detect faces {file_id}: {e}"))?;
        for face in faces {
            let score = crate::ai::face_blur_score(path, &face)
                .map_err(|e| format!("blur score {file_id}: {e}"))?;
            if face.confidence < crate::ai::MIN_FACE_CONFIDENCE || score < crate::ai::MIN_BLUR_SCORE {
                continue;
            }
            let embedding = crate::ai::embed_face_mobilefacenet(&spec.emb_model, path, &face)
                .map_err(|e| format!("embed face {file_id}: {e}"))?;
            let bbox = format!(
                "{{\"x\":{:.2},\"y\":{:.2},\"width\":{:.2},\"height\":{:.2},\"confidence\":{:.4}}}",
                face.x, face.y, face.width, face.height, face.confidence
            );
            rows.push((*file_id, bbox, embedding));
        }
        if let Ok(mut s) = state.lock() {
            s.done += 1;
        }
        std::thread::yield_now();
    }
    if should_cancel(spec, state, cancel) {
        if let Ok(mut s) = state.lock() {
            s.cancelled = true;
            s.discarded = rows.len();
            s.phase = "cancelled".to_string();
        }
        return Ok(());
    }
    let stored = lap_core::store_faces_batch(&spec.db_path, &rows)
        .map_err(|e| format!("commit faces: {e}"))?;
    if let Ok(mut s) = state.lock() {
        s.stored = stored;
        s.phase = "done".to_string();
    }
    Ok(())
}

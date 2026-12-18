//! Minimal CLIP inference path matching Lap `t_ai.rs` preprocessing.

use ndarray::{Array, Array4};
use ort::{inputs, session::Session, value::Value};
use std::path::Path;

pub fn embed_text_clip(
    model_path: &Path,
    tokenizer_path: &Path,
    text: &str,
) -> Result<Vec<f32>, String> {
    let tokenizer = tokenizers::Tokenizer::from_file(tokenizer_path)
        .map_err(|e| format!("load tokenizer {}: {}", tokenizer_path.display(), e))?;
    let encoding = tokenizer
        .encode(text, true)
        .map_err(|e| format!("tokenize text: {e}"))?;
    let ids: Vec<i64> = encoding.get_ids().iter().map(|&v| v as i64).collect();
    let mask: Vec<i64> = encoding
        .get_attention_mask()
        .iter()
        .map(|&v| v as i64)
        .collect();
    let mut session = Session::builder()
        .map_err(|e| format!("session builder: {e}"))?
        .commit_from_file(model_path)
        .map_err(|e| format!("load model {}: {}", model_path.display(), e))?;
    let ids_arr = Array::from_shape_vec((1, ids.len()), ids)
        .map_err(|e| format!("input_ids shape: {e}"))?;
    let mask_arr = Array::from_shape_vec((1, mask.len()), mask)
        .map_err(|e| format!("attention_mask shape: {e}"))?;
    let ids_val = Value::from_array(ids_arr).map_err(|e| format!("ids tensor: {e}"))?;
    let mask_val = Value::from_array(mask_arr).map_err(|e| format!("mask tensor: {e}"))?;
    let uses_mask = session.inputs.iter().any(|input| input.name == "attention_mask");
    let outputs = if uses_mask {
        session.run(inputs![
            "input_ids" => ids_val,
            "attention_mask" => mask_val,
        ])
    } else {
        session.run(inputs!["input_ids" => ids_val])
    }
    .map_err(|e| format!("text inference: {e}"))?;
    let (embedding, first_token_only) = if let Some(vals) = outputs.get("pooler_output") {
        (vals, false)
    } else if let Some(vals) = outputs.get("text_embeds") {
        (vals, false)
    } else if let Some(vals) = outputs.get("last_hidden_state") {
        (vals, true)
    } else {
        (&outputs[0], true)
    };
    let (shape, data) = embedding
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("extract tensor: {e}"))?;
    if first_token_only && shape.len() >= 3 {
        let hidden = shape.last().copied().unwrap_or(0) as usize;
        if hidden > 0 && data.len() >= hidden {
            return Ok(data[..hidden].to_vec());
        }
    }
    Ok(data.to_vec())
}

pub const MIN_FACE_CONFIDENCE: f32 = 0.65;
pub const MIN_BLUR_SCORE: f32 = 200.0;

/// Variance of Laplacian (Lap `calculate_blur_score`): Welford online variance
/// over a grayscale image of width x height pixels.
pub fn variance_of_laplacian(width: u32, height: u32, luma: &[u8]) -> f32 {
    if width < 3 || height < 3 || luma.len() < (width * height) as usize {
        return 0.0;
    }
    let mut count = 0usize;
    let mut mean = 0.0f32;
    let mut m2 = 0.0f32;
    let at = |x: u32, y: u32| luma[(y * width + x) as usize] as i16;
    for y in 1..(height - 1) {
        for x in 1..(width - 1) {
            let p = at(x, y);
            let val = (at(x, y - 1) + at(x, y + 1) + at(x - 1, y) + at(x + 1, y) - 4 * p) as f32;
            count += 1;
            let delta = val - mean;
            mean += delta / count as f32;
            let delta2 = val - mean;
            m2 += delta * delta2;
        }
    }
    if count < 2 { 0.0 } else { m2 / count as f32 }
}

pub fn face_blur_score(image_path: &Path, bbox: &FaceBox) -> Result<f32, String> {
    let img = image::open(image_path)
        .map_err(|e| format!("open image {}: {}", image_path.display(), e))?;
    let x = bbox.x.max(0.0) as u32;
    let y = bbox.y.max(0.0) as u32;
    let w = bbox.width.min(img.width() as f32 - bbox.x) as u32;
    let h = bbox.height.min(img.height() as f32 - bbox.y) as u32;
    if w < 3 || h < 3 {
        return Ok(0.0);
    }
    let crop = img.crop_imm(x, y, w, h).to_luma8();
    let (cw, ch) = crop.dimensions();
    Ok(variance_of_laplacian(cw, ch, crop.as_raw()))
}

#[derive(Debug, Clone)]
pub struct FaceBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub confidence: f32,
}

fn iou(a: &FaceBox, b: &FaceBox) -> f32 {
    let x1 = a.x.max(b.x);
    let y1 = a.y.max(b.y);
    let x2 = (a.x + a.width).min(b.x + b.width);
    let y2 = (a.y + a.height).min(b.y + b.height);
    let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
    let union = a.width * a.height + b.width * b.height - inter;
    if union <= 0.0 { 0.0 } else { inter / union }
}

fn nms(mut boxes: Vec<FaceBox>, threshold: f32) -> Vec<FaceBox> {
    boxes.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<FaceBox> = Vec::new();
    for b in boxes {
        if keep.iter().all(|k| iou(&b, k) <= threshold) {
            keep.push(b);
        }
    }
    keep
}

pub fn detect_faces_retinaface(model_path: &Path, image_path: &Path) -> Result<Vec<FaceBox>, String> {
    let mut session = Session::builder()
        .map_err(|e| format!("session builder: {e}"))?
        .commit_from_file(model_path)
        .map_err(|e| format!("load detector {}: {}", model_path.display(), e))?;
    let img = image::open(image_path)
        .map_err(|e| format!("open image {}: {}", image_path.display(), e))?;
    let original_width = img.width() as f32;
    let original_height = img.height() as f32;
    let max_dim = original_width.max(original_height);
    let target_size = if max_dim < 640.0 {
        (max_dim as u32).div_ceil(32) * 32
    } else {
        640
    };
    let scale = target_size as f32 / max_dim;
    let new_w = (original_width * scale).round() as u32;
    let new_h = (original_height * scale).round() as u32;
    let rgb_buf = img
        .resize_exact(new_w, new_h, image::imageops::FilterType::Triangle)
        .into_rgb8();
    let mut array: Array4<f32> = Array::zeros((1, 3, target_size as usize, target_size as usize));
    for (x, y, pixel) in rgb_buf.enumerate_pixels() {
        array[[0, 0, y as usize, x as usize]] = (pixel[2] as f32 - 127.5) / 128.0;
        array[[0, 1, y as usize, x as usize]] = (pixel[1] as f32 - 127.5) / 128.0;
        array[[0, 2, y as usize, x as usize]] = (pixel[0] as f32 - 127.5) / 128.0;
    }
    let input_value = Value::from_array(array).map_err(|e| format!("detector input: {e}"))?;
    let outputs = session
        .run(inputs!["input.1" => input_value])
        .map_err(|e| format!("detector inference: {e}"))?;
    let strides = [8u32, 16, 32];
    let min_sizes = [[16u32, 32], [64, 128], [256, 512]];
    let indices = [(0usize, 3usize), (1, 4), (2, 5)];
    let confidence_threshold = 0.6f32;
    let mut all = Vec::new();
    for (i, &stride) in strides.iter().enumerate() {
        let (score_idx, box_idx) = indices[i];
        let (_, scores_data) = outputs[score_idx]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("scores stride {stride}: {e}"))?;
        let (_, boxes_data) = outputs[box_idx]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("boxes stride {stride}: {e}"))?;
        let feature = target_size / stride;
        let mut anchors = Vec::new();
        for y in 0..feature {
            for x in 0..feature {
                for _ in 0..min_sizes[i].len() {
                    anchors.push((x as f32 * stride as f32, y as f32 * stride as f32));
                }
            }
        }
        let inv_x = original_width / new_w as f32;
        let inv_y = original_height / new_h as f32;
        for (j, (ax, ay)) in anchors.iter().enumerate() {
            let score = scores_data[j];
            if score < confidence_threshold {
                continue;
            }
            let l = boxes_data[j * 4];
            let t = boxes_data[j * 4 + 1];
            let r = boxes_data[j * 4 + 2];
            let b = boxes_data[j * 4 + 3];
            let x1 = (ax - l * stride as f32) * inv_x;
            let y1 = (ay - t * stride as f32) * inv_y;
            let x2 = (ax + r * stride as f32) * inv_x;
            let y2 = (ay + b * stride as f32) * inv_y;
            all.push(FaceBox {
                x: x1,
                y: y1,
                width: x2 - x1,
                height: y2 - y1,
                confidence: score,
            });
        }
    }
    Ok(nms(all, 0.4))
}

pub fn embed_face_mobilefacenet(
    model_path: &Path,
    image_path: &Path,
    bbox: &FaceBox,
) -> Result<Vec<f32>, String> {
    let img = image::open(image_path)
        .map_err(|e| format!("open image {}: {}", image_path.display(), e))?;
    let padding = 0.2f32;
    let x = (bbox.x - bbox.width * padding).max(0.0) as u32;
    let y = (bbox.y - bbox.height * padding).max(0.0) as u32;
    let w = (bbox.width * (1.0 + 2.0 * padding)) as u32;
    let h = (bbox.height * (1.0 + 2.0 * padding)) as u32;
    let max_x = (x + w).min(img.width());
    let max_y = (y + h).min(img.height());
    if max_x <= x || max_y <= y {
        return Err("invalid face crop".to_string());
    }
    let crop = img
        .crop_imm(x, y, max_x - x, max_y - y)
        .resize_exact(112, 112, image::imageops::FilterType::Triangle)
        .into_rgb8();
    let mut array: Array4<f32> = Array::zeros((1, 3, 112, 112));
    for (cx, cy, pixel) in crop.enumerate_pixels() {
        array[[0, 0, cy as usize, cx as usize]] = (pixel[0] as f32 - 127.5) / 128.0;
        array[[0, 1, cy as usize, cx as usize]] = (pixel[1] as f32 - 127.5) / 128.0;
        array[[0, 2, cy as usize, cx as usize]] = (pixel[2] as f32 - 127.5) / 128.0;
    }
    let mut session = Session::builder()
        .map_err(|e| format!("session builder: {e}"))?
        .commit_from_file(model_path)
        .map_err(|e| format!("load embedding model {}: {}", model_path.display(), e))?;
    let input = Value::from_array(array).map_err(|e| format!("face input: {e}"))?;
    let outputs = session
        .run(inputs!["input.1" => input])
        .map_err(|e| format!("face embedding inference: {e}"))?;
    let (_, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("face embedding tensor: {e}"))?;
    let norm = data.iter().map(|v| v * v).sum::<f32>().sqrt();
    if !norm.is_finite() || norm <= f32::EPSILON {
        return Err("invalid face embedding norm".to_string());
    }
    Ok(data.iter().map(|v| v / norm).collect())
}

pub fn embed_image_clip(model_path: &Path, image_path: &Path) -> Result<Vec<f32>, String> {
    let mut session = Session::builder()
        .map_err(|e| format!("session builder: {e}"))?
        .commit_from_file(model_path)
        .map_err(|e| format!("load model {}: {}", model_path.display(), e))?;
    let img = image::open(image_path)
        .map_err(|e| format!("open image {}: {}", image_path.display(), e))?
        .resize_exact(224, 224, image::imageops::FilterType::Triangle);
    let rgb = img.to_rgb8();
    let mean = [0.48145466f32, 0.4578275, 0.40821073];
    let std = [0.26862954f32, 0.261_302_6, 0.275_777_1];
    let mut array: Array4<f32> = Array::zeros((1, 3, 224, 224));
    for (x, y, pixel) in rgb.enumerate_pixels() {
        array[[0, 0, y as usize, x as usize]] = (pixel[0] as f32 / 255.0 - mean[0]) / std[0];
        array[[0, 1, y as usize, x as usize]] = (pixel[1] as f32 / 255.0 - mean[1]) / std[1];
        array[[0, 2, y as usize, x as usize]] = (pixel[2] as f32 / 255.0 - mean[2]) / std[2];
    }
    let input = Value::from_array(array).map_err(|e| format!("input tensor: {e}"))?;
    let outputs = session
        .run(inputs!["pixel_values" => input])
        .map_err(|e| format!("vision inference: {e}"))?;
    let embedding = outputs
        .get("pooler_output")
        .or_else(|| outputs.get("image_embeds"))
        .unwrap_or(&outputs[0]);
    let (_, data) = embedding
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("extract tensor: {e}"))?;
    Ok(data.to_vec())
}

#[cfg(test)]
mod tests {
    use super::variance_of_laplacian;

    #[test]
    fn blur_score_rejects_flat_and_accepts_edges() {
        let flat = vec![128u8; 16 * 16];
        assert_eq!(variance_of_laplacian(16, 16, &flat), 0.0);
        let mut checker = vec![0u8; 16 * 16];
        for y in 0..16 {
            for x in 0..16 {
                checker[y * 16 + x] = if (x + y) % 2 == 0 { 255 } else { 0 };
            }
        }
        let score = variance_of_laplacian(16, 16, &checker);
        assert!(score > 200.0, "checker blur score {score}");
    }
}

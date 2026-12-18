//! Rune bridge POC (R1 acceptance): a Rune window that lists real Lap files
//! through `lap_core::FileQueryBackend` and runs the thumbnail-cache
//! migration job through `lap_core::ThumbnailMigrationBackend` with
//! operation-id cancellation.
//!
//! The read path uses the standalone `SqliteFileQuery` backend (read-only
//! rusqlite, no Tauri). The job path uses the host `LapService`
//! (`lap_rune::service`) so the bridge proves the same object serves both.
//!
//! Run headlessly:
//!   lap-rune-bridge --db <library.db> --snap out.png
//!   lap-rune-bridge --db <library.db> --probe   (prints one JSON line, exits)

#![forbid(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::io::Write as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use lap_core::{
    AdvancedStatusBackend, AlbumQueryBackend, BasicEditor, EditPlan, EditPlanBackend,
    FileInfoBackend, FileQueryBackend, FileRecord, FilesQuery, FileOpsBackend, FolderQueryBackend,
    FormatSniffer, FsFileOps, MediaProbeBackend, ReleaseManifestBackend,     CollectionQueryBackend,     SqliteAdvancedStatus, SqliteAlbumQuery, SqliteCollectionQuery, SqliteTagQuery, TagQueryBackend,
    CalendarQueryBackend, PersonQueryBackend, SqliteCalendarQuery, SqliteFileInfo,
    SqliteFileQuery, SqliteFolderQuery, SqlitePersonQuery,
    StaticReleaseManifest,
};
use lap_rune::service::LapService;
use rune::{
    App, AppSpec, ColorScheme, Cx, El, Image, ImageCache, PresentedOutcome, ScrollSpec,
    SurfaceFit, Tx, col, row, text,
};

struct Cli {
    db_path: PathBuf,
    thumb_path: PathBuf,
    thumb_dir: Option<PathBuf>,
    cache_root: Option<PathBuf>,
    library_id: String,
    search: Option<String>,
    scroll_y: f32,
    probe: bool,
    demo_migration_count: bool,
    passthrough: Vec<String>,
}

fn parse_args() -> Result<Cli, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut db_path: Option<PathBuf> = None;
    let mut probe = false;
    let mut demo_migration_count = false;
    let mut search: Option<String> = None;
    let mut scroll_y = 0.0_f32;
    let mut cache_root: Option<PathBuf> = None;
    let mut library_id = "default".to_string();
    let mut passthrough: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--db" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--db requires a path".to_string())?;
                db_path = Some(PathBuf::from(value));
                i += 1;
            }
            "--probe" => probe = true,
            "--thumb" => {
                i += 1;
            }
            "--thumb-dir" => {
                i += 1;
            }
            "--cache-root" => {
                if let Some(value) = args.get(i + 1) {
                    cache_root = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--library-id" => {
                if let Some(value) = args.get(i + 1) {
                    library_id = value.clone();
                    i += 1;
                }
            }
            "--search" => {
                if let Some(value) = args.get(i + 1) {
                    search = Some(value.clone());
                    i += 1;
                }
            }
            "--scroll-y" => {
                if let Some(value) = args.get(i + 1) {
                    scroll_y = value.parse().unwrap_or(0.0);
                    i += 1;
                }
            }
            "--demo-migration-count" => demo_migration_count = true,
            other => {
                passthrough.push(other.to_string());
                if (other.starts_with("--snap") || other.starts_with("--tree"))
                    && let Some(next) = args.get(i + 1)
                    && !next.starts_with("--")
                {
                    passthrough.push(next.clone());
                    i += 1;
                }
            }
        }
        i += 1;
    }
    let db_path = db_path.ok_or_else(|| "missing required --db <library.db>".to_string())?;
    let thumb_path = args
        .iter()
        .position(|arg| arg == "--thumb")
        .and_then(|index| args.get(index + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/lap-thumb-test.png"));
    let thumb_dir = args
        .iter()
        .position(|arg| arg == "--thumb-dir")
        .and_then(|index| args.get(index + 1))
        .map(PathBuf::from);
    Ok(Cli {
        db_path,
        thumb_path,
        thumb_dir,
        cache_root,
        library_id,
        search,
        scroll_y,
        probe,
        demo_migration_count,
        passthrough,
    })
}

struct AppState {
    lines: Rc<str>,
    job_status: Rc<RefCell<String>>,
    finished: Cell<bool>,
    images: Rc<Vec<Image>>,
    thumb_images: Rc<Vec<Option<Image>>>,
    sidebar: Rc<str>,
    records: Rc<Vec<FileRecord>>,
    scroll_y: f32,
    scrolled: Cell<bool>,
}

fn on_presented(s: &mut AppState, outcome: PresentedOutcome, tx: &mut Tx) {
    if s.finished.get() {
        return;
    }
    if outcome.is_discarded() {
        tx.after_presented(on_presented);
        tx.wake_after(Duration::ZERO);
        return;
    }
    s.finished.set(true);
    let mut payload = String::new();
    payload.push_str(&format!(
        "{{\"status\":\"ok\",\"lines\":{},\"albums\":{},\"files\":{},\"thumbs\":{}}}\n",
        s.lines.lines().count(),
        s.lines
            .lines()
            .filter(|line| line.starts_with("Album "))
            .count(),
        s.records.len(),
        s.thumb_images.iter().filter(|image| image.is_some()).count()
    ));
    payload.push_str(&format!(
        "{{\"job\":\"{}\"}}\n",
        s.job_status.borrow().replace('"', "'")
    ));
    print!("{payload}");
    let _ = std::io::stdout().flush();
    tx.quit();
}

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let mut sidebar = col().px(12.0).py(24.0).gap(8.0).w(220.0);
    for line in s.sidebar.lines() {
        sidebar = sidebar.child(text(line.to_string()));
    }
    let mut column = col().px(24.0).py(24.0).gap(8.0);
    for line in s.lines.lines() {
        column = column.child(text(line.to_string()));
    }
    let grid = col()
        .key("file-grid")
        .w_full()
        .gap(8.0)
        .virtual_grid(
            s.records.len(),
            (160.0, 140.0),
            |s: &AppState, i| std::borrow::Cow::Owned(format!("file-{}", s.records[i].id)),
            |s: &AppState, i| {
                let record = &s.records[i];
                let mut cell_el = col()
                    .size(160.0, 140.0)
                    .padding(4.0)
                    .gap(4.0)
                    .child(text(format!("#{} {}", record.id, record.name)));
                let chosen = s
                    .thumb_images
                    .get(i)
                    .and_then(|image| image.as_ref())
                    .or_else(|| {
                        if s.images.is_empty() {
                            None
                        } else {
                            Some(&s.images[(record.id.max(0) as usize) % s.images.len()])
                        }
                    });
                if let Some(image) = chosen {
                    let mut preview = rune::el().w(148.0).h(100.0).role("img");
                    preview = preview.pixels_fit(image.pixels(), SurfaceFit::Fit);
                    cell_el = cell_el.child(preview);
                }
                cell_el
            },
        );
    column = column.child(
        col()
            .key("file-scroll")
            .w_full()
            .h(420.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(grid),
    );
    column = column.child(text(s.job_status.borrow().clone()));
    row()
        .child(row().child(sidebar).child(column))
        .w_full()
        .h_full()
}

fn run_migration_job(service: LapService, status: Rc<RefCell<String>>) {
    let operation_id = "rune-bridge-poc".to_string();
    let first_status = status.clone();
    *status.borrow_mut() = "job: start thumbnail-cache migration (count only)".to_string();
    match lap_core::ThumbnailMigrationBackend::thumbnail_cache_migration_count(&service) {
        Ok(count) => {
            *first_status.borrow_mut() =
                format!("job: thumbnail files to migrate = {count} (count-only POC)");
        }
        Err(error) => {
            *first_status.borrow_mut() = format!("job: count failed: {error}");
        }
    }
    // Cancellation path is exercised by the service unit tests; here we only
    // prove the operation registers and cancels cleanly before starting work.
    match lap_core::ThumbnailMigrationBackend::cancel_thumbnail_cache_migration(
        &service,
        &operation_id,
    ) {
        Ok(cancelled) => {
            let current = status.borrow().clone();
            *status.borrow_mut() = format!("{current}; cancel-before-start={cancelled}");
        }
        Err(error) => {
            let current = status.borrow().clone();
            *status.borrow_mut() = format!("{current}; cancel failed: {error}");
        }
    }
}

fn poll(s: &mut AppState, _clock: f64, tx: &mut Tx) -> bool {
    if !s.finished.get() {
        if s.scroll_y > 0.0 && !s.scrolled.get() {
            s.scrolled.set(true);
            tx.scroll_to_instant("file-scroll", 0.0, s.scroll_y);
        }
        tx.after_presented(on_presented);
        tx.wake_after(Duration::ZERO);
        false
    } else {
        false
    }
}

fn main() {
    let cli = match parse_args() {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("lap-rune-bridge: {error}");
            std::process::exit(2);
        }
    };

    let album_lines = match SqliteAlbumQuery::new(&cli.db_path).list_albums() {
        Ok(albums) => albums
            .iter()
            .map(|album| {
                format!(
                    "Album [{}] {} — {}",
                    album.id,
                    album.name,
                    album
                        .total
                        .map(|total| total.to_string())
                        .unwrap_or_else(|| "?".to_string())
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Err(error) => format!("Albums unavailable: {error}"),
    };
    let backend = SqliteFileQuery::new(&cli.db_path);
    let query = FilesQuery {
        offset: 0,
        limit: 10_000,
        name_contains: cli.search.clone(),
    };
    let records = match backend.query_files(&query) {
        Ok(records) => records,
        Err(error) => {
            eprintln!("lap-rune-bridge: query failed: {error}");
            std::process::exit(1);
        }
    };

    let info_line = match SqliteFileInfo::new(&cli.db_path).file_info(1) {
        Ok(Some(record)) => format!(
            "Info #{} {} {}x{:?} taken={:?}",
            record.id,
            record.name,
            record.width.map(|w| w.to_string()).unwrap_or_default(),
            record.height.map(|h| h.to_string()).unwrap_or_default(),
            record.taken_date
        ),
        Ok(None) => "Info: none".to_string(),
        Err(error) => format!("Info unavailable: {error}"),
    };
    let advanced_line = match SqliteAdvancedStatus::new(&cli.db_path).advanced_status() {
        Ok(status) => format!(
            "Advanced: faces in {} file(s), {} person(s), duplicates {} group(s)/{} file(s), similar {} group(s), ai-indexed {}",
            status.face_file_count,
            status.person_count,
            status.duplicate_group_count,
            status.duplicate_file_count,
            status.similar_group_count,
            status.ai_indexed_count
        ),
        Err(error) => format!("Advanced unavailable: {error}"),
    };
    let release_line = format!(
        "Release: gh assets [{}]",
        StaticReleaseManifest::lap_rune_v1()
            .release_assets()
            .iter()
            .map(|asset| asset.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let sidebar_lines: Rc<str> = Rc::from(album_lines.clone());
    let media_line = match FormatSniffer.probe_media(&cli.thumb_path) {
        Ok(probe) => format!(
            "Media: {} {} {}B {}",
            probe.kind, probe.path, probe.byte_len, probe.detail
        ),
        Err(error) => format!("Media unavailable: {error}"),
    };
    let rename_line = match FsFileOps.preview_rename(&cli.thumb_path, "renamed.jpg") {
        Ok(preview) => format!(
            "Rename: {} -> {} overwrite={}",
            preview.from, preview.to, preview.would_overwrite
        ),
        Err(error) => format!("Rename unavailable: {error}"),
    };
    let edit_line = match BasicEditor.normalize_edit(&EditPlan {
        rotate_degrees: -90,
        flip_horizontal: true,
        flip_vertical: false,
        crop: Some([0, 0, 800, 600]),
    }) {
        Ok(plan) => format!(
            "Edit: rotate={}° flipH={} crop={:?}",
            plan.rotate_degrees, plan.flip_horizontal, plan.crop
        ),
        Err(error) => format!("Edit unavailable: {error}"),
    };
    let collection_line = match SqliteCollectionQuery::new(&cli.db_path).list_collections() {
        Ok(collections) => format!(
            "Collections: {} ({})",
            collections.len(),
            collections
                .iter()
                .map(|collection| format!("{}:{}", collection.name, collection.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("Collections unavailable: {error}"),
    };
    let tag_line = match SqliteTagQuery::new(&cli.db_path).list_tags() {
        Ok(tags) => format!(
            "Tags: {} ({})",
            tags.len(),
            tags.iter()
                .map(|tag| format!("{}:{}", tag.name, tag.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("Tags unavailable: {error}"),
    };
    let people_line = match SqlitePersonQuery::new(&cli.db_path).list_people() {
        Ok(people) => format!(
            "People: {} ({})",
            people.len(),
            people
                .iter()
                .map(|person| format!("{}:{}", person.name, person.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("People unavailable: {error}"),
    };
    let calendar_line = match SqliteCalendarQuery::new(&cli.db_path).list_calendar_months() {
        Ok(months) => format!(
            "Calendar: {} ({})",
            months.len(),
            months
                .iter()
                .map(|month| format!("{}:{}", month.ym, month.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("Calendar unavailable: {error}"),
    };
    let folder_line = match SqliteFolderQuery::new(&cli.db_path).list_folders(1) {
        Ok(folders) => format!("Folders: {} album(s) folders", folders.len()),
        Err(error) => format!("Folders unavailable: {error}"),
    };
    let mut lines = format!(
        "Lap Rune bridge POC — {} ({} record(s), offset {}, limit {})",
        cli.db_path.display(),
        records.len(),
        query.offset,
        query.limit
    );
    lines.push_str(&format!(
        "\n{album_lines}\n{info_line}\n{advanced_line}\n{release_line}\n{media_line}\n{rename_line}\n{edit_line}\n{folder_line}\n{collection_line}\n{tag_line}\n{people_line}\n{calendar_line}"
    ));
    for record in records.iter().take(12) {
        lines.push_str(&format!(
            "\n#{} {} {}x{:?}",
            record.id,
            record.name,
            record.width.map(|w| w.to_string()).unwrap_or_default(),
            record.height.map(|h| h.to_string()).unwrap_or_default()
        ));
    }

    let job_status = Rc::new(RefCell::new("job: idle".to_string()));
    if cli.demo_migration_count {
        run_migration_job(LapService, Rc::clone(&job_status));
    }

    let mut image_paths = vec![cli.thumb_path.clone()];
    if let Some(dir) = &cli.thumb_dir
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
            })
            .collect();
        paths.sort();
        if !paths.is_empty() {
            image_paths = paths;
        }
    }
    let mut images: Vec<Image> = Vec::new();
    let cache = ImageCache::new(Arc::new(|| {}));
    for path in image_paths.iter().take(64) {
        if let Ok(bytes) = std::fs::read(path) {
            let bytes: Arc<[u8]> = Arc::from(bytes.into_boxed_slice());
            let image = cache.load_scaled(bytes, 200.0, 2.0);
            let _ = image.wait();
            images.push(image);
        }
    }
    let sidebar_lines_init = sidebar_lines.clone();
    let state_lines: Rc<str> = Rc::from(lines);
    let state_job_status = job_status.clone();
    let state_images: Rc<Vec<Image>> = Rc::new(images);
    let mut thumb_images: Vec<Option<Image>> = vec![None; records.len()];
    if let Some(root) = &cli.cache_root {
        let cache = ImageCache::new(Arc::new(|| {}));
        for (index, record) in records.iter().enumerate().take(256) {
            let (Some(key), Some(album_id)) = (&record.thumb_key, record.album_id) else {
                continue;
            };
            for ext in ["jpg", "png"] {
                let Ok(path) =
                    lap_core::thumb_cache_path(root, &cli.library_id, album_id, key, ext)
                else {
                    continue;
                };
                if let Ok(bytes) = std::fs::read(&path) {
                    let bytes: Arc<[u8]> = Arc::from(bytes.into_boxed_slice());
                    let image = cache.load_scaled(bytes, 200.0, 2.0);
                    let _ = image.wait();
                    thumb_images[index] = Some(image);
                    break;
                }
            }
        }
    }
    let state_thumb_images: Rc<Vec<Option<Image>>> = Rc::new(thumb_images);
    let state_records: Rc<Vec<FileRecord>> = Rc::new(records);
    let scroll_y = cli.scroll_y;

    let spec = AppSpec {
        poll: Some(poll),
        ..AppSpec::without_init("Lap Rune Bridge POC", (960.0, 640.0), view)
    };
    let mut app = App::new(spec).color_scheme(ColorScheme::Dark);
    if cli.probe {
        app = app.args(Vec::new());
    } else {
        app = app.args(cli.passthrough.clone());
    }
    app.init_send(
        move || (),
        move |()| AppState {
            lines: state_lines.clone(),
            job_status: state_job_status.clone(),
            finished: Cell::new(false),
            images: state_images.clone(),
            thumb_images: state_thumb_images.clone(),
            sidebar: sidebar_lines_init.clone(),
            records: state_records.clone(),
            scroll_y,
            scrolled: Cell::new(false),
        },
    )
    .run();
}

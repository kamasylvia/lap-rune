/// Baseline Lap-compatible catalog schema for Lap Rune's isolated default library.
/// Mirrors the tables/columns Lap's read paths and the Rune bridge edit/dialog paths expect
/// (schema version 28). Only used to bootstrap an empty library under the fork's own app-support dir.
pub const EMPTY_LIBRARY_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS albums (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    path TEXT NOT NULL,
    created_at INTEGER,
    modified_at INTEGER,
    display_order_id INTEGER,
    cover_file_id INTEGER,
    description TEXT,
    indexed INTEGER DEFAULT 0,
    total INTEGER DEFAULT 0,
    skipped_count INTEGER NOT NULL DEFAULT 0,
    skipped_size INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    failed_size INTEGER NOT NULL DEFAULT 0,
    merged_count INTEGER NOT NULL DEFAULT 0,
    merged_size INTEGER NOT NULL DEFAULT 0,
    last_scan_time INTEGER DEFAULT 0,
    file_types INTEGER NOT NULL DEFAULT 7,
    small_image_filter INTEGER NOT NULL DEFAULT 0,
    excluded_folders TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_albums_name ON albums(name);
CREATE INDEX IF NOT EXISTS idx_albums_path ON albums(path);
CREATE TABLE IF NOT EXISTS afolders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    album_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    path TEXT NOT NULL,
    created_at INTEGER,
    modified_at INTEGER,
    is_favorite INTEGER,
    is_excluded_from_search INTEGER NOT NULL DEFAULT 0,
    has_subfolders INTEGER,
    inode INTEGER
);
CREATE TABLE IF NOT EXISTS afiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    folder_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    name_pinyin TEXT,
    size INTEGER NOT NULL DEFAULT 0,
    file_type INTEGER,
    format_label TEXT,
    created_at INTEGER,
    modified_at INTEGER,
    inode INTEGER,
    taken_date INTEGER,
    width INTEGER,
    height INTEGER,
    duration INTEGER,
    icc_profile TEXT,
    color_space TEXT,
    bit_depth INTEGER,
    is_favorite INTEGER,
    rating INTEGER NOT NULL DEFAULT 0,
    culling_flag INTEGER NOT NULL DEFAULT 0,
    rotate INTEGER,
    comments TEXT,
    has_tags INTEGER,
    has_faces INTEGER DEFAULT 0,
    e_make TEXT,
    e_model TEXT,
    e_lens_make TEXT,
    e_lens_model TEXT,
    e_date_time TEXT,
    e_exposure_bias TEXT,
    e_exposure_time TEXT,
    e_f_number TEXT,
    e_focal_length TEXT,
    e_iso_speed TEXT,
    e_flash TEXT,
    e_orientation INTEGER,
    e_title TEXT,
    e_headline TEXT,
    e_description TEXT,
    e_artist TEXT,
    e_copyright TEXT,
    e_software TEXT,
    gps_latitude REAL,
    gps_longitude REAL,
    gps_altitude REAL,
    geo_name TEXT,
    geo_admin1 TEXT,
    geo_admin2 TEXT,
    geo_cc TEXT,
    embeds BLOB,
    last_scan_time INTEGER DEFAULT 0,
    content_identifier TEXT,
    media_subtype TEXT,
    live_photo_video_id INTEGER,
    motion_photo_offset INTEGER,
    cloud_only INTEGER NOT NULL DEFAULT 0,
    metadata_pending INTEGER NOT NULL DEFAULT 0,
    e_sublocation TEXT,
    e_city TEXT,
    e_state TEXT,
    e_country TEXT,
    e_country_code TEXT,
    FOREIGN KEY (folder_id) REFERENCES afolders(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_afiles_folder_id ON afiles(folder_id);
CREATE INDEX IF NOT EXISTS idx_afiles_name ON afiles(name);
CREATE INDEX IF NOT EXISTS idx_afiles_file_type ON afiles(file_type);
CREATE INDEX IF NOT EXISTS idx_afiles_taken_date ON afiles(taken_date);
CREATE TABLE IF NOT EXISTS athumbs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id INTEGER,
    error_code INTEGER,
    thumb_data BLOB,
    thumb_key TEXT,
    thumb_mtime INTEGER,
    thumb_size INTEGER,
    updated_at INTEGER
);
CREATE INDEX IF NOT EXISTS idx_athumbs_file_id ON athumbs(file_id);
CREATE TABLE IF NOT EXISTS atags (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT,
    parent_id INTEGER,
    source TEXT
);
CREATE TABLE IF NOT EXISTS afile_tags (
    file_id INTEGER,
    tag_id INTEGER,
    PRIMARY KEY (file_id, tag_id)
);
CREATE TABLE IF NOT EXISTS acollections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT,
    sort_order INTEGER DEFAULT 0,
    created_at INTEGER,
    updated_at INTEGER
);
CREATE TABLE IF NOT EXISTS acollections_files (
    collection_id INTEGER,
    file_id INTEGER,
    added_at INTEGER,
    PRIMARY KEY (collection_id, file_id)
);
CREATE TABLE IF NOT EXISTS persons (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT,
    cover_face_id INTEGER,
    thumbnail BLOB,
    created_at INTEGER
);
CREATE TABLE IF NOT EXISTS faces (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id INTEGER,
    bbox TEXT,
    embedding BLOB,
    person_id INTEGER,
    created_at INTEGER
);
CREATE TABLE IF NOT EXISTS file_hashes (
    file_id INTEGER,
    hash TEXT,
    file_size INTEGER,
    mtime INTEGER,
    computed_at INTEGER
);
CREATE TABLE IF NOT EXISTS duplicate_groups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    hash TEXT,
    file_size INTEGER,
    file_count INTEGER,
    total_size INTEGER,
    reviewed INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER
);
CREATE TABLE IF NOT EXISTS duplicate_group_items (
    group_id INTEGER,
    file_id INTEGER,
    is_keep INTEGER NOT NULL DEFAULT 0,
    is_selected INTEGER NOT NULL DEFAULT 0,
    score REAL DEFAULT 0,
    PRIMARY KEY (group_id, file_id)
);
CREATE TABLE IF NOT EXISTS folder_scan_state (
    folder_id INTEGER PRIMARY KEY,
    scanner TEXT,
    version INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER
);
CREATE TABLE IF NOT EXISTS similarity_scans (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scope_key TEXT NOT NULL UNIQUE,
    source_version INTEGER NOT NULL,
    status TEXT NOT NULL,
    file_count INTEGER NOT NULL DEFAULT 0,
    group_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    completed_at INTEGER
);
CREATE TABLE IF NOT EXISTS similarity_groups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scan_id INTEGER NOT NULL,
    representative_file_id INTEGER NOT NULL,
    file_count INTEGER NOT NULL,
    latest_taken_date INTEGER NOT NULL DEFAULT 0,
    min_score REAL NOT NULL DEFAULT 0,
    max_score REAL NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS similarity_group_items (
    group_id INTEGER NOT NULL,
    file_id INTEGER NOT NULL,
    score REAL NOT NULL,
    is_keep INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (group_id, file_id)
);
CREATE TABLE IF NOT EXISTS axmp_tag_paths (
    kind INTEGER,
    path TEXT,
    tag_id INTEGER
);
CREATE TABLE IF NOT EXISTS axmp_imports (
    file_id INTEGER,
    fingerprint TEXT,
    dirty INTEGER NOT NULL DEFAULT 0
);
PRAGMA user_version = 28;
"#;

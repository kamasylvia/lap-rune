use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("lap-rune-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn setup_fake_home(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let home = root.join("home");
    let official = root.join("official");
    let official_cache = official.join("thumbs");
    fs::create_dir_all(home.join("Library/Application Support/com.julyx10.lap")).unwrap();
    fs::create_dir_all(&official_cache).unwrap();
    let official_db = official.join("default.db");
    lap_core::initialize_empty_library_db(&official_db).unwrap();
    fs::write(official_cache.join("canary.jpg"), b"official-cache").unwrap();
    let config = format!(
        "{{\"current_library_id\":\"default\",\"db_storage_dir\":\"{}\",\"thumbnail_cache_dir\":\"{}\"}}",
        official.display(),
        official_cache.display()
    );
    fs::write(
        home.join("Library/Application Support/com.julyx10.lap/app-config.json"),
        config,
    )
    .unwrap();
    (home, official_db, official_cache)
}

fn run_bin(home: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_lap-rune-bridge"))
        .args(args)
        .env("HOME", home)
        .env_remove("LAP_RUNE_SETTINGS_FILE")
        .env_remove("LR_CACHE")
        .env_remove("LAP_RUNE_RESOURCES_DIR")
        .env_remove("LAP_RUNE_ALLOW_LIVE_FS")
        .env_remove("LAP_RUNE_FS_SANDBOX_ROOT")
        .output()
        .unwrap()
}

#[test]
fn default_launch_uses_isolated_fork_library_and_never_touches_official_files() {
    let root = temp_root("default-isolation");
    let (home, official_db, official_cache) = setup_fake_home(&root);
    let official_db_before = fs::read(&official_db).unwrap();
    let official_cache_before = fs::read(official_cache.join("canary.jpg")).unwrap();
    let official_cfg_path = home.join("Library/Application Support/com.julyx10.lap/app-config.json");
    let official_cfg_before = fs::read(&official_cfg_path).unwrap();

    let out = run_bin(&home, &["--config-op", "resolve-db"]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let fork_root = home.join("Library/Application Support/com.kamasylvia.lap-rune");
    let expected_db = fork_root.join("libraries/default.db");
    let expected_cache = fork_root.join("thumbnail-cache");
    assert!(stdout.contains(&expected_db.display().to_string()), "{stdout}");
    assert!(!stdout.contains(&official_db.display().to_string()), "{stdout}");

    let settings = fs::read_to_string(fork_root.join("settings.json")).unwrap();
    let db_text = expected_db.display().to_string();
    let cache_text = expected_cache.display().to_string();
    assert!(settings.contains("library_path"), "{settings}");
    assert!(settings.contains("db_storage_dir"), "{settings}");
    assert!(settings.contains("thumbnail_cache_dir"), "{settings}");
    assert!(settings.matches(&db_text).count() >= 2, "{settings}");
    assert!(settings.contains(&cache_text), "{settings}");
    assert!(expected_db.is_file());
    assert_eq!(fs::read(&official_db).unwrap(), official_db_before);
    assert_eq!(fs::read(official_cache.join("canary.jpg")).unwrap(), official_cache_before);
    assert_eq!(fs::read(&official_cfg_path).unwrap(), official_cfg_before);

    // Explicit official selection copies read-only into the fork's own directory.
    let out = run_bin(
        &home,
        &["--ignore-saved-library", "--db", official_db.to_str().unwrap(), "--config-op", "resolve-db"],
    );
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("copied official Lap library read-only"));
    let imported = fork_root.join("libraries/official-import.db");
    assert!(imported.is_file());
    assert_eq!(fs::read(&official_db).unwrap(), official_db_before);
    assert_eq!(fs::read(official_cache.join("canary.jpg")).unwrap(), official_cache_before);
    let _ = fs::remove_dir_all(&root);
}

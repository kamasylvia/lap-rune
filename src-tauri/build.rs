/**
 * project: Lap
 * author:  julyx10
 * date:    2024-08-08
 */
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    write_build_info();
    build_clipboard_shims();

    // build tauri
    tauri_build::build();
}

/// writes the build information to a file
fn write_build_info() {
    let out_dir = env::var("OUT_DIR").unwrap();
    let dest_path = Path::new(&out_dir).join("build_info.rs");

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Time went backwards");
    // This intentionally records the real build time for About/version
    // metadata, so Cargo will rewrite build_info.rs on each build.
    let timestamp = now.as_secs();
    let commit_hash = current_git_commit_hash().unwrap_or_default();

    let mut formatted = String::new();
    write!(
        &mut formatted,
        "pub const BUILD_UNIX_TIME: u64 = {};\npub const GIT_COMMIT_HASH: &str = {:?};",
        timestamp, commit_hash
    )
    .unwrap();

    fs::write(dest_path, formatted).unwrap();
}

fn current_git_commit_hash() -> Option<String> {
    println!("cargo:rerun-if-changed=../.git/HEAD");
    println!("cargo:rerun-if-changed=../.git/refs/heads");
    println!("cargo:rerun-if-changed=../.git/packed-refs");

    let output = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let hash = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (!hash.is_empty()).then_some(hash)
}

/// Native clipboard shims for formats that must be published together.
/// (LibRaw/libheif/libjpeg builds moved to the Tauri-free `lap-native` crate.)
fn build_clipboard_shims() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        println!("cargo:rerun-if-changed=src/pasteboard.mm");
        cc::Build::new()
            .file("src/pasteboard.mm")
            .compile("lap_pasteboard");
        println!("cargo:rustc-link-lib=framework=AppKit");
    } else if target_os == "linux" {
        println!("cargo:rerun-if-changed=src/clipboard_linux.c");
        let gtk = pkg_config::Config::new()
            .probe("gtk+-3.0")
            .expect("gtk+-3.0 is required to build the Linux clipboard shim");
        let mut build = cc::Build::new();
        build.file("src/clipboard_linux.c");
        for include_path in gtk.include_paths {
            build.include(include_path);
        }
        build.compile("lap_clipboard");
    }
}

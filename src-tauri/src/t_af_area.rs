//! Tauri command wrapper around `lap-native::af_area` (Tauri-free parser).
pub use lap_native::af_area::{AfArea, read_af_areas};

#[tauri::command]
pub async fn get_af_areas(file_path: String) -> Result<Vec<AfArea>, String> {
    tauri::async_runtime::spawn_blocking(move || read_af_areas(&file_path))
        .await
        .map_err(|e| e.to_string())
}

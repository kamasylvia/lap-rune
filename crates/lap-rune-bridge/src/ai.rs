//! Minimal CLIP inference path matching Lap `t_ai.rs` preprocessing.

use ndarray::{Array, Array4};
use ort::{inputs, session::Session, value::Value};
use std::path::Path;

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

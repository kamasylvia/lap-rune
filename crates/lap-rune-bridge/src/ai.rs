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

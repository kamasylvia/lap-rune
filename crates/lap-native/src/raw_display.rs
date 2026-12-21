//! Per-request RAW display policy. Never stored in global decoder state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RawPreviewMode {
    #[default]
    Embedded,
    Rendered,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawDisplayOptions {
    pub mode: RawPreviewMode,
    pub prefer_pair: bool,
    pub auto_bright: bool,
}

impl RawDisplayOptions {
    pub fn rendered_bright() -> Self {
        Self { mode: RawPreviewMode::Rendered, auto_bright: true, ..Self::default() }
    }

    pub fn embedded(self) -> bool { self.mode == RawPreviewMode::Embedded }
    pub fn cache_tag(self) -> &'static str {
        match (self.mode, self.auto_bright) {
            (RawPreviewMode::Embedded, false) => "embedded-original-v5",
            (RawPreviewMode::Embedded, true) => "embedded-bright-v5",
            // Rendered thumbnails can also fall back to embedded pixels.
            (RawPreviewMode::Rendered, false) => "rendered-original-v4",
            (RawPreviewMode::Rendered, true) => "rendered-bright-v4",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_display_source_and_brightness_are_independent() {
        let mut tags = std::collections::HashSet::new();
        for mode in ["embedded", "rendered"] {
            for bright in [false, true] {
                let options: RawDisplayOptions = serde_json::from_value(serde_json::json!({
                    "mode": mode, "autoBright": bright, "preferPair": false
                })).unwrap();
                assert_eq!(options.embedded(), mode == "embedded");
                assert_eq!(options.auto_bright, bright);
                tags.insert(options.cache_tag());
            }
        }
        assert_eq!(tags.len(), 4);
        assert!(RawDisplayOptions::default().embedded());
        assert!(!RawDisplayOptions::default().auto_bright);
    }
}

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub vault_dir: Option<PathBuf>,
    pub theme: String,
    pub window_width: u32,
    pub window_height: u32,
    pub sort_by: String,
    pub sort_desc: bool,
    /// Last viewer zoom factor, restored when opening a document.
    #[serde(default = "default_viewer_zoom")]
    pub viewer_zoom: f32,
    /// User-saved library searches.
    #[serde(default)]
    pub saved_searches: Vec<SavedSearch>,
}

/// A named library search persisted in `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSearch {
    pub name: String,
    pub query: String,
}

fn default_viewer_zoom() -> f32 {
    1.0
}

impl Default for Config {
    fn default() -> Self {
        Self {
            vault_dir: None,
            theme: "system".to_string(),
            window_width: 1200,
            window_height: 800,
            sort_by: "imported_at".to_string(),
            sort_desc: true,
            viewer_zoom: default_viewer_zoom(),
            saved_searches: Vec::new(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        let base = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("librecrate");
        std::fs::create_dir_all(&base).ok();
        base.join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::path();
        if path.exists() {
            std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| toml::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            Self::default()
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path();
        let s = toml::to_string_pretty(self)?;
        std::fs::write(&path, s)?;
        Ok(())
    }

    pub fn vault_data_dir() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("librecrate")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_config_without_viewer_zoom_still_parses() {
        let config: Config = toml::from_str(
            r#"
vault_dir = "/tmp/vault"
theme = "dark"
window_width = 1200
window_height = 800
sort_by = "imported_at"
sort_desc = true
"#,
        )
        .expect("legacy config should parse");
        assert_eq!(config.viewer_zoom, 1.0);
        assert!(config.saved_searches.is_empty());
        assert_eq!(config.theme, "dark");
    }
}

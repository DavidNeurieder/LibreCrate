use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecuritySettings {
    #[serde(default = "default_true")]
    pub auto_lock_enabled: bool,
    /// Minutes. None/0 means never (when auto_lock_enabled is false or explicitly unset).
    #[serde(default = "default_timeout_minutes")]
    pub timeout_minutes: Option<u32>,
    #[serde(default = "default_true")]
    pub pause_while_reading: bool,
    #[serde(default = "default_false")]
    pub lock_on_suspend: bool,
}

fn default_true() -> bool {
    true
}
fn default_false() -> bool {
    false
}
fn default_timeout_minutes() -> Option<u32> {
    Some(15)
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            auto_lock_enabled: true,
            timeout_minutes: Some(15),
            pause_while_reading: true,
            lock_on_suspend: false,
        }
    }
}

impl SecuritySettings {
    pub fn normalized(&self) -> Self {
        let timeout_minutes = if self.auto_lock_enabled {
            match self.timeout_minutes {
                Some(5) | Some(10) | Some(15) | Some(30) | Some(60) => self.timeout_minutes,
                _ => Some(15),
            }
        } else {
            None
        };
        Self {
            auto_lock_enabled: self.auto_lock_enabled,
            timeout_minutes,
            pause_while_reading: self.pause_while_reading,
            lock_on_suspend: self.lock_on_suspend,
        }
    }

    pub fn timeout_seconds(&self) -> Option<u64> {
        let n = self.normalized();
        if !n.auto_lock_enabled {
            return None;
        }
        n.timeout_minutes.map(|m| m as u64 * 60)
    }

    pub fn to_idle_lock_config(&self) -> vault_native::security::idle_lock::IdleLockConfig {
        let n = self.normalized();
        vault_native::security::idle_lock::IdleLockConfig {
            timeout_seconds: n.timeout_seconds(),
            lock_on_suspend: n.lock_on_suspend,
            pause_while_reading: n.pause_while_reading,
        }
    }
}

/// Preferred library layout, persisted in `config.toml`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LibraryViewMode {
    #[default]
    Grid,
    List,
}

impl LibraryViewMode {
    pub const ALL: &'static [LibraryViewMode] = &[LibraryViewMode::Grid, LibraryViewMode::List];
}

impl std::fmt::Display for LibraryViewMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LibraryViewMode::Grid => "Grid",
            LibraryViewMode::List => "List",
        })
    }
}

/// Preferred library sort order, persisted in `config.toml`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySort {
    #[default]
    RecentlyOpened,
    RecentlyAdded,
    TitleAsc,
    TitleDesc,
    Author,
    FileType,
    ReadingProgress,
}

impl LibrarySort {
    pub const ALL: &'static [LibrarySort] = &[
        LibrarySort::RecentlyOpened,
        LibrarySort::RecentlyAdded,
        LibrarySort::TitleAsc,
        LibrarySort::TitleDesc,
        LibrarySort::Author,
        LibrarySort::FileType,
        LibrarySort::ReadingProgress,
    ];
}

impl std::fmt::Display for LibrarySort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LibrarySort::RecentlyOpened => "Recently opened",
            LibrarySort::RecentlyAdded => "Recently added",
            LibrarySort::TitleAsc => "Title A-Z",
            LibrarySort::TitleDesc => "Title Z-A",
            LibrarySort::Author => "Author",
            LibrarySort::FileType => "File type",
            LibrarySort::ReadingProgress => "Reading progress",
        })
    }
}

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
    /// Automatic vault locking settings.
    #[serde(default)]
    pub security: SecuritySettings,
    /// Preferred library layout.
    #[serde(default)]
    pub library_view_mode: LibraryViewMode,
    /// Preferred library sort order.
    #[serde(default)]
    pub library_sort: LibrarySort,
    /// Compact sidebar mode (also selected automatically on narrow windows).
    #[serde(default)]
    pub sidebar_compact: bool,
    /// Whether the details panel is expanded when a document is selected.
    #[serde(default)]
    pub details_panel_open: bool,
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
            security: SecuritySettings::default(),
            library_view_mode: LibraryViewMode::default(),
            library_sort: LibrarySort::default(),
            sidebar_compact: false,
            details_panel_open: false,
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

    /// Persist only the UI preference subset, ignoring failures (e.g. read-only config dir).
    pub fn save_preferences_quietly(&self) {
        if let Err(error) = self.save() {
            tracing::warn!("Could not persist preferences: {error}");
        }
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
        assert!(config.security.auto_lock_enabled);
        assert_eq!(config.security.timeout_minutes, Some(15));
        assert_eq!(config.library_view_mode, LibraryViewMode::Grid);
        assert_eq!(config.library_sort, LibrarySort::RecentlyOpened);
        assert!(!config.sidebar_compact);
        assert!(!config.details_panel_open);
    }

    #[test]
    fn ui_preferences_roundtrip() {
        let config = Config {
            library_view_mode: LibraryViewMode::List,
            library_sort: LibrarySort::Author,
            sidebar_compact: true,
            details_panel_open: true,
            ..Default::default()
        };
        let encoded = toml::to_string(&config).unwrap();
        let decoded: Config = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.library_view_mode, LibraryViewMode::List);
        assert_eq!(decoded.library_sort, LibrarySort::Author);
        assert!(decoded.sidebar_compact);
        assert!(decoded.details_panel_open);
    }
}

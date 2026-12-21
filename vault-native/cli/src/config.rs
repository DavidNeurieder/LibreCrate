//! Persistent CLI preferences in `~/.config/librecrate/cli.toml`.

use std::path::PathBuf;

use crate::output::OutputFormat;

pub const KEYS: &[&str] = &["vault_dir", "format", "auto_lock_minutes"];

#[derive(Debug, Default)]
pub struct CliConfig {
    values: toml::Table,
}

impl CliConfig {
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("librecrate")
            .join("cli.toml")
    }

    pub fn load() -> Self {
        let values = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        Self { values }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, toml::to_string(&self.values)?)?;
        Ok(())
    }

    pub fn entries(&self) -> impl Iterator<Item = (&String, &toml::Value)> {
        self.values.iter()
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.values.get(key).map(|value| match value {
            toml::Value::String(text) => text.clone(),
            other => other.to_string(),
        })
    }

    pub fn set(&mut self, key: &str, value: &str) -> anyhow::Result<()> {
        if !KEYS.contains(&key) {
            anyhow::bail!("unknown config key '{key}' (known: {})", KEYS.join(", "));
        }
        let parsed = if key == "auto_lock_minutes" {
            toml::Value::Integer(value.parse()?)
        } else {
            toml::Value::String(value.to_string())
        };
        self.values.insert(key.to_string(), parsed);
        self.save()
    }

    pub fn output_format(&self) -> Option<OutputFormat> {
        match self.get("format")?.as_str() {
            "json" => Some(OutputFormat::Json),
            "table" => Some(OutputFormat::Table),
            _ => None,
        }
    }

    pub fn vault_dir(&self) -> Option<PathBuf> {
        self.get("vault_dir").map(PathBuf::from)
    }

    pub fn auto_lock_minutes(&self) -> u64 {
        self.get("auto_lock_minutes")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_values() {
        let config = CliConfig {
            values: toml::toml! {
                format = "json"
                vault_dir = "/tmp/vault"
                auto_lock_minutes = 15
            },
        };
        assert_eq!(config.output_format(), Some(OutputFormat::Json));
        assert_eq!(config.vault_dir(), Some(PathBuf::from("/tmp/vault")));
        assert_eq!(config.auto_lock_minutes(), 15);
    }

    #[test]
    fn rejects_unknown_keys() {
        let mut config = CliConfig::default();
        assert!(config.set("nope", "x").is_err());
    }
}

use std::env;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const APP_NAME: &str = "Gologah";
pub const APP_ID: &str = "dev.gologah.app";
pub const CONFIG_FILE: &str = "gologah.toml";
pub const CONFIG_ENV: &str = "GOLOGAH_CONFIG";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub window: WindowConfig,
    pub logging: LoggingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
    pub min_width: f32,
    pub min_height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LoggingConfig {
    pub filter: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            window: WindowConfig::default(),
            logging: LoggingConfig::default(),
        }
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 1180.0,
            height: 760.0,
            min_width: 900.0,
            min_height: 600.0,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            filter: "info".to_owned(),
        }
    }
}

impl WindowConfig {
    pub fn size(&self) -> (f32, f32) {
        (
            finite_at_least(self.width, 640.0),
            finite_at_least(self.height, 480.0),
        )
    }

    pub fn min_size(&self) -> (f32, f32) {
        let (width, height) = self.size();
        (
            finite_at_least(self.min_width, 640.0).min(width),
            finite_at_least(self.min_height, 480.0).min(height),
        )
    }
}

impl LoggingConfig {
    pub fn filter(&self) -> &str {
        let filter = self.filter.trim();
        if filter.is_empty() { "info" } else { filter }
    }
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let path = config_path();
        if !path.exists() {
            return Ok(Self::default());
        }

        let source = fs::read_to_string(&path).map_err(|source| Error::ConfigRead {
            path: path.clone(),
            source,
        })?;

        toml::from_str(&source).map_err(|source| Error::ConfigParse { path, source })
    }
}

pub fn config_path() -> PathBuf {
    env::var_os(CONFIG_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(CONFIG_FILE))
}

fn finite_at_least(value: f32, minimum: f32) -> f32 {
    if value.is_finite() {
        value.max(minimum)
    } else {
        minimum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_usable() {
        let config = AppConfig::default();
        assert_eq!(config.window.size(), (1180.0, 760.0));
        assert_eq!(config.window.min_size(), (900.0, 600.0));
        assert_eq!(config.logging.filter(), "info");
    }

    #[test]
    fn invalid_geometry_is_clamped() {
        let config = WindowConfig {
            width: f32::NAN,
            height: 0.0,
            min_width: 5000.0,
            min_height: -10.0,
        };
        assert_eq!(config.size(), (640.0, 480.0));
        assert_eq!(config.min_size(), (640.0, 480.0));
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let config: AppConfig = toml::from_str(
            r#"
            [window]
            width = 1280.0
            height = 800.0
            "#,
        )
        .expect("valid configuration");

        assert_eq!(config.window.size(), (1280.0, 800.0));
        assert_eq!(config.window.min_size(), (900.0, 600.0));
        assert_eq!(config.logging.filter(), "info");
    }
}

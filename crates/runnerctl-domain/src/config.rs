//! User configuration loaded from `~/.config/runnerctl/config.toml`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use runnerctl_error::{Error, Result};

/// The runnerctl configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    pub github_token: Option<String>,
    pub default_profile: Option<String>,
}

impl Config {
    /// Path of the single config file: `~/.config/runnerctl/config.toml`.
    fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir().ok_or(Error::Dirs)?;
        Ok(dir.join("runnerctl").join("config.toml"))
    }

    /// Loads the config file, returning an empty config if it does not exist.
    pub fn load() -> Result<Config> {
        let path = Self::path()?;
        match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(Error::ConfigParse),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(Error::ConfigIo(e)),
        }
    }

    /// Writes the config to disk, creating the parent directory if needed.
    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(Error::ConfigIo)?;
        }
        let text = toml::to_string_pretty(self).map_err(Error::ConfigWrite)?;
        std::fs::write(&path, text).map_err(Error::ConfigIo)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, OnceLock};

    /// Serializes tests that mutate the process environment.
    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn set_home(dir: &std::path::Path) {
        // SAFETY: the env_lock mutex serializes all tests that touch these vars.
        unsafe { std::env::set_var("HOME", dir) };
        unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.join("xdg")) };
    }

    #[test]
    fn load_missing_file_returns_default() {
        let _guard = env_lock().lock().unwrap();
        let dir = std::env::temp_dir().join(format!("runnerctl-test-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        set_home(&dir);

        let config = Config::load().unwrap();
        assert!(config.github_token.is_none());
        assert!(config.default_profile.is_none());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_load_round_trip() {
        let _guard = env_lock().lock().unwrap();
        let dir = std::env::temp_dir().join(format!("runnerctl-test-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        set_home(&dir);

        let config = Config {
            github_token: Some("token123".to_string()),
            default_profile: Some("linux".to_string()),
        };
        config.save().unwrap();
        assert!(
            dir.join("xdg")
                .join("runnerctl")
                .join("config.toml")
                .exists()
        );

        let loaded = Config::load().unwrap();
        assert_eq!(loaded.github_token.as_deref(), Some("token123"));
        assert_eq!(loaded.default_profile.as_deref(), Some("linux"));

        std::fs::remove_dir_all(&dir).ok();
    }
}

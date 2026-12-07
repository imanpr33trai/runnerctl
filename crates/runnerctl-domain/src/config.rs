//! User configuration loaded from `~/.config/runnerctl/config.toml`.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::ssh::SshProfile;
use runnerctl_error::{Error, Result};

/// The runnerctl configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    pub github_token: Option<String>,
    pub default_profile: Option<String>,
    #[serde(default)]
    pub ssh_profiles: HashMap<String, SshProfile>,
}

impl Config {
    /// Path of the single config file: `~/.config/runnerctl/config.toml`.
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir().ok_or(Error::Dirs)?;
        Ok(dir.join("runnerctl").join("config.toml"))
    }

    /// Loads the config file, returning an empty config if it does not exist.
    pub fn load() -> Result<Config> {
        Self::load_from(&Self::path()?)
    }

    /// Loads a config from an explicit path. Same rules as [`Config::load`]:
    /// a missing file yields the default config, a broken one an error.
    ///
    /// Exists so tests can exercise the load/parse behavior without relying
    /// on `HOME` redirection, which `dirs::config_dir()` ignores on Windows.
    pub fn load_from(path: &std::path::Path) -> Result<Config> {
        match std::fs::read_to_string(path) {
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
    use crate::test_support::env_lock;

    // The `SshProfile` round-trip tests below are `cfg(not(windows))` (they
    // rely on `HOME` redirection, which `dirs` ignores on Windows), so scope
    // their imports the same way instead of warning as unused on Windows.
    #[cfg(not(target_os = "windows"))]
    use crate::ssh::SshProfile;

    fn set_home(dir: &std::path::Path) {
        // SAFETY: the shared env_lock mutex serializes all tests that touch these vars.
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
        assert!(config.ssh_profiles.is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    // Windows: `dirs` resolves config paths from the real user profile and
    // ignores the environment, so tests that write the config would race on
    // `%APPDATA%\runnerctl`; they only run where `HOME` isolation works.
    #[test]
    #[cfg(not(target_os = "windows"))]
    fn save_load_round_trip() {
        let _guard = env_lock().lock().unwrap();
        let dir = std::env::temp_dir().join(format!("runnerctl-test-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        set_home(&dir);

        let config = Config {
            github_token: Some("token123".to_string()),
            default_profile: Some("linux".to_string()),
            ssh_profiles: HashMap::new(),
        };
        config.save().unwrap();
        // `dirs::config_dir()` honors `XDG_CONFIG_HOME` only on Linux; on
        // macOS it resolves under the fake HOME. Resolve it the same way the
        // code under test does instead of assuming the XDG layout.
        assert!(
            dirs::config_dir()
                .unwrap()
                .join("runnerctl")
                .join("config.toml")
                .exists()
        );

        let loaded = Config::load().unwrap();
        assert_eq!(loaded.github_token.as_deref(), Some("token123"));
        assert_eq!(loaded.default_profile.as_deref(), Some("linux"));
        assert!(loaded.ssh_profiles.is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn save_load_round_trip_with_ssh_profiles() {
        use std::path::PathBuf;
        let _guard = env_lock().lock().unwrap();
        let dir = std::env::temp_dir().join(format!("runnerctl-test-ssh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        set_home(&dir);

        let mut profiles = HashMap::new();
        profiles.insert(
            "prod".to_string(),
            SshProfile::new("prod", "10.0.0.5")
                .with_port(2222)
                .with_user("deploy")
                .with_identity_file("~/.ssh/id_ed25519")
                .with_known_hosts_file("~/.ssh/known_hosts")
                .with_extra_args(vec!["-o", "ServerAliveInterval=30"]),
        );
        profiles.insert(
            "staging".to_string(),
            SshProfile::new("staging", "10.0.0.6").with_port(222),
        );

        let config = Config {
            github_token: Some("token123".to_string()),
            default_profile: Some("linux".to_string()),
            ssh_profiles: profiles,
        };
        config.save().unwrap();

        let loaded = Config::load().unwrap();
        assert_eq!(loaded.github_token.as_deref(), Some("token123"));
        assert_eq!(loaded.default_profile.as_deref(), Some("linux"));
        assert_eq!(loaded.ssh_profiles, config.ssh_profiles);
        assert_eq!(loaded.ssh_profiles.len(), 2);

        let prod = loaded.ssh_profiles.get("prod").unwrap();
        assert_eq!(prod.label, "prod");
        assert_eq!(prod.host, "10.0.0.5");
        assert_eq!(prod.port, 2222);
        assert_eq!(prod.user.as_deref(), Some("deploy"));
        assert_eq!(
            prod.identity_file.as_deref(),
            Some(PathBuf::from("~/.ssh/id_ed25519")).as_deref()
        );
        assert_eq!(
            prod.known_hosts_file.as_deref(),
            Some(PathBuf::from("~/.ssh/known_hosts")).as_deref()
        );
        assert_eq!(prod.extra_args, vec!["-o", "ServerAliveInterval=30"]);

        let staging = loaded.ssh_profiles.get("staging").unwrap();
        assert_eq!(staging.label, "staging");
        assert_eq!(staging.host, "10.0.0.6");
        assert_eq!(staging.port, 222);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn load_legacy_config_without_ssh_profiles() {
        let _guard = env_lock().lock().unwrap();
        let dir =
            std::env::temp_dir().join(format!("runnerctl-test-legacy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        set_home(&dir);

        let config_path = dirs::config_dir()
            .unwrap()
            .join("runnerctl")
            .join("config.toml");
        std::fs::create_dir_all(config_path.parent().unwrap()).unwrap();
        std::fs::write(
            &config_path,
            "github_token = \"old_token\"\ndefault_profile = \"macos\"\n",
        )
        .unwrap();

        let loaded = Config::load().unwrap();
        assert_eq!(loaded.github_token.as_deref(), Some("old_token"));
        assert_eq!(loaded.default_profile.as_deref(), Some("macos"));
        assert!(loaded.ssh_profiles.is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }
}

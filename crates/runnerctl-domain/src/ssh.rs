//! SSH connection profiles.

use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize};

/// SSH connection profile.
///
/// Represents a reusable SSH connection configuration that can be
/// stored and managed in the runnerctl config file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SshProfile {
    /// Profile label (unique identifier, used as the map key in config).
    #[serde(skip)]
    pub label: String,
    /// Remote host to connect to.
    pub host: String,
    /// SSH port (defaults to 22).
    #[serde(default = "default_port")]
    pub port: u16,
    /// Username for SSH authentication (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Path to SSH identity file (private key) (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_file: Option<PathBuf>,
    /// Path to known_hosts file (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known_hosts_file: Option<PathBuf>,
    /// Extra SSH command-line arguments (e.g., `-o ServerAliveInterval=30`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_args: Vec<String>,
}

fn default_port() -> u16 {
    22
}

impl<'de> Deserialize<'de> for SshProfile {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        // We need a helper struct to capture the raw fields without the label
        #[derive(Deserialize)]
        struct RawSshProfile {
            host: String,
            #[serde(default = "default_port")]
            port: u16,
            #[serde(default)]
            user: Option<String>,
            #[serde(default)]
            identity_file: Option<PathBuf>,
            #[serde(default)]
            known_hosts_file: Option<PathBuf>,
            #[serde(default)]
            extra_args: Vec<String>,
        }

        let raw = RawSshProfile::deserialize(deserializer)?;
        Ok(SshProfile {
            label: String::new(), // Will be filled by the caller
            host: raw.host,
            port: raw.port,
            user: raw.user,
            identity_file: raw.identity_file,
            known_hosts_file: raw.known_hosts_file,
            extra_args: raw.extra_args,
        })
    }
}

impl SshProfile {
    /// Creates a new `SshProfile` with the given label and required host.
    pub fn new(label: impl Into<String>, host: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            host: host.into(),
            port: 22,
            user: None,
            identity_file: None,
            known_hosts_file: None,
            extra_args: Vec::new(),
        }
    }

    /// Sets the SSH port.
    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    /// Sets the SSH user.
    pub fn with_user(mut self, user: impl Into<String>) -> Self {
        self.user = Some(user.into());
        self
    }

    /// Sets the identity file path.
    pub fn with_identity_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.identity_file = Some(path.into());
        self
    }

    /// Sets the known_hosts file path.
    pub fn with_known_hosts_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.known_hosts_file = Some(path.into());
        self
    }

    /// Adds an extra SSH argument.
    pub fn with_extra_arg(mut self, arg: impl Into<String>) -> Self {
        self.extra_args.push(arg.into());
        self
    }

    /// Extends extra_args with multiple values.
    pub fn with_extra_args(mut self, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.extra_args.extend(args.into_iter().map(Into::into));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use toml;

    #[test]
    fn ssh_profile_toml_round_trip_full() {
        let profile = SshProfile::new("prod", "10.0.0.5")
            .with_port(2222)
            .with_user("deploy")
            .with_identity_file("~/.ssh/id_ed25519")
            .with_known_hosts_file("~/.ssh/known_hosts")
            .with_extra_args(vec!["-o", "ServerAliveInterval=30"]);

        let toml_str = toml::to_string(&profile).unwrap();
        println!("TOML:\n{}", toml_str);

        let parsed: SshProfile = toml::from_str(&toml_str).unwrap();
        // Label is not serialized, so we just check the other fields
        assert_eq!(parsed.host, profile.host);
        assert_eq!(parsed.port, profile.port);
        assert_eq!(parsed.user, profile.user);
        assert_eq!(parsed.identity_file, profile.identity_file);
        assert_eq!(parsed.known_hosts_file, profile.known_hosts_file);
        assert_eq!(parsed.extra_args, profile.extra_args);
    }

    #[test]
    fn ssh_profile_toml_round_trip_minimal() {
        let profile = SshProfile::new("minimal", "example.com");

        let toml_str = toml::to_string(&profile).unwrap();
        println!("Minimal TOML:\n{}", toml_str);

        let parsed: SshProfile = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.host, "example.com");
        assert_eq!(parsed.port, 22); // default
        assert_eq!(parsed.user, None);
        assert_eq!(parsed.identity_file, None);
        assert_eq!(parsed.known_hosts_file, None);
        assert_eq!(parsed.extra_args, Vec::<String>::new());
    }
}

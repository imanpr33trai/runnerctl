//! SSH connection profiles.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// SSH connection profile.
///
/// Represents a reusable SSH connection configuration that can be
/// stored and managed in the runnerctl config file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshProfile {
    /// Profile label (unique identifier, used as the map key in config).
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
        assert_eq!(parsed, profile);
    }

    #[test]
    fn ssh_profile_toml_round_trip_minimal() {
        let profile = SshProfile::new("minimal", "example.com");

        let toml_str = toml::to_string(&profile).unwrap();
        println!("Minimal TOML:\n{}", toml_str);

        let parsed: SshProfile = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed, profile);
    }
}

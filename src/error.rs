//! Error types for the crate.

use thiserror::Error;

/// Errors returned by runnerctl operations.
#[derive(Debug, Error)]
pub enum Error {
    /// Reading or writing a file failed.
    #[error("config I/O error: {0}")]
    ConfigIo(#[source] std::io::Error),
    /// Parsing a TOML document failed.
    #[error("config parse error: {0}")]
    ConfigParse(#[source] toml::de::Error),
    /// Serializing the config to TOML failed.
    #[error("config write error: {0}")]
    ConfigWrite(#[source] toml::ser::Error),
    /// The platform config directory could not be determined.
    #[error("could not determine the user config directory")]
    Dirs,
}

/// Convenient result alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

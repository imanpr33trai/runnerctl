//! Error handling for runnerctl.

pub use tracing::error;

/// Convenient result alias used across runnerctl crates.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Errors returned by runnerctl operations.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An I/O failure.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// A CLI usage error. Displays only its message so users never see the
    /// internal variant name.
    #[error("{0}")]
    Cli(String),
    /// A configuration I/O error.
    #[error("config i/o error: {0}")]
    ConfigIo(std::io::Error),
    /// A configuration parse error.
    ///
    /// Only the parser's message is shown (`toml::de::Error`'s full `Display`
    /// echoes the offending source line, which can carry a secret such as the
    /// GitHub token).
    #[error("config parse error: {}", .0.message())]
    ConfigParse(toml::de::Error),
    /// A configuration write error.
    #[error("config write error: {0}")]
    ConfigWrite(toml::ser::Error),
    /// A fleet registry I/O error.
    #[error("registry i/o error: {0}")]
    RegistryIo(std::io::Error),
    /// A fleet registry parse error.
    #[error("registry parse error: {0}")]
    RegistryParse(toml::de::Error),
    /// A fleet registry write error.
    #[error("registry write error: {0}")]
    RegistryWrite(toml::ser::Error),
    /// Config directory not available.
    #[error("config directory not available")]
    Dirs,
    /// A storage (SQLite) error.
    #[error("store error: {0}")]
    Store(#[from] runnerctl_store::StoreError),
    /// An entity was requested but does not exist.
    #[error("{0}")]
    NotFound(String),
    /// An error with additional context attached.
    #[error("{context}: {source}")]
    Context {
        /// Description of the operation that failed.
        context: String,
        /// The underlying error.
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

impl Error {
    /// The process exit code for this error class.
    ///
    /// The table is pinned (see `docs/architecture/ARCHITECTURE.md`):
    /// 2 stays clap's own usage code, 10 config, 11 registry/storage,
    /// 12 not-found, and 1 the general fallback.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::ConfigIo(_) | Error::ConfigParse(_) | Error::ConfigWrite(_) | Error::Dirs => 10,
            Error::RegistryIo(_)
            | Error::RegistryParse(_)
            | Error::RegistryWrite(_)
            | Error::Store(_) => 11,
            Error::NotFound(_) => 12,
            Error::Io(_) | Error::Cli(_) | Error::Context { .. } => 1,
        }
    }

    /// The machine-readable class name for this error, as emitted in the
    /// `--json` error object's `code` field.
    pub fn class(&self) -> &'static str {
        match self {
            Error::ConfigIo(_) | Error::ConfigParse(_) | Error::ConfigWrite(_) | Error::Dirs => {
                "config"
            }
            Error::RegistryIo(_)
            | Error::RegistryParse(_)
            | Error::RegistryWrite(_)
            | Error::Store(_) => "registry",
            Error::NotFound(_) => "not_found",
            Error::Io(_) | Error::Cli(_) | Error::Context { .. } => "general",
        }
    }
}

/// Extension trait for attaching context to errors.
pub trait Context<T> {
    /// Wrap the error with a message describing the failed operation.
    fn context(self, msg: &str) -> Result<T>;
}

impl<T, E> Context<T> for std::result::Result<T, E>
where
    E: std::error::Error + Send + Sync + 'static,
{
    fn context(self, msg: &str) -> Result<T> {
        self.map_err(|source| Error::Context {
            context: msg.to_string(),
            source: Box::new(source),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_and_class_per_class() {
        assert_eq!(Error::Io(std::io::Error::other("x")).exit_code(), 1);
        assert_eq!(Error::Cli("x".to_string()).exit_code(), 1);
        assert_eq!(
            Error::Context {
                context: "x".to_string(),
                source: std::io::Error::other("y").into(),
            }
            .exit_code(),
            1
        );
        assert_eq!(Error::Cli("x".to_string()).class(), "general");

        assert_eq!(Error::Dirs.exit_code(), 10);
        assert_eq!(
            Error::ConfigParse("bad".parse::<toml::Table>().unwrap_err()).exit_code(),
            10
        );
        assert_eq!(Error::Dirs.class(), "config");

        assert_eq!(
            Error::Store(runnerctl_store::StoreError::Dirs).exit_code(),
            11
        );
        assert_eq!(
            Error::Store(runnerctl_store::StoreError::Dirs).class(),
            "registry"
        );

        assert_eq!(
            Error::NotFound("runner not found: x".to_string()).exit_code(),
            12
        );
        assert_eq!(
            Error::NotFound("runner not found: x".to_string()).class(),
            "not_found"
        );
        assert_eq!(
            Error::NotFound("runner not found: x".to_string()).to_string(),
            "runner not found: x"
        );
    }
}

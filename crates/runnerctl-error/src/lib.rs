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
    #[error("config parse error: {0}")]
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
    /// An error with additional context attached.
    #[error("{context}: {source}")]
    Context {
        /// Description of the operation that failed.
        context: String,
        /// The underlying error.
        source: Box<dyn std::error::Error + Send + Sync>,
    },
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

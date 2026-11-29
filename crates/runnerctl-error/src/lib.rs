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
    /// A CLI usage error.
    #[error("cli error: {0}")]
    Cli(String),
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

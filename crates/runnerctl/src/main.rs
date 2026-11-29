use tracing_subscriber::EnvFilter;

// The binary links the domain crate so all crates share one copy of the
// core types.
use runnerctl_domain as _;

fn main() -> runnerctl_error::Result<()> {
    let _config = runnerctl_domain::Config::load()?;
    tracing_subscriber::fmt()
        .json()
        .with_writer(std::io::stderr)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting runnerctl");
    runnerctl_cli::run()
}

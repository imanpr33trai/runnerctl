use clap::Parser;
use tracing_subscriber::EnvFilter;

// The binary links the domain crate so all crates share one copy of the
// core types.
use runnerctl_domain as _;

fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

fn run() -> runnerctl_error::Result<()> {
    let _config = runnerctl_domain::Config::load()?;
    let cli = runnerctl_cli::Cli::parse();
    // `--quiet` forces the log level to `error`; otherwise `RUST_LOG` wins,
    // defaulting to `info`.
    let filter = if cli.command == runnerctl_cli::Command::Version {
        // Version command doesn't need logging
        EnvFilter::new("error")
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"))
    };
    tracing_subscriber::fmt()
        .json()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .init();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting runnerctl");
    runnerctl_cli::run()
}

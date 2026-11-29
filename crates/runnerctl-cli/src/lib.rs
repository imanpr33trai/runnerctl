//! Command-line parsing for runnerctl.

use clap::{Parser, Subcommand};
use runnerctl_error::Result;

pub use runnerctl_domain;

/// Control factory runners and jobs.
#[derive(Debug, Parser)]
#[command(name = "runnerctl", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the runnerctl version.
    Version,
}

/// Parse process arguments and run the requested subcommand.
pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Version => {
            println!("runnerctl {}", env!("CARGO_PKG_VERSION"));
            tracing::debug!("version command completed");
            Ok(())
        }
    }
}

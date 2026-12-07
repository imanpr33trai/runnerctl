use tracing_subscriber::EnvFilter;

// The binary links the domain crate so all crates share one copy of the
// core types.
use runnerctl_domain as _;

fn main() {
    // Clap's own usage errors (exit 2) print a human message and exit before
    // `run` is ever reached, so a parse failure cannot take the JSON path.
    let cli = runnerctl_cli::parse();
    let json = cli.json();
    if let Err(err) = run(cli) {
        if json {
            // Exactly one machine-readable error object on stderr; the exit
            // code comes from the pinned class table.
            let object = serde_json::json!({
                "error": {"code": err.class(), "message": err.to_string()}
            });
            eprintln!("{object}");
        } else {
            eprintln!("Error: {err}");
        }
        std::process::exit(err.exit_code());
    }
}

fn run(cli: runnerctl_cli::Cli) -> runnerctl_error::Result<()> {
    // `--quiet` and `--json` force the log level to `error` so stderr carries
    // at most the error object; otherwise `RUST_LOG` wins, defaulting to
    // `info`.
    let filter = if cli.quiet() || cli.json() {
        EnvFilter::new("error")
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"))
    };
    // The TUI owns the terminal; JSON logs on stderr would corrupt the
    // alternate screen, so the subscriber is skipped for `tui` only.
    if !cli.is_tui() {
        tracing_subscriber::fmt()
            .json()
            .with_writer(std::io::stderr)
            .with_env_filter(filter)
            .init();
        tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting runnerctl");
    }
    runnerctl_cli::run_cli(cli)
}

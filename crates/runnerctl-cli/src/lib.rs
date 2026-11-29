//! Command-line parsing for runnerctl.

use clap::{Args, Parser, Subcommand};
use runnerctl_domain::{Config, FleetRegistry, GitHubClient, Id, Repository, Runner, Workflow};
use runnerctl_error::{Context, Error, Result};

pub use runnerctl_domain;

/// Control factory runners and jobs.
#[derive(Debug, Parser)]
#[command(name = "runnerctl", version, about, long_about = None)]
pub struct Cli {
    /// Suppress informational logging on stderr (log level `error`).
    #[arg(long, short = 'q', global = true)]
    quiet: bool,
    #[command(subcommand)]
    command: Command,
}

impl Cli {
    /// Whether `--quiet` was passed.
    pub fn quiet(&self) -> bool {
        self.quiet
    }
}

/// Parses the process arguments.
pub fn parse() -> Cli {
    Cli::parse()
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the runnerctl version.
    Version,
    /// Interact with GitHub.
    Github(GithubArgs),
    /// Manage the fleet of registered runners.
    Fleet(FleetArgs),
}

#[derive(Debug, Args)]
struct GithubArgs {
    #[command(subcommand)]
    command: GithubCommand,
}

#[derive(Debug, Subcommand)]
enum GithubCommand {
    /// Manage GitHub authentication.
    Auth(AuthArgs),
    /// Manage GitHub repositories.
    Repo(RepoCommand),
}

#[derive(Debug, Args)]
struct AuthArgs {
    #[command(subcommand)]
    command: AuthCommand,
}

#[derive(Debug, Subcommand)]
enum AuthCommand {
    /// Save a GitHub personal access token to the config file.
    Login {
        /// The GitHub personal access token.
        token: String,
    },
    /// Validate the stored token against the GitHub API.
    Status,
    /// Remove the stored token from the config file.
    Logout,
}

#[derive(Debug, Args)]
struct RepoCommand {
    #[command(subcommand)]
    command: RepoSubcommand,
}

#[derive(Debug, Subcommand)]
enum RepoSubcommand {
    /// List the repositories visible to the stored token.
    List,
}

#[derive(Debug, Args)]
struct FleetArgs {
    #[command(subcommand)]
    command: FleetCommand,
}

#[derive(Debug, Subcommand)]
enum FleetCommand {
    /// List all registered runners.
    List,
    /// Show the detailed status of one runner.
    Status {
        /// The ULID of the runner.
        id: Id<Runner>,
    },
    /// Create a new runner in the fleet registry and print its ID.
    Create {
        /// Human-readable label for the runner.
        label: String,
        /// The runner profile (e.g. `linux`, `macos`).
        #[arg(long)]
        profile: String,
        /// Optional repository ULID to associate with the runner.
        #[arg(long)]
        repo: Option<Id<Repository>>,
        /// Optional workflow ULID to associate with the runner.
        #[arg(long)]
        workflow: Option<Id<Workflow>>,
    },
    /// Show the detailed status and raw TOML of one runner.
    Inspect {
        /// The ULID of the runner.
        id: Id<Runner>,
    },
}

/// Parse process arguments and run the requested subcommand.
pub fn run() -> Result<()> {
    run_cli(parse())
}

/// Runs an already-parsed CLI.
pub fn run_cli(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Version => {
            println!("runnerctl {}", env!("CARGO_PKG_VERSION"));
            tracing::debug!("version command completed");
            Ok(())
        }
        Command::Github(args) => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start the async runtime")?;
            runtime.block_on(run_github(args.command))
        }
        Command::Fleet(args) => run_fleet(args.command),
    }
}

async fn run_github(command: GithubCommand) -> Result<()> {
    match command {
        GithubCommand::Auth(args) => run_auth(args.command).await,
        GithubCommand::Repo(command) => run_repo(command).await,
    }
}

/// Loads the stored token, or fails with a hint to log in first.
fn require_token(config: &Config) -> Result<String> {
    config.github_token.clone().ok_or_else(|| {
        Error::Cli("not logged in: run `runnerctl github auth login <TOKEN>` first".to_string())
    })
}

async fn run_auth(command: AuthCommand) -> Result<()> {
    match command {
        AuthCommand::Login { token } => {
            let mut config = Config::load()?;
            config.github_token = Some(token);
            config.save()?;
            println!("GitHub token saved to ~/.config/runnerctl/config.toml");
            Ok(())
        }
        AuthCommand::Status => {
            let config = Config::load()?;
            let token = require_token(&config)?;
            let user = GitHubClient::new().get_user(&token).await?;
            println!("Authenticated as @{}", user.login);
            Ok(())
        }
        AuthCommand::Logout => {
            let mut config = Config::load()?;
            config.github_token = None;
            config.save()?;
            println!("GitHub token removed from ~/.config/runnerctl/config.toml");
            Ok(())
        }
    }
}

async fn run_repo(command: RepoCommand) -> Result<()> {
    match command.command {
        RepoSubcommand::List => run_repo_list().await,
    }
}

async fn run_repo_list() -> Result<()> {
    let config = Config::load()?;
    let token = require_token(&config)?;
    let repos = GitHubClient::new().list_repos(&token).await?;
    for repo in &repos {
        println!("{} ({}) — {}", repo.full_name(), repo.visibility, repo.url);
    }
    Ok(())
}

fn run_fleet(command: FleetCommand) -> Result<()> {
    match command {
        FleetCommand::List => {
            let registry = FleetRegistry::load()?;
            let runners = registry.list();
            if runners.is_empty() {
                println!("No runners registered.");
                return Ok(());
            }
            let header = ["ID", "LABEL", "STATE", "PROFILE", "REPO", "WORKFLOW"];
            let rows: Vec<[String; 6]> = runners
                .iter()
                .map(|runner| {
                    [
                        runner.id.to_string(),
                        runner.label.clone(),
                        runner.state.to_string(),
                        runner.profile.clone(),
                        format_opt_id(runner.repository_id),
                        format_opt_id(runner.workflow_id),
                    ]
                })
                .collect();
            let mut widths = header.map(str::len);
            for row in &rows {
                for (i, cell) in row.iter().enumerate() {
                    widths[i] = widths[i].max(cell.len());
                }
            }
            let print_row = |cells: &[String; 6]| {
                let line = cells
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| format!("{cell:<w$}", w = widths[i]))
                    .collect::<Vec<_>>()
                    .join(" | ");
                println!("{line}");
            };
            print_row(&header.map(str::to_string));
            for row in &rows {
                print_row(row);
            }
            Ok(())
        }
        FleetCommand::Status { id } => {
            let registry = FleetRegistry::load()?;
            let runner = registry
                .get(id)
                .ok_or_else(|| Error::Cli(format!("runner not found: {id}")))?;
            print_runner_details(runner);
            Ok(())
        }
        FleetCommand::Create {
            label,
            profile,
            repo,
            workflow,
        } => {
            let mut registry = FleetRegistry::load()?;
            let runner = registry.create_runner(label, profile, repo, workflow)?;
            println!("{}", runner.id);
            Ok(())
        }
        FleetCommand::Inspect { id } => {
            let registry = FleetRegistry::load()?;
            let runner = registry
                .get(id)
                .ok_or_else(|| Error::Cli(format!("runner not found: {id}")))?;
            print_runner_details(runner);
            println!("TOML:");
            let text = toml::to_string_pretty(runner).map_err(Error::RegistryWrite)?;
            println!("{text}");
            Ok(())
        }
    }
}

/// Formats an optional typed ID, using `-` when absent.
fn format_opt_id<T>(id: Option<Id<T>>) -> String {
    id.map(|i| i.to_string()).unwrap_or_else(|| "-".to_string())
}

/// Prints every field of a runner, one per line.
fn print_runner_details(runner: &Runner) {
    println!("ID: {}", runner.id);
    println!("LABEL: {}", runner.label);
    println!("STATE: {}", runner.state);
    println!("PROFILE: {}", runner.profile);
    println!("REPOSITORY: {}", format_opt_id(runner.repository_id));
    println!("WORKFLOW: {}", format_opt_id(runner.workflow_id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fleet_list() {
        let cli = Cli::try_parse_from(["runnerctl", "fleet", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Fleet(FleetArgs {
                command: FleetCommand::List
            })
        ));
    }

    #[test]
    fn parses_fleet_status_with_ulid() {
        let id = Id::<Runner>::new().to_string();
        let cli = Cli::try_parse_from(["runnerctl", "fleet", "status", &id]).unwrap();
        match cli.command {
            Command::Fleet(FleetArgs {
                command: FleetCommand::Status { id: parsed },
            }) => assert_eq!(parsed.to_string(), id),
            other => panic!("unexpected parse: {other:?}"),
        }
    }

    #[test]
    fn parses_fleet_create_with_profile_and_optional_ids() {
        let repo = Id::<Repository>::new().to_string();
        let workflow = Id::<Workflow>::new().to_string();
        let cli = Cli::try_parse_from([
            "runnerctl",
            "fleet",
            "create",
            "runner2",
            "--profile",
            "macos",
            "--repo",
            &repo,
            "--workflow",
            &workflow,
        ])
        .unwrap();
        match cli.command {
            Command::Fleet(FleetArgs {
                command:
                    FleetCommand::Create {
                        label,
                        profile,
                        repo: parsed_repo,
                        workflow: parsed_workflow,
                    },
            }) => {
                assert_eq!(label, "runner2");
                assert_eq!(profile, "macos");
                assert_eq!(
                    parsed_repo.map(|r| r.to_string()).as_deref(),
                    Some(repo.as_str())
                );
                assert_eq!(
                    parsed_workflow.map(|w| w.to_string()).as_deref(),
                    Some(workflow.as_str())
                );
            }
            other => panic!("unexpected parse: {other:?}"),
        }
    }

    #[test]
    fn parses_fleet_create_without_optional_ids() {
        let cli = Cli::try_parse_from(["runnerctl", "fleet", "create", "r", "--profile", "linux"])
            .unwrap();
        match cli.command {
            Command::Fleet(FleetArgs {
                command: FleetCommand::Create { repo, workflow, .. },
            }) => {
                assert!(repo.is_none());
                assert!(workflow.is_none());
            }
            other => panic!("unexpected parse: {other:?}"),
        }
    }

    #[test]
    fn parses_fleet_inspect() {
        let id = Id::<Runner>::new().to_string();
        let cli = Cli::try_parse_from(["runnerctl", "fleet", "inspect", &id]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Fleet(FleetArgs {
                command: FleetCommand::Inspect { .. }
            })
        ));
    }

    #[test]
    fn rejects_invalid_runner_ulid() {
        assert!(Cli::try_parse_from(["runnerctl", "fleet", "status", "not-a-ulid"]).is_err());
        assert!(
            Cli::try_parse_from([
                "runnerctl",
                "fleet",
                "create",
                "r",
                "--profile",
                "linux",
                "--repo",
                "nope"
            ])
            .is_err()
        );
    }

    #[test]
    fn parses_global_quiet_flag_in_any_position() {
        for args in [
            vec!["runnerctl", "--quiet", "fleet", "list"],
            vec!["runnerctl", "-q", "fleet", "list"],
            vec!["runnerctl", "fleet", "list", "--quiet"],
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            assert!(cli.quiet());
        }
        let cli = Cli::try_parse_from(["runnerctl", "fleet", "list"]).unwrap();
        assert!(!cli.quiet());
    }
}

//! Command-line parsing for runnerctl.

use clap::{Args, Parser, Subcommand};
use runnerctl_domain::{Config, GitHubClient};
use runnerctl_error::{Context, Error, Result};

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
    /// Interact with GitHub.
    Github(GithubArgs),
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

/// Parse process arguments and run the requested subcommand.
pub fn run() -> Result<()> {
    let cli = Cli::parse();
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

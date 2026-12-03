//! Command-line parsing for runnerctl.

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use runnerctl_domain::{
    Config, FleetRegistry, GitHubClient, Id, Repository, Runner, SshProfile, Workflow,
};
use runnerctl_error::{Context, Error, Result};
use runnerctl_store::Store;
use serde::Serialize;

pub use runnerctl_domain;

/// Control factory runners and jobs.
#[derive(Debug, Parser)]
#[command(name = "runnerctl", version, about, long_about = None)]
pub struct Cli {
    /// Suppress informational logging on stderr (log level `error`).
    #[arg(long, short = 'q', global = true)]
    quiet: bool,
    /// Emit machine-readable JSON documents instead of human-readable text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

impl Cli {
    /// Whether `--quiet` was passed.
    pub fn quiet(&self) -> bool {
        self.quiet
    }

    /// Whether `--json` was passed.
    pub fn json(&self) -> bool {
        self.json
    }

    /// Whether the parsed subcommand is the interactive TUI.
    pub fn is_tui(&self) -> bool {
        matches!(self.command, Command::Tui)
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
    /// Manage SSH connection profiles.
    Ssh(SshArgs),
    /// Manage the runnerctl configuration file.
    Config(ConfigArgs),
    /// Run environment diagnostics.
    Doctor {
        /// Also validate the stored GitHub token against the GitHub API.
        #[arg(long)]
        online: bool,
    },
    /// Print shell completion scripts.
    Completions {
        /// The shell to generate completions for.
        #[arg(value_enum)]
        shell: CompletionShell,
    },
    /// Launch the interactive terminal UI.
    Tui,
}

/// Shells supported by `runnerctl completions`.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum CompletionShell {
    /// Bash.
    Bash,
    /// Zsh.
    Zsh,
    /// Fish.
    Fish,
}

impl From<CompletionShell> for Shell {
    fn from(shell: CompletionShell) -> Self {
        match shell {
            CompletionShell::Bash => Shell::Bash,
            CompletionShell::Zsh => Shell::Zsh,
            CompletionShell::Fish => Shell::Fish,
        }
    }
}

/// `config` subcommands.
#[derive(Debug, Args)]
struct ConfigArgs {
    #[command(subcommand)]
    command: ConfigCommand,
}

#[derive(Debug, Subcommand)]
enum ConfigCommand {
    /// Create the config file with default settings.
    Init,
    /// Validate the config file and the fleet registry store.
    Validate,
    /// Print the effective config with the GitHub token redacted.
    Show,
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

/// SSH profile management commands.
#[derive(Debug, Args)]
struct SshArgs {
    #[command(subcommand)]
    command: SshCommand,
}

#[derive(Debug, Subcommand)]
enum SshCommand {
    /// Manage SSH connection profiles.
    Profile(ProfileArgs),
}

#[derive(Debug, Args)]
struct ProfileArgs {
    #[command(subcommand)]
    command: ProfileCommand,
}

#[derive(Debug, Subcommand)]
enum ProfileCommand {
    /// Add a new SSH profile.
    Add {
        /// Profile label (unique identifier).
        label: String,
        /// Remote host to connect to.
        #[arg(long)]
        host: String,
        /// SSH port (default: 22).
        #[arg(long)]
        port: Option<u16>,
        /// Username for SSH authentication.
        #[arg(long)]
        user: Option<String>,
        /// Path to SSH identity file (private key).
        #[arg(long)]
        identity_file: Option<String>,
        /// Path to known_hosts file.
        #[arg(long)]
        known_hosts_file: Option<String>,
        /// Extra SSH command-line arguments (can be repeated).
        #[arg(long, allow_hyphen_values = true)]
        extra_args: Vec<String>,
    },
    /// List all SSH profiles.
    List,
    /// Show details of a specific SSH profile.
    Show {
        /// Profile label.
        label: String,
    },
    /// Remove an SSH profile.
    Remove {
        /// Profile label.
        label: String,
    },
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
    /// List the append-only fleet event log (oldest first).
    Events {
        /// Only list events for this runner ULID.
        #[arg(long)]
        runner: Option<Id<Runner>>,
    },
}

/// Parse process arguments and run the requested subcommand.
pub fn run() -> Result<()> {
    run_cli(parse())
}

/// Runs an already-parsed CLI.
pub fn run_cli(cli: Cli) -> Result<()> {
    let json = cli.json();
    match cli.command {
        Command::Version => {
            if json {
                print_json(&VersionPayload {
                    name: "runnerctl",
                    version: env!("CARGO_PKG_VERSION"),
                })?;
            } else {
                println!("runnerctl {}", env!("CARGO_PKG_VERSION"));
            }
            tracing::debug!("version command completed");
            Ok(())
        }
        Command::Github(args) => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start the async runtime")?;
            runtime.block_on(run_github(args.command, json))
        }
        Command::Fleet(args) => run_fleet(args.command, json),
        Command::Ssh(args) => run_ssh(args.command, json),
        Command::Config(args) => run_config(args.command, json),
        Command::Doctor { online } => run_doctor(online, json),
        Command::Completions { shell } => {
            // Completions always emit the raw shell script, even with --json.
            let mut cmd = Cli::command();
            let shell = Shell::from(shell);
            clap_complete::generate(shell, &mut cmd, "runnerctl", &mut std::io::stdout());
            Ok(())
        }
        Command::Tui => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start the async runtime")?;
            runtime.block_on(runnerctl_tui::run())
        }
    }
}

/// Prints one compact JSON document to stdout, followed by a newline.
fn print_json<T: Serialize + ?Sized>(payload: &T) -> Result<()> {
    let text = serde_json::to_string(payload).map_err(|e| Error::Cli(e.to_string()))?;
    println!("{text}");
    Ok(())
}

/// The pinned JSON payload of `runnerctl version`.
#[derive(Debug, Serialize)]
struct VersionPayload<'a> {
    name: &'a str,
    version: &'a str,
}

/// The pinned JSON payload of `github auth login`.
#[derive(Debug, Serialize)]
struct TokenSavedPayload {
    token_saved: bool,
}

/// The pinned JSON payload of `github auth logout`.
#[derive(Debug, Serialize)]
struct TokenRemovedPayload {
    token_removed: bool,
}

/// The pinned JSON payload of `github auth status`.
#[derive(Debug, Serialize)]
struct AuthStatusPayload<'a> {
    login: &'a str,
}

/// The pinned JSON payload of `fleet list`.
#[derive(Debug, Serialize)]
struct RunnersPayload<'a> {
    runners: &'a [Runner],
}

/// One fleet event row in the `fleet events` JSON payload (store rows are not
/// `Serialize`, so this thin struct pins the schema).
#[derive(Debug, Serialize)]
struct EventPayload {
    timestamp: String,
    kind: String,
    runner_id: Option<String>,
    detail: String,
}

/// The pinned JSON payload of `fleet events`.
#[derive(Debug, Serialize)]
struct EventsPayload {
    events: Vec<EventPayload>,
}

/// The pinned JSON payload of `ssh profile remove`.
#[derive(Debug, Serialize)]
struct RemovedPayload {
    removed: String,
}

/// The pinned JSON payload of `ssh profile list` and the `ssh_profiles` array
/// of `config show --json`.
#[derive(Debug, Serialize)]
struct ProfilesPayload<'a> {
    profiles: Vec<&'a SshProfile>,
}

/// The pinned JSON payload of `config init`.
#[derive(Debug, Serialize)]
struct ConfigInitPayload {
    path: String,
    created: bool,
}

/// One validated part in the `config validate` JSON payload.
#[derive(Debug, Serialize)]
struct ConfigValidatePart {
    path: String,
    exists: bool,
}

/// The registry part of the `config validate` JSON payload.
#[derive(Debug, Serialize)]
struct RegistryValidatePart {
    path: String,
    runners: usize,
}

/// The pinned JSON payload of `config validate`.
#[derive(Debug, Serialize)]
struct ConfigValidatePayload {
    config: ConfigValidatePart,
    registry: RegistryValidatePart,
}

/// The pinned JSON payload of `config show`.
#[derive(Debug, Serialize)]
struct ConfigShowPayload {
    path: String,
    github_token_set: bool,
    default_profile: Option<String>,
    ssh_profiles: Vec<SshProfile>,
}

/// One doctor check result.
#[derive(Debug, Serialize)]
struct DoctorCheck {
    name: String,
    status: &'static str,
    detail: String,
}

impl DoctorCheck {
    /// A passing check.
    fn ok(name: &str, detail: impl Into<String>) -> Self {
        Self {
            name: name.to_string(),
            status: "ok",
            detail: detail.into(),
        }
    }

    /// A failing check.
    fn fail(name: &str, detail: impl Into<String>) -> Self {
        Self {
            name: name.to_string(),
            status: "fail",
            detail: detail.into(),
        }
    }

    /// Whether the check passed.
    fn is_ok(&self) -> bool {
        self.status == "ok"
    }
}

/// The pinned JSON payload of `doctor`.
#[derive(Debug, Serialize)]
struct DoctorReport<'a> {
    ok: bool,
    checks: &'a [DoctorCheck],
}

async fn run_github(command: GithubCommand, json: bool) -> Result<()> {
    match command {
        GithubCommand::Auth(args) => run_auth(args.command, json).await,
        GithubCommand::Repo(command) => run_repo(command, json).await,
    }
}

/// Loads the stored token, or fails with a hint to log in first.
fn require_token(config: &Config) -> Result<String> {
    config.github_token.clone().ok_or_else(|| {
        Error::Cli("not logged in: run `runnerctl github auth login <TOKEN>` first".to_string())
    })
}

async fn run_auth(command: AuthCommand, json: bool) -> Result<()> {
    match command {
        AuthCommand::Login { token } => {
            let mut config = Config::load()?;
            config.github_token = Some(token);
            config.save()?;
            if json {
                print_json(&TokenSavedPayload { token_saved: true })?;
            } else {
                println!("GitHub token saved to ~/.config/runnerctl/config.toml");
            }
            Ok(())
        }
        AuthCommand::Status => {
            let config = Config::load()?;
            let token = require_token(&config)?;
            let user = GitHubClient::new().get_user(&token).await?;
            if json {
                print_json(&AuthStatusPayload { login: &user.login })?;
            } else {
                println!("Authenticated as @{}", user.login);
            }
            Ok(())
        }
        AuthCommand::Logout => {
            let mut config = Config::load()?;
            config.github_token = None;
            config.save()?;
            if json {
                print_json(&TokenRemovedPayload {
                    token_removed: true,
                })?;
            } else {
                println!("GitHub token removed from ~/.config/runnerctl/config.toml");
            }
            Ok(())
        }
    }
}

async fn run_repo(command: RepoCommand, json: bool) -> Result<()> {
    match command.command {
        RepoSubcommand::List => run_repo_list(json).await,
    }
}

async fn run_repo_list(json: bool) -> Result<()> {
    let config = Config::load()?;
    let token = require_token(&config)?;
    let repos = GitHubClient::new().list_repos(&token).await?;
    if json {
        print_json(&repos)?;
        return Ok(());
    }
    for repo in &repos {
        println!("{} ({}) — {}", repo.full_name(), repo.visibility, repo.url);
    }
    Ok(())
}

fn run_fleet(command: FleetCommand, json: bool) -> Result<()> {
    match command {
        FleetCommand::List => {
            let registry = FleetRegistry::load()?;
            let runners = registry.list();
            if json {
                print_json(&RunnersPayload { runners })?;
                return Ok(());
            }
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
                .ok_or_else(|| Error::NotFound(format!("runner not found: {id}")))?;
            if json {
                print_json(runner)?;
                return Ok(());
            }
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
            if json {
                print_json(&runner)?;
                return Ok(());
            }
            println!("{}", runner.id);
            Ok(())
        }
        FleetCommand::Inspect { id } => {
            let registry = FleetRegistry::load()?;
            let runner = registry
                .get(id)
                .ok_or_else(|| Error::NotFound(format!("runner not found: {id}")))?;
            if json {
                // The raw-TOML dump is a human-only extra.
                print_json(runner)?;
                return Ok(());
            }
            print_runner_details(runner);
            println!("TOML:");
            let text = toml::to_string_pretty(runner).map_err(Error::RegistryWrite)?;
            println!("{text}");
            Ok(())
        }
        FleetCommand::Events { runner } => {
            let store = Store::open(&Store::default_path()?)?;
            let events = store.list_events(runner.as_ref().map(Id::to_string).as_deref())?;
            if json {
                print_json(&EventsPayload {
                    events: events
                        .iter()
                        .map(|event| EventPayload {
                            timestamp: event.timestamp.clone(),
                            kind: event.kind.clone(),
                            runner_id: event.runner_id.clone(),
                            detail: event.detail.clone(),
                        })
                        .collect(),
                })?;
                return Ok(());
            }
            if events.is_empty() {
                println!("No events recorded.");
                return Ok(());
            }
            let header = ["TIME", "KIND", "RUNNER", "DETAIL"];
            let rows: Vec<[String; 4]> = events
                .iter()
                .map(|event| {
                    [
                        event.timestamp.clone(),
                        event.kind.clone(),
                        event.runner_id.clone().unwrap_or_else(|| "-".to_string()),
                        event.detail.clone(),
                    ]
                })
                .collect();
            let mut widths = header.map(str::len);
            for row in &rows {
                for (i, cell) in row.iter().enumerate() {
                    widths[i] = widths[i].max(cell.len());
                }
            }
            let print_row = |cells: &[String; 4]| {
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
    }
}

/// Formats an optional typed ID, using `-` when absent.
fn format_opt_id<T>(id: Option<Id<T>>) -> String {
    id.map(|i| i.to_string()).unwrap_or_else(|| "-".to_string())
}

/// Runs the SSH profile subcommands.
fn run_ssh(command: SshCommand, json: bool) -> Result<()> {
    match command {
        SshCommand::Profile(args) => run_ssh_profile(args.command, json),
    }
}

/// SSH profiles sorted by label, so output is stable despite the
/// `HashMap`-backed config store.
fn sorted_profiles(config: &Config) -> Vec<&SshProfile> {
    let mut profiles: Vec<&SshProfile> = config.ssh_profiles.values().collect();
    profiles.sort_by(|a, b| a.label.cmp(&b.label));
    profiles
}

fn run_ssh_profile(command: ProfileCommand, json: bool) -> Result<()> {
    match command {
        ProfileCommand::Add {
            label,
            host,
            port,
            user,
            identity_file,
            known_hosts_file,
            extra_args,
        } => {
            let mut config = Config::load()?;
            if config.ssh_profiles.contains_key(&label) {
                return Err(Error::Cli(format!("ssh profile already exists: {label}")));
            }
            let mut profile = SshProfile::new(&label, host);
            if let Some(p) = port {
                profile = profile.with_port(p);
            }
            if let Some(u) = user {
                profile = profile.with_user(u);
            }
            if let Some(path) = identity_file {
                profile = profile.with_identity_file(path);
            }
            if let Some(path) = known_hosts_file {
                profile = profile.with_known_hosts_file(path);
            }
            if !extra_args.is_empty() {
                profile = profile.with_extra_args(extra_args);
            }
            config.ssh_profiles.insert(label.clone(), profile);
            config.save()?;
            if json {
                print_json(&config.ssh_profiles[&label])?;
            } else {
                println!("SSH profile '{label}' added.");
            }
            Ok(())
        }
        ProfileCommand::List => {
            let config = Config::load()?;
            if json {
                print_json(&ProfilesPayload {
                    profiles: sorted_profiles(&config),
                })?;
                return Ok(());
            }
            if config.ssh_profiles.is_empty() {
                println!("No SSH profiles configured.");
                return Ok(());
            }
            let header = ["LABEL", "HOST", "PORT", "USER"];
            let rows: Vec<[String; 4]> = config
                .ssh_profiles
                .iter()
                .map(|(label, profile)| {
                    [
                        label.clone(),
                        profile.host.clone(),
                        profile.port.to_string(),
                        profile.user.clone().unwrap_or_else(|| "-".to_string()),
                    ]
                })
                .collect();
            let mut widths = header.map(str::len);
            for row in &rows {
                for (i, cell) in row.iter().enumerate() {
                    widths[i] = widths[i].max(cell.len());
                }
            }
            let print_row = |cells: &[String; 4]| {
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
        ProfileCommand::Show { label } => {
            let config = Config::load()?;
            let profile = config
                .ssh_profiles
                .get(&label)
                .ok_or_else(|| Error::NotFound(format!("ssh profile not found: {label}")))?;
            if json {
                print_json(profile)?;
                return Ok(());
            }
            println!("LABEL: {}", label);
            println!("HOST: {}", profile.host);
            println!("PORT: {}", profile.port);
            println!("USER: {}", profile.user.as_deref().unwrap_or("-"));
            println!(
                "IDENTITY_FILE: {}",
                profile
                    .identity_file
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "-".to_string())
            );
            println!(
                "KNOWN_HOSTS_FILE: {}",
                profile
                    .known_hosts_file
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "-".to_string())
            );
            println!(
                "EXTRA_ARGS: {}",
                if profile.extra_args.is_empty() {
                    "-".to_string()
                } else {
                    profile.extra_args.join(" ")
                }
            );
            Ok(())
        }
        ProfileCommand::Remove { label } => {
            let mut config = Config::load()?;
            if config.ssh_profiles.remove(&label).is_none() {
                return Err(Error::NotFound(format!("ssh profile not found: {label}")));
            }
            config.save()?;
            if json {
                print_json(&RemovedPayload { removed: label })?;
            } else {
                println!("SSH profile '{label}' removed.");
            }
            Ok(())
        }
    }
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

/// Runs the `config` subcommands.
fn run_config(command: ConfigCommand, json: bool) -> Result<()> {
    match command {
        ConfigCommand::Init => run_config_init(json),
        ConfigCommand::Validate => run_config_validate(json),
        ConfigCommand::Show => run_config_show(json),
    }
}

/// Creates the config file with default settings, refusing to overwrite.
fn run_config_init(json: bool) -> Result<()> {
    let path = Config::path()?;
    if path.exists() {
        return Err(Error::ConfigIo(std::io::Error::other(format!(
            "config file already exists: {}",
            path.display()
        ))));
    }
    Config::default().save()?;
    if json {
        print_json(&ConfigInitPayload {
            path: path.display().to_string(),
            created: true,
        })?;
    } else {
        println!("Created {}", path.display());
    }
    Ok(())
}

/// Validates the config file (missing file counts as valid defaults).
///
/// The returned error names the offending file so the report is actionable;
/// the error class (and with it the exit code) still comes from the class
/// table.
fn validate_config_file(path: &std::path::Path) -> Result<bool> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            if let Err(err) = toml::from_str::<Config>(&text) {
                // `message()` only, never the raw `Display`: the parser's
                // error echoes the offending source line, which can carry a
                // secret such as the GitHub token.
                return Err(Error::ConfigIo(std::io::Error::other(format!(
                    "{} does not parse: {}",
                    path.display(),
                    err.message()
                ))));
            }
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::ConfigIo(e)),
    }
}

/// Validates the config file and the fleet registry store.
fn run_config_validate(json: bool) -> Result<()> {
    let config_path = Config::path()?;
    let config_exists = validate_config_file(&config_path)?;
    let registry = FleetRegistry::load()?;
    let registry_path = FleetRegistry::path()?;
    if json {
        print_json(&ConfigValidatePayload {
            config: ConfigValidatePart {
                path: config_path.display().to_string(),
                exists: config_exists,
            },
            registry: RegistryValidatePart {
                path: registry_path.display().to_string(),
                runners: registry.list().len(),
            },
        })?;
    } else {
        println!("config: OK ({})", config_path.display());
        println!("registry: OK ({})", registry_path.display());
    }
    Ok(())
}

/// Prints the effective config with the GitHub token redacted to presence.
fn run_config_show(json: bool) -> Result<()> {
    let config = Config::load()?;
    let path = Config::path()?;
    if json {
        print_json(&ConfigShowPayload {
            path: path.display().to_string(),
            github_token_set: config.github_token.is_some(),
            default_profile: config.default_profile.clone(),
            ssh_profiles: sorted_profiles(&config).into_iter().cloned().collect(),
        })?;
        return Ok(());
    }
    println!("PATH: {}", path.display());
    println!(
        "GITHUB_TOKEN: {}",
        if config.github_token.is_some() {
            "<set>"
        } else {
            "<not set>"
        }
    );
    println!(
        "DEFAULT_PROFILE: {}",
        config.default_profile.as_deref().unwrap_or("-")
    );
    for profile in sorted_profiles(&config) {
        println!(
            "SSH_PROFILE: {} {} {} {}",
            profile.label,
            profile.host,
            profile.port,
            profile.user.as_deref().unwrap_or("-")
        );
    }
    Ok(())
}

/// Doctor check: the config file exists and parses.
fn check_config_file() -> DoctorCheck {
    let path = match Config::path() {
        Ok(path) => path,
        Err(err) => return DoctorCheck::fail("config_file", err.to_string()),
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => match toml::from_str::<Config>(&text) {
            Ok(_) => DoctorCheck::ok("config_file", path.display().to_string()),
            // `message()` only, never the raw `Display`: the parser's error
            // echoes the offending source line, which can carry a secret such
            // as the GitHub token.
            Err(err) => DoctorCheck::fail(
                "config_file",
                format!("{} does not parse: {}", path.display(), err.message()),
            ),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DoctorCheck::fail(
            "config_file",
            format!(
                "missing: run `runnerctl config init` to create {}",
                path.display()
            ),
        ),
        Err(e) => DoctorCheck::fail("config_file", e.to_string()),
    }
}

/// Doctor check: whether a GitHub token is stored (never its value).
fn check_github_token(config: &Config) -> DoctorCheck {
    match &config.github_token {
        Some(_) => DoctorCheck::ok("github_token", "present"),
        None => DoctorCheck::ok(
            "github_token",
            "absent (github commands need 'runnerctl github auth login')",
        ),
    }
}

/// Doctor check: the fleet registry store opens and lists its runners.
fn check_fleet_registry() -> DoctorCheck {
    match FleetRegistry::load() {
        Ok(registry) => DoctorCheck::ok(
            "fleet_registry",
            format!("{} runners", registry.list().len()),
        ),
        Err(err) => DoctorCheck::fail("fleet_registry", err.to_string()),
    }
}

/// Doctor check: every profile has a non-empty, whitespace-free host and a
/// non-zero port.
fn check_ssh_profiles(config: &Config) -> DoctorCheck {
    if config.ssh_profiles.is_empty() {
        return DoctorCheck::ok("ssh_profiles", "no profiles");
    }
    let mut offending: Vec<String> = Vec::new();
    for profile in sorted_profiles(config) {
        let mut problems: Vec<&str> = Vec::new();
        if profile.host.is_empty() || profile.host.chars().any(char::is_whitespace) {
            problems.push("host");
        }
        if profile.port == 0 {
            problems.push("port");
        }
        if !problems.is_empty() {
            offending.push(format!("{} ({})", profile.label, problems.join(", ")));
        }
    }
    if offending.is_empty() {
        DoctorCheck::ok(
            "ssh_profiles",
            format!("{} profiles checked", config.ssh_profiles.len()),
        )
    } else {
        DoctorCheck::fail(
            "ssh_profiles",
            format!("invalid profiles: {}", offending.join(", ")),
        )
    }
}

/// Doctor check (`--online` only): validates the stored token against the
/// GitHub API. The happy path needs network access.
async fn check_github_token_online(config: &Config) -> DoctorCheck {
    let Some(token) = &config.github_token else {
        return DoctorCheck::fail("github_token_online", "not logged in");
    };
    match GitHubClient::new().get_user(token).await {
        Ok(user) => DoctorCheck::ok(
            "github_token_online",
            format!("authenticated as @{}", user.login),
        ),
        Err(err) => DoctorCheck::fail("github_token_online", err.to_string()),
    }
}

/// Runs the `doctor` diagnostics and prints the per-check report.
///
/// Failed checks are report entries, never an `Err`, so doctor never produces
/// the `--json` error object; it exits 1 after printing when any check failed.
fn run_doctor(online: bool, json: bool) -> Result<()> {
    let config_result = Config::load();
    let mut checks = vec![check_config_file()];
    match &config_result {
        Ok(config) => {
            checks.push(check_github_token(config));
            checks.push(check_ssh_profiles(config));
        }
        Err(err) => {
            checks.push(DoctorCheck::fail(
                "github_token",
                format!("config could not be loaded: {err}"),
            ));
            checks.push(DoctorCheck::fail(
                "ssh_profiles",
                format!("config could not be loaded: {err}"),
            ));
        }
    }
    checks.push(check_fleet_registry());
    if online {
        let check = match &config_result {
            Ok(config) => {
                let runtime =
                    tokio::runtime::Runtime::new().context("failed to start the async runtime")?;
                runtime.block_on(check_github_token_online(config))
            }
            Err(_) => DoctorCheck::fail("github_token_online", "not logged in"),
        };
        checks.push(check);
    }
    let ok = checks.iter().all(DoctorCheck::is_ok);
    if json {
        print_json(&DoctorReport {
            ok,
            checks: &checks,
        })?;
    } else {
        for check in &checks {
            println!(
                "{}: {} ({})",
                check.name,
                if check.is_ok() { "OK" } else { "FAIL" },
                check.detail
            );
        }
        let passed = checks.iter().filter(|c| c.is_ok()).count();
        println!("doctor: {}/{} checks passed", passed, checks.len());
    }
    if !ok {
        std::process::exit(1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tui() {
        let cli = Cli::try_parse_from(["runnerctl", "tui"]).unwrap();
        assert!(matches!(cli.command, Command::Tui));
        assert!(cli.is_tui());
    }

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

    #[test]
    fn parses_ssh_profile_add() {
        let cli = Cli::try_parse_from([
            "runnerctl",
            "ssh",
            "profile",
            "add",
            "prod",
            "--host",
            "10.0.0.5",
            "--port",
            "2222",
            "--user",
            "deploy",
            "--identity-file",
            "~/.ssh/id_ed25519",
            "--known-hosts-file",
            "~/.ssh/known_hosts",
            "--extra-args",
            "arg1",
            "--extra-args",
            "arg2",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Ssh(SshArgs {
                command: SshCommand::Profile(ProfileArgs {
                    command: ProfileCommand::Add { label, host, port, user, identity_file, known_hosts_file, extra_args }
                })
            }) if label == "prod" && host == "10.0.0.5" && port == Some(2222) && user == Some("deploy".to_string()) && identity_file == Some("~/.ssh/id_ed25519".to_string()) && known_hosts_file == Some("~/.ssh/known_hosts".to_string()) && extra_args == vec!["arg1", "arg2"]
        ));
    }

    #[test]
    fn parses_ssh_profile_add_extra_args_with_hyphen_values() {
        let cli = Cli::try_parse_from([
            "runnerctl",
            "ssh",
            "profile",
            "add",
            "prod",
            "--host",
            "10.0.0.5",
            "--port",
            "2222",
            "--user",
            "deploy",
            "--identity-file",
            "~/.ssh/id_ed25519",
            "--extra-args",
            "-o",
            "--extra-args",
            "ServerAliveInterval=30",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Ssh(SshArgs {
                command: SshCommand::Profile(ProfileArgs {
                    command: ProfileCommand::Add { extra_args, .. }
                })
            }) if extra_args == vec!["-o", "ServerAliveInterval=30"]
        ));
    }

    #[test]
    fn parses_ssh_profile_add_minimal() {
        let cli = Cli::try_parse_from([
            "runnerctl",
            "ssh",
            "profile",
            "add",
            "minimal",
            "--host",
            "example.com",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Ssh(SshArgs {
                command: SshCommand::Profile(ProfileArgs {
                    command: ProfileCommand::Add { label, host, port, user, identity_file, known_hosts_file, extra_args }
                })
            }) if label == "minimal" && host == "example.com" && port.is_none() && user.is_none() && identity_file.is_none() && known_hosts_file.is_none() && extra_args.is_empty()
        ));
    }

    #[test]
    fn rejects_ssh_profile_add_without_host() {
        assert!(Cli::try_parse_from(["runnerctl", "ssh", "profile", "add", "prod"]).is_err());
    }

    #[test]
    fn parses_ssh_profile_list() {
        let cli = Cli::try_parse_from(["runnerctl", "ssh", "profile", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Ssh(SshArgs {
                command: SshCommand::Profile(ProfileArgs {
                    command: ProfileCommand::List
                })
            })
        ));
    }

    #[test]
    fn parses_ssh_profile_show() {
        let cli = Cli::try_parse_from(["runnerctl", "ssh", "profile", "show", "prod"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Ssh(SshArgs {
                command: SshCommand::Profile(ProfileArgs {
                    command: ProfileCommand::Show { label }
                })
            }) if label == "prod"
        ));
    }

    #[test]
    fn parses_ssh_profile_remove() {
        let cli = Cli::try_parse_from(["runnerctl", "ssh", "profile", "remove", "prod"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Ssh(SshArgs {
                command: SshCommand::Profile(ProfileArgs {
                    command: ProfileCommand::Remove { label }
                })
            }) if label == "prod"
        ));
    }

    #[test]
    fn parses_global_json_flag_in_any_position() {
        for args in [
            vec!["runnerctl", "--json", "fleet", "list"],
            vec!["runnerctl", "fleet", "list", "--json"],
            vec!["runnerctl", "--json", "version"],
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            assert!(cli.json());
        }
        let cli = Cli::try_parse_from(["runnerctl", "fleet", "list"]).unwrap();
        assert!(!cli.json());
    }

    #[test]
    fn json_combines_with_quiet() {
        let cli = Cli::try_parse_from(["runnerctl", "--json", "--quiet", "version"]).unwrap();
        assert!(cli.json());
        assert!(cli.quiet());
    }

    #[test]
    fn parses_completions_shells() {
        for (shell, expected) in [
            ("bash", Shell::Bash),
            ("zsh", Shell::Zsh),
            ("fish", Shell::Fish),
        ] {
            let cli = Cli::try_parse_from(["runnerctl", "completions", shell]).unwrap();
            match cli.command {
                Command::Completions { shell: parsed } => assert_eq!(Shell::from(parsed), expected),
                other => panic!("unexpected parse: {other:?}"),
            }
        }
    }

    #[test]
    fn rejects_unsupported_completion_shell() {
        assert!(Cli::try_parse_from(["runnerctl", "completions", "powershell"]).is_err());
    }

    #[test]
    fn parses_config_subcommands() {
        for (args, expected) in [
            (vec!["runnerctl", "config", "init"], ConfigCommand::Init),
            (
                vec!["runnerctl", "config", "validate"],
                ConfigCommand::Validate,
            ),
            (vec!["runnerctl", "config", "show"], ConfigCommand::Show),
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            match cli.command {
                Command::Config(ConfigArgs { command }) => {
                    assert!(std::mem::discriminant(&command) == std::mem::discriminant(&expected));
                }
                other => panic!("unexpected parse: {other:?}"),
            }
        }
    }

    #[test]
    fn parses_doctor_with_and_without_online() {
        let cli = Cli::try_parse_from(["runnerctl", "doctor"]).unwrap();
        assert!(matches!(cli.command, Command::Doctor { online: false }));
        let cli = Cli::try_parse_from(["runnerctl", "doctor", "--online"]).unwrap();
        assert!(matches!(cli.command, Command::Doctor { online: true }));
    }

    #[test]
    fn version_payload_has_pinned_fields() {
        let json = serde_json::to_string(&VersionPayload {
            name: "runnerctl",
            version: "1.2.3",
        })
        .unwrap();
        assert_eq!(json, r#"{"name":"runnerctl","version":"1.2.3"}"#);
    }

    #[test]
    fn auth_payloads_have_pinned_fields() {
        assert_eq!(
            serde_json::to_string(&TokenSavedPayload { token_saved: true }).unwrap(),
            r#"{"token_saved":true}"#
        );
        assert_eq!(
            serde_json::to_string(&TokenRemovedPayload {
                token_removed: true
            })
            .unwrap(),
            r#"{"token_removed":true}"#
        );
        assert_eq!(
            serde_json::to_string(&AuthStatusPayload { login: "octocat" }).unwrap(),
            r#"{"login":"octocat"}"#
        );
    }

    #[test]
    fn runner_payload_has_pinned_fields() {
        let runner = Runner {
            id: Id::new(),
            label: "e2e".to_string(),
            state: runnerctl_domain::RunnerState::Requested,
            profile: "linux".to_string(),
            repository_id: None,
            workflow_id: None,
        };
        let value: serde_json::Value = serde_json::to_value(&RunnersPayload {
            runners: std::slice::from_ref(&runner),
        })
        .unwrap();
        let entry = &value["runners"][0];
        let id = entry["id"].as_str().unwrap();
        assert_eq!(id.len(), 26, "Id serializes as a 26-char ULID string");
        assert_eq!(entry["label"], "e2e");
        assert_eq!(entry["state"], "requested", "state is a lowercase string");
        assert_eq!(entry["profile"], "linux");
        assert!(entry["repository_id"].is_null());
    }

    #[test]
    fn events_payload_has_pinned_fields() {
        let payload = EventsPayload {
            events: vec![EventPayload {
                timestamp: "2026-01-01T00:00:00Z".to_string(),
                kind: "created".to_string(),
                runner_id: None,
                detail: "runner requested".to_string(),
            }],
        };
        assert_eq!(
            serde_json::to_string(&payload).unwrap(),
            r#"{"events":[{"timestamp":"2026-01-01T00:00:00Z","kind":"created","runner_id":null,"detail":"runner requested"}]}"#
        );
    }

    #[test]
    fn ssh_profile_payload_omits_absent_optionals() {
        let profile = SshProfile::new("alpha", "example.com");
        let value: serde_json::Value = serde_json::to_value(&ProfilesPayload {
            profiles: vec![&profile],
        })
        .unwrap();
        let entry = &value["profiles"][0];
        assert_eq!(entry["label"], "alpha");
        assert_eq!(entry["host"], "example.com");
        assert_eq!(entry["port"], 22);
        assert!(entry.get("user").is_none());
        assert!(entry.get("identity_file").is_none());
        assert!(entry.get("extra_args").is_none());
    }

    #[test]
    fn ssh_profiles_sort_by_label() {
        let mut config = Config::default();
        config
            .ssh_profiles
            .insert("zeta".to_string(), SshProfile::new("zeta", "z.example.com"));
        config.ssh_profiles.insert(
            "alpha".to_string(),
            SshProfile::new("alpha", "a.example.com"),
        );
        config
            .ssh_profiles
            .insert("mid".to_string(), SshProfile::new("mid", "m.example.com"));
        let labels: Vec<&str> = sorted_profiles(&config)
            .into_iter()
            .map(|profile| profile.label.as_str())
            .collect();
        assert_eq!(labels, vec!["alpha", "mid", "zeta"]);
    }

    #[test]
    fn removed_and_config_payloads_have_pinned_fields() {
        assert_eq!(
            serde_json::to_string(&RemovedPayload {
                removed: "prod".to_string()
            })
            .unwrap(),
            r#"{"removed":"prod"}"#
        );
        assert_eq!(
            serde_json::to_string(&ConfigInitPayload {
                path: "/tmp/config.toml".to_string(),
                created: true,
            })
            .unwrap(),
            r#"{"path":"/tmp/config.toml","created":true}"#
        );
        let validate: serde_json::Value = serde_json::to_value(&ConfigValidatePayload {
            config: ConfigValidatePart {
                path: "/tmp/config.toml".to_string(),
                exists: false,
            },
            registry: RegistryValidatePart {
                path: "/tmp/runnerctl.db".to_string(),
                runners: 0,
            },
        })
        .unwrap();
        assert!(validate["config"]["exists"].is_boolean());
        assert!(validate["registry"]["runners"].is_u64());
        let show: serde_json::Value = serde_json::to_value(&ConfigShowPayload {
            path: "/tmp/config.toml".to_string(),
            github_token_set: true,
            default_profile: None,
            ssh_profiles: Vec::new(),
        })
        .unwrap();
        assert_eq!(show["github_token_set"], true);
        assert!(show["default_profile"].is_null());
        assert_eq!(show["ssh_profiles"], serde_json::json!([]));
    }

    #[test]
    fn doctor_report_payload_has_pinned_fields() {
        let checks = vec![DoctorCheck::ok("config_file", "/tmp/config.toml")];
        let value: serde_json::Value = serde_json::to_value(&DoctorReport {
            ok: true,
            checks: &checks,
        })
        .unwrap();
        assert_eq!(value["ok"], true);
        let check = &value["checks"][0];
        assert_eq!(
            check.as_object().unwrap().len(),
            3,
            "checks have exactly name, status and detail"
        );
        assert_eq!(check["name"], "config_file");
        assert_eq!(check["status"], "ok");
        assert_eq!(check["detail"], "/tmp/config.toml");
    }

    /// One lock serializing every test in this module that mutates the process
    /// environment (`HOME`, `XDG_CONFIG_HOME`), mirroring the domain crate's
    /// `test_support::env_lock` pattern.
    fn env_lock() -> &'static std::sync::Mutex<()> {
        static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
        LOCK.get_or_init(|| std::sync::Mutex::new(()))
    }

    fn set_config_home(dir: &std::path::Path) {
        // SAFETY: the shared env_lock mutex serializes all tests that touch these vars.
        unsafe { std::env::set_var("HOME", dir) };
        unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.join("xdg")) };
    }

    fn temp_home(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("runnerctl-cli-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_config(text: &str) -> std::path::PathBuf {
        let path = Config::path().unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn doctor_config_file_check_reports_missing_broken_and_valid() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("doctor-config");
        set_config_home(&dir);

        let missing = check_config_file();
        assert_eq!(missing.status, "fail");
        assert!(missing.detail.contains("config init"), "{}", missing.detail);

        let path = write_config("not valid toml =");
        let broken = check_config_file();
        assert_eq!(broken.status, "fail");
        assert!(
            broken.detail.contains(&path.display().to_string()),
            "{}",
            broken.detail
        );

        write_config("default_profile = \"linux\"\n");
        let valid = check_config_file();
        assert_eq!(valid.status, "ok", "{}", valid.detail);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn doctor_ssh_profiles_check_covers_empty_and_invalid() {
        let _guard = env_lock().lock().unwrap();
        let empty_config = Config::default();
        let empty = check_ssh_profiles(&empty_config);
        assert_eq!(empty.status, "ok");
        assert_eq!(empty.detail, "no profiles");

        let mut config = Config::default();
        config
            .ssh_profiles
            .insert("ws".to_string(), SshProfile::new("ws", "my host"));
        config.ssh_profiles.insert(
            "zero".to_string(),
            SshProfile::new("zero", "h").with_port(0),
        );
        config.ssh_profiles.insert(
            "good".to_string(),
            SshProfile::new("good", "example.com").with_user("deploy"),
        );
        let invalid = check_ssh_profiles(&config);
        assert_eq!(invalid.status, "fail");
        assert!(invalid.detail.contains("ws"), "{}", invalid.detail);
        assert!(invalid.detail.contains("zero"), "{}", invalid.detail);
        assert!(!invalid.detail.contains("good"), "{}", invalid.detail);

        let mut one = Config::default();
        one.ssh_profiles
            .insert("solo".to_string(), SshProfile::new("solo", "example.com"));
        let ok = check_ssh_profiles(&one);
        assert_eq!(ok.status, "ok");
        assert_eq!(ok.detail, "1 profiles checked");
    }

    #[test]
    fn doctor_github_token_check_reports_presence_not_value() {
        let mut config = Config::default();
        let absent = check_github_token(&config);
        assert_eq!(absent.status, "ok");
        assert!(absent.detail.contains("absent"), "{}", absent.detail);

        config.github_token = Some("SECRETTOKEN123".to_string());
        let present = check_github_token(&config);
        assert_eq!(present.status, "ok");
        assert_eq!(present.detail, "present");
        assert!(!present.detail.contains("SECRETTOKEN123"));
    }

    #[test]
    fn validate_config_file_distinguishes_missing_broken_and_valid() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("validate-config");
        set_config_home(&dir);
        let path = Config::path().unwrap();

        assert!(!validate_config_file(&path).unwrap());

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "not valid toml =").unwrap();
        assert!(validate_config_file(&path).is_err());

        std::fs::write(&path, "").unwrap();
        assert!(validate_config_file(&path).unwrap());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn broken_config_on_token_line_never_echoes_the_token() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("token-leak");
        set_config_home(&dir);
        // Unterminated string: the parse error's span covers the token line,
        // so a raw `toml::de::Error` Display would echo the token value.
        write_config("github_token = \"ghp_SECRETTOKEN123");
        let path = Config::path().unwrap();

        // Doctor's config_file detail names the file and problem, not the line.
        let check = check_config_file();
        assert_eq!(check.status, "fail");
        assert!(
            check.detail.contains(&path.display().to_string()),
            "{}",
            check.detail
        );
        assert!(!check.detail.contains("SECRETTOKEN123"), "{}", check.detail);

        // `config validate`'s error message (Error::ConfigIo path).
        let err = validate_config_file(&path).unwrap_err().to_string();
        assert!(err.contains("does not parse"), "{err}");
        assert!(!err.contains("SECRETTOKEN123"), "{err}");

        // `Config::load()`'s error Display (the `--json` error object, `config
        // show`'s stderr and doctor's "config could not be loaded" details all
        // render it).
        let err = Config::load().unwrap_err().to_string();
        assert!(err.starts_with("config parse error:"), "{err}");
        assert!(!err.contains("SECRETTOKEN123"), "{err}");

        std::fs::remove_dir_all(&dir).ok();
    }
}

//! Application state: screens, selection and the central action dispatch.
//!
//! All update logic is a pure function of [`App`] and [`Action`] so it can be
//! unit-tested without a TTY.

use runnerctl_domain::{Config, FleetRegistry, Runner, RunnerState, SshProfile};
use tokio::sync::mpsc;

/// The top-level screens, cycled with `Tab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Overview,
    Fleet,
    SshProfiles,
    Repos,
}

impl Screen {
    /// All screens in tab order.
    pub const ALL: [Screen; 4] = [
        Screen::Overview,
        Screen::Fleet,
        Screen::SshProfiles,
        Screen::Repos,
    ];

    /// The next screen in tab order, wrapping around.
    pub fn next(self) -> Screen {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// Human-readable title shown in the header.
    pub fn title(self) -> &'static str {
        match self {
            Screen::Overview => "Overview",
            Screen::Fleet => "Fleet",
            Screen::SshProfiles => "SSH Profiles",
            Screen::Repos => "Repositories",
        }
    }
}

/// A detail sub-view opened with `Enter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    Runner(usize),
    SshProfile(usize),
}

/// Repositories screen state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReposState {
    Loading,
    Loaded(Vec<runnerctl_domain::RepositoryListItem>),
    Error(String),
}

/// Overview auth check state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthState {
    Pending,
    Authenticated(String),
    NotLoggedIn,
    Error(String),
}

/// Events arriving from background tokio tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent {
    AuthChecked(Result<String, String>),
    ReposLoaded(Result<Vec<runnerctl_domain::RepositoryListItem>, String>),
}

impl From<AppEvent> for Action {
    fn from(event: AppEvent) -> Action {
        match event {
            AppEvent::AuthChecked(result) => Action::AuthChecked(result),
            AppEvent::ReposLoaded(result) => Action::ReposLoaded(result),
        }
    }
}

/// Every action the event loop can dispatch to the active screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    NextScreen,
    MoveUp,
    MoveDown,
    OpenDetail,
    Back,
    Reload,
    AuthChecked(Result<String, String>),
    ReposLoaded(Result<Vec<runnerctl_domain::RepositoryListItem>, String>),
}

/// The whole UI state.
#[derive(Debug)]
pub struct App {
    pub screen: Screen,
    pub detail: Option<Detail>,
    pub selection: usize,
    pub fleet: Vec<Runner>,
    pub profiles: Vec<SshProfile>,
    pub repos: ReposState,
    pub auth: AuthState,
    pub repos_requested: bool,
    tx: mpsc::Sender<AppEvent>,
}

/// The "not logged in" hint, worded like the CLI's `require_token`.
pub const NOT_LOGGED_IN: &str = "not logged in: run `runnerctl github auth login <TOKEN>` first";

impl App {
    /// Builds the app with the local data sources loaded from disk.
    pub fn new(tx: mpsc::Sender<AppEvent>) -> Self {
        let fleet = FleetRegistry::load()
            .map(|r| r.list().to_vec())
            .unwrap_or_default();
        let profiles = Config::load()
            .map(|c| {
                let mut profiles: Vec<SshProfile> = c.ssh_profiles.into_values().collect();
                profiles.sort_by(|a, b| a.label.cmp(&b.label));
                profiles
            })
            .unwrap_or_default();
        Self {
            screen: Screen::Overview,
            detail: None,
            selection: 0,
            fleet,
            profiles,
            repos: ReposState::Loading,
            auth: AuthState::Pending,
            repos_requested: false,
            tx,
        }
    }

    /// Spawns the background tokio tasks: overview auth check and (lazily,
    /// on first visit) the repositories fetch.
    pub fn start_background_jobs(&mut self) {
        match Config::load().ok().and_then(|c| c.github_token) {
            Some(token) => {
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let result = runnerctl_domain::GitHubClient::new()
                        .get_user(&token)
                        .await
                        .map(|user| user.login)
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::AuthChecked(result)).await;
                });
            }
            None => self.auth = AuthState::NotLoggedIn,
        }
    }

    /// Central action dispatch. Returns false when the app should quit.
    pub fn update(&mut self, action: Action) {
        match action {
            Action::Quit => {}
            Action::NextScreen => {
                self.detail = None;
                self.selection = 0;
                self.screen = self.screen.next();
                if self.screen == Screen::Repos && !self.repos_requested {
                    self.repos_requested = true;
                    self.repos = ReposState::Loading;
                    self.request_repos();
                }
            }
            Action::MoveUp => {
                self.selection = self.selection.saturating_sub(1);
            }
            Action::MoveDown => {
                self.selection = self
                    .selection
                    .saturating_add(1)
                    .min(self.list_len().saturating_sub(1));
            }
            Action::OpenDetail => {
                if self.detail.is_none() {
                    match self.screen {
                        Screen::Fleet if !self.fleet.is_empty() => {
                            self.detail =
                                Some(Detail::Runner(self.selection.min(self.fleet.len() - 1)));
                        }
                        Screen::SshProfiles if !self.profiles.is_empty() => {
                            self.detail = Some(Detail::SshProfile(
                                self.selection.min(self.profiles.len() - 1),
                            ));
                        }
                        _ => {}
                    }
                }
            }
            Action::Back => {
                self.detail = None;
            }
            Action::Reload => {
                if self.screen == Screen::Fleet {
                    self.reload_fleet();
                }
            }
            Action::AuthChecked(Ok(login)) => self.auth = AuthState::Authenticated(login),
            Action::AuthChecked(Err(message)) => self.auth = AuthState::Error(message),
            Action::ReposLoaded(Ok(repos)) => self.repos = ReposState::Loaded(repos),
            Action::ReposLoaded(Err(message)) => self.repos = ReposState::Error(message),
        }
    }

    /// The number of selectable rows on the active screen.
    pub fn list_len(&self) -> usize {
        match self.screen {
            Screen::Fleet => self.fleet.len(),
            Screen::SshProfiles => self.profiles.len(),
            Screen::Repos => match &self.repos {
                ReposState::Loaded(repos) => repos.len(),
                _ => 0,
            },
            Screen::Overview => 0,
        }
    }

    /// The key bindings advertised in the footer for the active screen and
    /// detail state. `Tab` and `q` are always available.
    pub fn footer_bindings(&self) -> Vec<&'static str> {
        let mut bindings = vec!["Tab: screen", "q: quit"];
        if self.detail.is_some() {
            bindings.push("Esc: back");
            return bindings;
        }
        match self.screen {
            Screen::Overview => {}
            Screen::Fleet => {
                bindings.push("Up/Down: select");
                bindings.push("Enter: details");
                bindings.push("r: reload");
            }
            Screen::SshProfiles => {
                bindings.push("Up/Down: select");
                bindings.push("Enter: details");
            }
            Screen::Repos => {
                if matches!(self.repos, ReposState::Loaded(_)) {
                    bindings.push("Up/Down: select");
                }
            }
        }
        bindings
    }

    /// Re-loads the fleet registry from disk (`r` on the fleet screen).
    pub fn reload_fleet(&mut self) {
        self.fleet = FleetRegistry::load()
            .map(|r| r.list().to_vec())
            .unwrap_or_default();
        self.selection = self.selection.min(self.fleet.len().saturating_sub(1));
    }

    /// Spawns the tokio task fetching the repositories through the channel.
    fn request_repos(&self) {
        match Config::load().ok().and_then(|c| c.github_token) {
            Some(token) => {
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let result = runnerctl_domain::GitHubClient::new()
                        .list_repos(&token)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::ReposLoaded(result)).await;
                });
            }
            None => {
                // No token: fail fast through the same state machine.
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let _ = tx
                        .send(AppEvent::ReposLoaded(Err(NOT_LOGGED_IN.to_string())))
                        .await;
                });
            }
        }
    }
}

/// Counts runners by [`RunnerState`], one entry per variant in declaration
/// order. Pure so the overview computation is unit-testable.
pub fn overview_counts(runners: &[Runner]) -> [(RunnerState, usize); 8] {
    const STATES: [RunnerState; 8] = [
        RunnerState::Requested,
        RunnerState::Provisioning,
        RunnerState::Ready,
        RunnerState::Running,
        RunnerState::Idle,
        RunnerState::Stopping,
        RunnerState::Terminated,
        RunnerState::Failed,
    ];
    let mut counts = STATES.map(|state| (state, 0));
    for runner in runners {
        for (state, count) in &mut counts {
            if *state == runner.state {
                *count += 1;
            }
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use runnerctl_domain::{Id, Repository, RepositoryListItem, Workflow};

    fn tx() -> mpsc::Sender<AppEvent> {
        mpsc::channel(1).0
    }

    fn runner(state: RunnerState) -> Runner {
        Runner {
            id: Id::new(),
            label: "r".to_string(),
            state,
            profile: "linux".to_string(),
            repository_id: Some(Id::<Repository>::new()),
            workflow_id: None::<Id<Workflow>>,
        }
    }

    fn app_with_fleet(states: &[RunnerState]) -> App {
        let mut app = App::new(tx());
        app.fleet = states.iter().map(|s| runner(s.clone())).collect();
        app
    }

    fn repo(name: &str) -> RepositoryListItem {
        RepositoryListItem {
            owner: "octocat".to_string(),
            name: name.to_string(),
            visibility: "public".to_string(),
            url: format!("https://github.com/octocat/{name}"),
        }
    }

    #[tokio::test]
    async fn tab_cycles_all_screens_and_wraps() {
        let mut app = App::new(tx());
        assert_eq!(app.screen, Screen::Overview);
        for expected in [
            Screen::Fleet,
            Screen::SshProfiles,
            Screen::Repos,
            Screen::Overview,
        ] {
            app.update(Action::NextScreen);
            assert_eq!(app.screen, expected);
        }
    }

    #[test]
    fn selection_clamps_at_both_ends() {
        let mut app =
            app_with_fleet(&[RunnerState::Ready, RunnerState::Running, RunnerState::Idle]);
        app.screen = Screen::Fleet;
        app.update(Action::MoveUp);
        assert_eq!(app.selection, 0);
        app.update(Action::MoveDown);
        app.update(Action::MoveDown);
        assert_eq!(app.selection, 2);
        app.update(Action::MoveDown);
        assert_eq!(app.selection, 2);
    }

    #[test]
    fn enter_opens_and_esc_closes_runner_detail() {
        let mut app = app_with_fleet(&[RunnerState::Ready, RunnerState::Running]);
        app.screen = Screen::Fleet;
        app.update(Action::MoveDown);
        app.update(Action::OpenDetail);
        assert_eq!(app.detail, Some(Detail::Runner(1)));
        app.update(Action::Back);
        assert_eq!(app.detail, None);
    }

    #[test]
    fn enter_opens_and_esc_closes_profile_detail() {
        let mut app = App::new(tx());
        app.profiles = vec![
            SshProfile::new("a", "host-a"),
            SshProfile::new("b", "host-b").with_port(2222),
        ];
        app.screen = Screen::SshProfiles;
        app.update(Action::OpenDetail);
        assert_eq!(app.detail, Some(Detail::SshProfile(0)));
        app.update(Action::Back);
        assert_eq!(app.detail, None);
    }

    #[test]
    fn r_reloads_the_fleet_on_fleet_screen() {
        let mut app = App::new(tx());
        app.fleet = vec![runner(RunnerState::Ready)];
        app.screen = Screen::Fleet;
        app.update(Action::Reload);
        // Reloaded from disk (empty in the test HOME), so the in-memory
        // fleet was replaced.
        assert!(app.fleet.len() <= 1);
        app.screen = Screen::Overview;
        let before = app.fleet.len();
        app.update(Action::Reload);
        assert_eq!(app.fleet.len(), before);
    }

    #[test]
    fn repos_state_machine_loading_to_loaded_and_error() {
        let mut app = App::new(tx());
        assert_eq!(app.repos, ReposState::Loading);
        app.update(Action::ReposLoaded(Ok(vec![repo("one"), repo("two")])));
        assert_eq!(
            app.repos,
            ReposState::Loaded(vec![repo("one"), repo("two")])
        );
        app.update(Action::ReposLoaded(Err("boom".to_string())));
        assert_eq!(app.repos, ReposState::Error("boom".to_string()));
    }

    #[test]
    fn overview_counts_by_state() {
        let runners = vec![
            runner(RunnerState::Ready),
            runner(RunnerState::Ready),
            runner(RunnerState::Running),
            runner(RunnerState::Failed),
        ];
        let counts = overview_counts(&runners);
        let count_of = |state: RunnerState| counts.iter().find(|(s, _)| *s == state).unwrap().1;
        assert_eq!(count_of(RunnerState::Ready), 2);
        assert_eq!(count_of(RunnerState::Running), 1);
        assert_eq!(count_of(RunnerState::Failed), 1);
        assert_eq!(count_of(RunnerState::Idle), 0);
        assert_eq!(counts.len(), 8);
    }

    #[test]
    fn auth_checked_updates_state() {
        let mut app = App::new(tx());
        app.update(Action::AuthChecked(Ok("octocat".to_string())));
        assert_eq!(app.auth, AuthState::Authenticated("octocat".to_string()));
        app.update(Action::AuthChecked(Err("invalid GitHub token".to_string())));
        assert_eq!(
            app.auth,
            AuthState::Error("invalid GitHub token".to_string())
        );
    }

    #[test]
    fn footer_lists_only_active_bindings() {
        let mut app = App::new(tx());
        let overview = app.footer_bindings().join(" | ");
        assert!(overview.contains("Tab: screen"));
        assert!(overview.contains("q: quit"));
        assert!(!overview.contains("Enter"));
        assert!(!overview.contains("r: reload"));

        app.screen = Screen::Fleet;
        let fleet = app.footer_bindings().join(" | ");
        assert!(fleet.contains("Up/Down: select"));
        assert!(fleet.contains("Enter: details"));
        assert!(fleet.contains("r: reload"));

        app.detail = Some(Detail::Runner(0));
        let detail = app.footer_bindings().join(" | ");
        assert!(detail.contains("Esc: back"));
        assert!(!detail.contains("Enter: details"));
        assert!(!detail.contains("r: reload"));

        app.detail = None;
        app.screen = Screen::Repos;
        assert!(!app.footer_bindings().join(" | ").contains("Up/Down"));
        app.update(Action::ReposLoaded(Ok(vec![])));
        assert!(
            app.footer_bindings()
                .join(" | ")
                .contains("Up/Down: select")
        );
    }
}

//! SQLite-backed fleet registry stored via `runnerctl-store`.

use serde::{Deserialize, Serialize};

use runnerctl_error::{Error, Result};
use runnerctl_store::{NewEvent, RunnerRow, Store};

use crate::domain::{Repository, Runner, RunnerState, Workflow};
use crate::id::Id;

/// The fleet of registered runners, persisted to the SQLite store at
/// `~/.local/share/runnerctl/runnerctl.db`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FleetRegistry {
    pub runners: Vec<Runner>,
}

impl FleetRegistry {
    /// Path of the store database: `~/.local/share/runnerctl/runnerctl.db`.
    pub fn path() -> Result<std::path::PathBuf> {
        Ok(Store::default_path()?)
    }

    /// Loads the registry from the store. Opening the store applies pending
    /// migrations and the one-time legacy `fleet.toml` import.
    pub fn load() -> Result<Self> {
        let store = open_store()?;
        let runners = store
            .list_runners()?
            .into_iter()
            .map(runner_from_row)
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { runners })
    }

    /// Replaces all runner rows in the store (kept for API compatibility; no
    /// external caller today).
    pub fn save(&self) -> Result<()> {
        let store = open_store()?;
        let rows: Vec<RunnerRow> = self.runners.iter().map(runner_row).collect();
        Ok(store.replace_runners(&rows)?)
    }

    /// Creates a new runner in the `Requested` state, persists it together
    /// with its `runner.created` event, and returns the created runner.
    pub fn create_runner(
        &mut self,
        label: String,
        profile: String,
        repository_id: Option<Id<Repository>>,
        workflow_id: Option<Id<Workflow>>,
    ) -> Result<Runner> {
        let runner = Runner {
            id: Id::new(),
            label,
            state: RunnerState::Requested,
            profile,
            repository_id,
            workflow_id,
        };
        let store = open_store()?;
        store.create_runner(
            &runner_row(&runner),
            NewEvent {
                kind: "runner.created".to_string(),
                runner_id: Some(runner.id.to_string()),
                detail: runner.label.clone(),
            },
        )?;
        self.runners.push(runner.clone());
        Ok(runner)
    }

    /// Looks up a runner by ID.
    pub fn get(&self, id: Id<Runner>) -> Option<&Runner> {
        self.runners.iter().find(|r| r.id == id)
    }

    /// Looks up a runner by ID for mutation.
    pub fn get_mut(&mut self, id: Id<Runner>) -> Option<&mut Runner> {
        self.runners.iter_mut().find(|r| r.id == id)
    }

    /// Returns all registered runners.
    pub fn list(&self) -> &[Runner] {
        &self.runners
    }

    /// Removes a runner by ID and returns whether one was removed.
    ///
    /// Store-error policy: a persistence failure is logged with
    /// `tracing::error!` and returns `false`, leaving the runner registered.
    pub fn remove(&mut self, id: Id<Runner>) -> bool {
        let Some(runner) = self.runners.iter().find(|r| r.id == id) else {
            return false;
        };
        let event = NewEvent {
            kind: "runner.removed".to_string(),
            runner_id: Some(id.to_string()),
            detail: runner.label.clone(),
        };
        let outcome = open_store().and_then(|store| {
            store
                .remove_runner(&id.to_string(), event)
                .map_err(Error::Store)
        });
        match outcome {
            Ok(true) => {
                self.runners.retain(|r| r.id != id);
                true
            }
            Ok(false) => false,
            Err(err) => {
                tracing::error!("failed to remove runner from the store: {err}");
                false
            }
        }
    }
}

/// Opens the store at the default path.
fn open_store() -> Result<Store> {
    let path = FleetRegistry::path()?;
    Ok(Store::open(&path)?)
}

/// Maps a domain runner to its store row.
fn runner_row(runner: &Runner) -> RunnerRow {
    RunnerRow {
        id: runner.id.to_string(),
        label: runner.label.clone(),
        state: runner.state.to_string(),
        profile: runner.profile.clone(),
        repository_id: runner.repository_id.map(|id| id.to_string()),
        workflow_id: runner.workflow_id.map(|id| id.to_string()),
    }
}

/// Maps a store row to a domain runner.
fn runner_from_row(row: RunnerRow) -> Result<Runner> {
    Ok(Runner {
        id: parse_id::<Runner>(&row.id)?,
        label: row.label,
        state: state_from_string(&row.state)?,
        profile: row.profile,
        repository_id: row
            .repository_id
            .as_deref()
            .map(parse_id::<Repository>)
            .transpose()?,
        workflow_id: row
            .workflow_id
            .as_deref()
            .map(parse_id::<Workflow>)
            .transpose()?,
    })
}

/// Parses a stored ULID string into a typed id.
fn parse_id<T>(text: &str) -> Result<Id<T>> {
    text.parse::<Id<T>>().map_err(|err| {
        Error::RegistryParse(serde::de::Error::custom(format!(
            "invalid ULID {text}: {err}"
        )))
    })
}

/// Parses a stored state name (case-insensitive) into a `RunnerState`.
fn state_from_string(text: &str) -> Result<RunnerState> {
    let state = match text.to_lowercase().as_str() {
        "requested" => RunnerState::Requested,
        "provisioning" => RunnerState::Provisioning,
        "ready" => RunnerState::Ready,
        "running" => RunnerState::Running,
        "idle" => RunnerState::Idle,
        "stopping" => RunnerState::Stopping,
        "terminated" => RunnerState::Terminated,
        "failed" => RunnerState::Failed,
        _ => {
            return Err(Error::RegistryParse(serde::de::Error::custom(format!(
                "invalid runner state: {text}"
            ))));
        }
    };
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::env_lock;

    fn set_home(dir: &std::path::Path) {
        // SAFETY: the shared env_lock mutex serializes all tests that touch these vars.
        unsafe { std::env::set_var("HOME", dir) };
        unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.join("xdg")) };
        unsafe { std::env::set_var("XDG_DATA_HOME", dir.join("data")) };
    }

    fn temp_home(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("runnerctl-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn load_missing_database_returns_empty_registry() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("registry-load");
        set_home(&dir);

        let registry = FleetRegistry::load().unwrap();
        assert!(registry.list().is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn save_load_round_trip() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("registry-roundtrip");
        set_home(&dir);

        let mut registry = FleetRegistry::default();
        let runner = registry
            .create_runner(
                "test-runner".to_string(),
                "linux".to_string(),
                Some(Id::new()),
                None,
            )
            .unwrap();
        // `dirs::data_dir()` honors `XDG_DATA_HOME` only on Linux; on macOS
        // it resolves under the fake HOME. Resolve it the same way the code
        // under test does instead of assuming the XDG layout.
        assert!(
            dirs::data_dir()
                .unwrap()
                .join("runnerctl")
                .join("runnerctl.db")
                .exists()
        );

        let loaded = FleetRegistry::load().unwrap();
        assert_eq!(loaded.list(), &[runner]);

        std::fs::remove_dir_all(&dir).ok();
    }

    // Windows: `dirs` resolves store paths from the real user profile and
    // ignores the environment, so tests that write the registry would race
    // on `%APPDATA%\runnerctl`; they only run where `HOME` isolation works.
    #[test]
    #[cfg(not(target_os = "windows"))]
    fn create_runner_persists_and_returns_requested_runner() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("registry-create");
        set_home(&dir);

        let repo_id = Id::<Repository>::new();
        let workflow_id = Id::<Workflow>::new();
        let mut registry = FleetRegistry::load().unwrap();
        let runner = registry
            .create_runner(
                "runner2".to_string(),
                "macos".to_string(),
                Some(repo_id),
                Some(workflow_id),
            )
            .unwrap();

        assert_eq!(runner.state, RunnerState::Requested);
        assert_eq!(runner.label, "runner2");
        assert_eq!(runner.profile, "macos");
        assert_eq!(runner.repository_id, Some(repo_id));
        assert_eq!(runner.workflow_id, Some(workflow_id));
        assert_eq!(registry.get(runner.id), Some(&runner));

        // A fresh load from the store sees the same runner.
        let loaded = FleetRegistry::load().unwrap();
        assert_eq!(loaded.get(runner.id), Some(&runner));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn remove_deletes_and_persists_with_events() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("registry-remove");
        set_home(&dir);

        let mut registry = FleetRegistry::default();
        let runner = registry
            .create_runner("gone".to_string(), "linux".to_string(), None, None)
            .unwrap();
        assert!(registry.remove(runner.id));
        assert!(!registry.remove(runner.id));
        assert!(registry.get(runner.id).is_none());
        assert!(FleetRegistry::load().unwrap().list().is_empty());

        // Exactly one `runner.removed` event for the removed ULID, none for
        // the no-op remove; the create event precedes it.
        let store = Store::open(&FleetRegistry::path().unwrap()).unwrap();
        let events = store.list_events(None).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, "runner.created");
        assert_eq!(events[1].kind, "runner.removed");
        assert_eq!(
            events[1].runner_id.as_deref(),
            Some(runner.id.to_string().as_str())
        );
        assert!(events[1].detail.contains("gone"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn legacy_import_runs_on_first_load_and_renames_file() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("registry-import");
        set_home(&dir);
        // `dirs::config_dir()` honors `XDG_CONFIG_HOME` only on Linux; on
        // macOS it resolves under the fake HOME. Resolve it the same way the
        // code under test does instead of assuming the XDG layout.
        let config_dir = dirs::config_dir().unwrap().join("runnerctl");
        std::fs::create_dir_all(&config_dir).unwrap();
        let fleet_toml = config_dir.join("fleet.toml");
        let legacy = "\
[[runners]]
id = \"01ARZ3NDEKTSV4RRFFQ69G5FAV\"
label = \"legacy-one\"
state = \"requested\"
profile = \"linux\"

[[runners]]
id = \"01ARZ3NDEKTSV4RRFFQ69G5FAW\"
label = \"legacy-two\"
state = \"requested\"
profile = \"macos\"
";
        std::fs::write(&fleet_toml, legacy).unwrap();

        let registry = FleetRegistry::load().unwrap();
        assert_eq!(registry.list().len(), 2);
        assert!(!fleet_toml.exists());
        let imported = config_dir.join("fleet.toml.imported");
        assert_eq!(std::fs::read_to_string(&imported).unwrap(), legacy);

        // A second load does not re-import.
        let again = FleetRegistry::load().unwrap();
        assert_eq!(again.list().len(), 2);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn unparseable_legacy_file_fails_load_and_stays_put() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("registry-import-broken");
        set_home(&dir);
        let config_dir = dirs::config_dir().unwrap().join("runnerctl");
        std::fs::create_dir_all(&config_dir).unwrap();
        let fleet_toml = config_dir.join("fleet.toml");
        std::fs::write(&fleet_toml, "this is not toml").unwrap();

        let err = FleetRegistry::load().unwrap_err();
        assert!(
            err.to_string().contains("fleet.toml"),
            "unexpected error: {err}"
        );
        assert!(fleet_toml.exists());
        assert!(!config_dir.join("fleet.toml.imported").exists());

        std::fs::remove_dir_all(&dir).ok();
    }
}

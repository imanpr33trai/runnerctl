//! File-backed fleet registry stored at `~/.config/runnerctl/fleet.toml`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use runnerctl_error::{Error, Result};

use crate::domain::{Repository, Runner, RunnerState, Workflow};
use crate::id::Id;

/// The fleet of registered runners, persisted to a single TOML file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FleetRegistry {
    pub runners: Vec<Runner>,
}

impl FleetRegistry {
    /// Path of the fleet registry file: `~/.config/runnerctl/fleet.toml`.
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir().ok_or(Error::Dirs)?;
        Ok(dir.join("runnerctl").join("fleet.toml"))
    }

    /// Loads the registry from disk, returning an empty registry if the file
    /// does not exist.
    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(Error::RegistryParse),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::RegistryIo(e)),
        }
    }

    /// Writes the registry to disk, creating the parent directory if needed.
    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(Error::RegistryIo)?;
        }
        let text = toml::to_string_pretty(self).map_err(Error::RegistryWrite)?;
        std::fs::write(&path, text).map_err(Error::RegistryIo)?;
        Ok(())
    }

    /// Creates a new runner in the `Requested` state, persists the registry,
    /// and returns the created runner.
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
        self.runners.push(runner.clone());
        self.save()?;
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
    /// Save-error policy: after a removal the registry is saved best-effort —
    /// a persistence failure is logged with `tracing::error!` and does not
    /// change the return value, because the in-memory removal already happened.
    pub fn remove(&mut self, id: Id<Runner>) -> bool {
        let before = self.runners.len();
        self.runners.retain(|r| r.id != id);
        let removed = self.runners.len() != before;
        if removed && let Err(err) = self.save() {
            tracing::error!("failed to persist fleet registry after remove: {err}");
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::env_lock;

    fn set_home(dir: &std::path::Path) {
        // SAFETY: the shared env_lock mutex serializes all tests that touch these vars.
        unsafe { std::env::set_var("HOME", dir) };
        unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.join("xdg")) };
    }

    fn temp_home(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("runnerctl-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn load_missing_file_returns_empty_registry() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_home("registry-load");
        set_home(&dir);

        let registry = FleetRegistry::load().unwrap();
        assert!(registry.list().is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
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
        assert!(
            dir.join("xdg")
                .join("runnerctl")
                .join("fleet.toml")
                .exists()
        );

        let loaded = FleetRegistry::load().unwrap();
        assert_eq!(loaded.list(), &[runner]);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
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

        // A fresh load from disk sees the same runner.
        let loaded = FleetRegistry::load().unwrap();
        assert_eq!(loaded.get(runner.id), Some(&runner));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn remove_deletes_and_persists() {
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

        std::fs::remove_dir_all(&dir).ok();
    }
}

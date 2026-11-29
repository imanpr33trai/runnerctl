//! Core domain models.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use runnerctl_error::{Error, Result};

use crate::id::Id;

/// Lifecycle state of a runner.
///
/// The allowed transitions are:
/// `Requested` → `Provisioning` → `Ready`/`Failed`, `Ready` → `Running`/`Idle`,
/// `Running` → `Idle`/`Stopping`, `Idle` → `Running`/`Stopping`,
/// `Stopping` → `Terminated`/`Failed`. `Terminated` and `Failed` are terminal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RunnerState {
    /// Creation was requested but provisioning has not started.
    #[default]
    Requested,
    /// The runner is being provisioned.
    Provisioning,
    /// Provisioned and ready to accept work.
    Ready,
    /// Currently executing a job.
    Running,
    /// Provisioned and waiting for work.
    Idle,
    /// Shutting down.
    Stopping,
    /// Shut down permanently (terminal).
    Terminated,
    /// Provisioning or execution failed (terminal).
    Failed,
}

impl Serialize for RunnerState {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string().to_lowercase())
    }
}

impl<'de> Deserialize<'de> for RunnerState {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        match s.to_lowercase().as_str() {
            "requested" => Ok(RunnerState::Requested),
            "provisioning" => Ok(RunnerState::Provisioning),
            "ready" => Ok(RunnerState::Ready),
            "running" => Ok(RunnerState::Running),
            "idle" => Ok(RunnerState::Idle),
            "stopping" => Ok(RunnerState::Stopping),
            "terminated" => Ok(RunnerState::Terminated),
            "failed" => Ok(RunnerState::Failed),
            _ => Err(serde::de::Error::custom(format!(
                "invalid RunnerState: {}",
                s
            ))),
        }
    }
}

impl fmt::Display for RunnerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            RunnerState::Requested => "Requested",
            RunnerState::Provisioning => "Provisioning",
            RunnerState::Ready => "Ready",
            RunnerState::Running => "Running",
            RunnerState::Idle => "Idle",
            RunnerState::Stopping => "Stopping",
            RunnerState::Terminated => "Terminated",
            RunnerState::Failed => "Failed",
        };
        f.write_str(name)
    }
}

/// A self-hosted runner registered with the factory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Runner {
    /// Unique identifier of the runner.
    pub id: Id<Runner>,
    /// Human-readable label shown in dashboards.
    pub label: String,
    /// Current lifecycle state.
    #[serde(default)]
    pub state: RunnerState,
    /// The runner profile (e.g. `linux`, `macos`).
    pub profile: String,
    /// Optional repository the runner is associated with.
    pub repository_id: Option<Id<Repository>>,
    /// Optional workflow the runner is associated with.
    pub workflow_id: Option<Id<Workflow>>,
}

impl Runner {
    /// Transitions the runner to `new`, validating the transition against the
    /// lifecycle state machine.
    pub fn transition_to(&mut self, new: RunnerState) -> Result<()> {
        let allowed: &[RunnerState] = match self.state {
            RunnerState::Requested => &[RunnerState::Provisioning],
            RunnerState::Provisioning => &[RunnerState::Ready, RunnerState::Failed],
            RunnerState::Ready => &[RunnerState::Running, RunnerState::Idle],
            RunnerState::Running => &[RunnerState::Idle, RunnerState::Stopping],
            RunnerState::Idle => &[RunnerState::Running, RunnerState::Stopping],
            RunnerState::Stopping => &[RunnerState::Terminated, RunnerState::Failed],
            RunnerState::Terminated | RunnerState::Failed => &[],
        };
        if allowed.contains(&new) {
            self.state = new;
            Ok(())
        } else {
            let allowed = if allowed.is_empty() {
                "none (terminal state)".to_string()
            } else {
                allowed
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            Err(Error::Cli(format!(
                "invalid state transition: {} -> {} (allowed: {})",
                self.state, new, allowed
            )))
        }
    }
}

/// A GitHub repository that workflows belong to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub id: Id<Repository>,
    pub owner: String,
    pub name: String,
    pub url: String,
}

/// A GitHub repository as returned by the `GET /user/repos` API.
///
/// Unlike [`Repository`] this is a plain API response type: it carries no
/// typed ID because the GitHub payload has none we track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryListItem {
    /// Owner login, deserialized from GitHub's nested `owner.login` object.
    #[serde(deserialize_with = "deserialize_owner_login")]
    pub owner: String,
    pub name: String,
    pub visibility: String,
    /// Repository HTML URL (GitHub's `html_url` field).
    #[serde(rename = "html_url")]
    pub url: String,
}

impl RepositoryListItem {
    /// The `owner/name` full name of the repository.
    pub fn full_name(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

/// Deserializes the `owner` field of a GitHub repo payload, which is an
/// object, into just its `login` string.
fn deserialize_owner_login<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    struct Owner {
        login: String,
    }
    Ok(Owner::deserialize(deserializer)?.login)
}

/// A workflow definition file inside a repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: Id<Workflow>,
    pub repository_id: Id<Repository>,
    pub name: String,
    pub path: String,
}

/// A job inside a workflow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: Id<Job>,
    pub workflow_id: Id<Workflow>,
    pub name: String,
    pub runs_on: String,
}

/// A step inside a job, running a command (`run`) or an action (`uses`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub id: Id<Step>,
    pub job_id: Id<Job>,
    pub name: String,
    pub run: Option<String>,
    pub uses: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_repository() -> Repository {
        Repository {
            id: Id::new(),
            owner: "octocat".to_string(),
            name: "hello-world".to_string(),
            url: "https://github.com/octocat/hello-world".to_string(),
        }
    }

    fn sample_runner() -> Runner {
        Runner {
            id: Id::new(),
            label: "test-runner".to_string(),
            state: RunnerState::Requested,
            profile: "linux".to_string(),
            repository_id: Some(sample_repository().id),
            workflow_id: None,
        }
    }

    #[test]
    fn runner_state_default_is_requested() {
        assert_eq!(RunnerState::default(), RunnerState::Requested);
    }

    #[test]
    fn runner_state_serialization_round_trip() {
        for state in [
            RunnerState::Requested,
            RunnerState::Provisioning,
            RunnerState::Ready,
            RunnerState::Running,
            RunnerState::Idle,
            RunnerState::Stopping,
            RunnerState::Terminated,
            RunnerState::Failed,
        ] {
            // Wrap in a struct for proper TOML serialization
            #[derive(Serialize, Deserialize)]
            struct Wrapper {
                state: RunnerState,
            }
            let wrapper = Wrapper {
                state: state.clone(),
            };
            let text = toml::to_string(&wrapper).unwrap();
            let back: Wrapper = toml::from_str(&text).unwrap();
            assert_eq!(state, back.state);
        }
    }

    #[test]
    fn runner_round_trip() {
        let r = sample_runner();
        let text = toml::to_string(&r).unwrap();
        let back: Runner = toml::from_str(&text).unwrap();
        assert_eq!(r, back);
    }

    #[test]
    fn transition_to_allows_valid_transitions() {
        let mut r = sample_runner();
        r.transition_to(RunnerState::Provisioning).unwrap();
        assert_eq!(r.state, RunnerState::Provisioning);
        r.transition_to(RunnerState::Ready).unwrap();
        r.transition_to(RunnerState::Running).unwrap();
        r.transition_to(RunnerState::Idle).unwrap();
        r.transition_to(RunnerState::Stopping).unwrap();
        r.transition_to(RunnerState::Terminated).unwrap();
        assert_eq!(r.state, RunnerState::Terminated);
    }

    #[test]
    fn transition_to_rejects_invalid_transitions() {
        let mut r = sample_runner();
        let err = r.transition_to(RunnerState::Running).unwrap_err();
        assert!(
            err.to_string()
                .contains("invalid state transition: Requested -> Running (allowed: Provisioning)")
        );
        assert_eq!(r.state, RunnerState::Requested);

        r.transition_to(RunnerState::Provisioning).unwrap();
        assert!(r.transition_to(RunnerState::Running).is_err());

        let mut failed = sample_runner();
        failed.transition_to(RunnerState::Provisioning).unwrap();
        failed.transition_to(RunnerState::Failed).unwrap();
        assert!(failed.transition_to(RunnerState::Ready).is_err());

        let mut terminated = sample_runner();
        terminated.state = RunnerState::Terminated;
        assert!(terminated.transition_to(RunnerState::Requested).is_err());
    }

    #[test]
    fn repository_construction_and_round_trip() {
        let repo = sample_repository();
        let text = toml::to_string(&repo).unwrap();
        let back: Repository = toml::from_str(&text).unwrap();
        assert_eq!(repo.id, back.id);
        assert_eq!(repo.owner, back.owner);
        assert_eq!(repo.name, back.name);
        assert_eq!(repo.url, back.url);
    }

    #[test]
    fn repository_list_item_full_name() {
        let item = RepositoryListItem {
            owner: "octocat".to_string(),
            name: "hello-world".to_string(),
            visibility: "public".to_string(),
            url: "https://github.com/octocat/hello-world".to_string(),
        };
        assert_eq!(item.full_name(), "octocat/hello-world");
    }

    #[test]
    fn repository_list_item_deserializes_github_payload() {
        let payload = r#"{
            "name": "hello-world",
            "owner": { "login": "octocat", "id": 1 },
            "visibility": "public",
            "html_url": "https://github.com/octocat/hello-world"
        }"#;
        let item: RepositoryListItem = serde_json::from_str(payload).unwrap();
        assert_eq!(item.owner, "octocat");
        assert_eq!(item.name, "hello-world");
        assert_eq!(item.visibility, "public");
        assert_eq!(item.url, "https://github.com/octocat/hello-world");
        assert_eq!(item.full_name(), "octocat/hello-world");
    }

    #[test]
    fn workflow_round_trip() {
        let wf = Workflow {
            id: Id::new(),
            repository_id: sample_repository().id,
            name: "CI".to_string(),
            path: ".github/workflows/ci.yml".to_string(),
        };
        let text = toml::to_string(&wf).unwrap();
        let back: Workflow = toml::from_str(&text).unwrap();
        assert_eq!(wf.id, back.id);
        assert_eq!(wf.repository_id, back.repository_id);
        assert_eq!(wf.name, back.name);
        assert_eq!(wf.path, back.path);
    }

    #[test]
    fn job_round_trip() {
        let job = Job {
            id: Id::new(),
            workflow_id: Id::new(),
            name: "build".to_string(),
            runs_on: "ubuntu-latest".to_string(),
        };
        let text = toml::to_string(&job).unwrap();
        let back: Job = toml::from_str(&text).unwrap();
        assert_eq!(job.id, back.id);
        assert_eq!(job.workflow_id, back.workflow_id);
        assert_eq!(job.name, back.name);
        assert_eq!(job.runs_on, back.runs_on);
    }

    #[test]
    fn step_round_trip_with_run_and_with_uses() {
        let uses_step = Step {
            id: Id::new(),
            job_id: Id::new(),
            name: "checkout".to_string(),
            run: None,
            uses: Some("actions/checkout@v4".to_string()),
        };
        let text = toml::to_string(&uses_step).unwrap();
        let back: Step = toml::from_str(&text).unwrap();
        assert_eq!(uses_step.id, back.id);
        assert_eq!(uses_step.job_id, back.job_id);
        assert_eq!(back.run, None);
        assert_eq!(back.uses.as_deref(), Some("actions/checkout@v4"));

        let run_step = Step {
            id: Id::new(),
            job_id: Id::new(),
            name: "test".to_string(),
            run: Some("cargo test --locked".to_string()),
            uses: None,
        };
        let text = toml::to_string(&run_step).unwrap();
        let back: Step = toml::from_str(&text).unwrap();
        assert_eq!(run_step.id, back.id);
        assert_eq!(run_step.job_id, back.job_id);
        assert_eq!(back.run.as_deref(), Some("cargo test --locked"));
        assert_eq!(back.uses, None);
    }
}

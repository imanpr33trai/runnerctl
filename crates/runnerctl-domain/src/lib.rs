//! Core domain types for runnerctl.

pub mod config;
pub mod domain;
pub mod github;
pub mod id;
pub mod registry;

pub use config::Config;
pub use domain::{Job, Repository, RepositoryListItem, Runner, RunnerState, Step, Workflow};
pub use github::{GitHubClient, UserResponse};
pub use id::Id;
pub use registry::FleetRegistry;
pub use runnerctl_error::{Error, Result};

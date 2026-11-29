//! Core domain types for runnerctl.

/// A self-hosted runner registered with the factory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runner {
    /// Unique identifier of the runner.
    pub id: String,
    /// Human-readable label shown in dashboards.
    pub label: String,
}

/// A single factory job assigned to a runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// Job identifier, e.g. `002-phase-1-rust-workspace`.
    pub id: String,
    /// Branch the job builds.
    pub branch: String,
}

/// A Git repository checkout used by runners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    /// Absolute path of the checkout on disk.
    pub path: String,
}

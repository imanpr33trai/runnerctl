//! Core domain types for runnerctl.

pub mod config;
pub mod domain;
pub mod id;
pub mod tailscale;

pub use config::Config;
pub use domain::{Job, Repository, Runner, Step, Workflow};
pub use id::Id;
pub use runnerctl_error::{Error, Result};
pub use tailscale::{Peer, PeerId, PeerStatus, PeerTags, TransportType, parse_tailscale_status};

#[cfg(test)]
pub(crate) mod test_support {
    //! Helpers shared by test modules.

    use std::sync::{Mutex, OnceLock};

    /// One crate-wide lock serializing every test that mutates the process
    /// environment (`HOME`, `XDG_CONFIG_HOME`).
    pub(crate) fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }
}

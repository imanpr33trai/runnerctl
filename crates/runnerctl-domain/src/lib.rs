//! Core domain types for runnerctl.

pub mod config;
pub mod domain;
pub mod id;
pub mod tailscale;

pub use config::Config;
pub use domain::{Job, Repository, Runner, Step, Workflow};
pub use id::Id;
pub use runnerctl_error::{Error, Result};
pub use tailscale::{
    Peer, PeerClassification, PeerId, PeerStatus, PeerTags, TransportType, parse_tailscale_status,
};

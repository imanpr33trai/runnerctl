//! Tailscale peer domain models and JSON parsing.

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize, de::Error as DeError};

use crate::id::Id;
use runnerctl_error::{Error, Result};

/// A Tailscale peer identifier, wrapping the ULID-based `Id<T>`.
pub type PeerId = Id<Peer>;

/// Transport type for a Tailscale peer connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TransportType {
    /// Direct peer-to-peer connection.
    Direct,
    /// Relayed through another peer.
    PeerRelay,
    /// Relayed through a DERP server.
    Derp,
    /// Unknown or unspecified transport.
    #[default]
    Unknown,
}

impl fmt::Display for TransportType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportType::Direct => write!(f, "direct"),
            TransportType::PeerRelay => write!(f, "peer-relay"),
            TransportType::Derp => write!(f, "derp"),
            TransportType::Unknown => write!(f, "unknown"),
        }
    }
}

/// Status of a Tailscale peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PeerStatus {
    /// Peer is online and reachable.
    Online,
    /// Peer is offline.
    Offline,
    /// Peer status is unknown.
    #[default]
    Unknown,
}

impl fmt::Display for PeerStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeerStatus::Online => write!(f, "online"),
            PeerStatus::Offline => write!(f, "offline"),
            PeerStatus::Unknown => write!(f, "unknown"),
        }
    }
}

/// Tags associated with a Tailscale peer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerTags {
    /// List of tag strings (e.g., "tag:server", "tag:database").
    pub tags: Vec<String>,
}

impl PeerTags {
    /// Creates a new empty `PeerTags`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates `PeerTags` from a list of tag strings.
    pub fn from_tags(tags: Vec<String>) -> Self {
        Self { tags }
    }

    /// Returns true if the peer has any tags.
    pub fn has_tags(&self) -> bool {
        !self.tags.is_empty()
    }

    /// Returns true if the peer has a specific tag.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

/// A Tailscale peer as returned by `tailscale status --json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    /// Unique identifier for the peer.
    pub id: PeerId,
    /// Hostname of the peer.
    pub hostname: String,
    /// DNS name of the peer (if set).
    #[serde(rename = "DNSName", default)]
    pub dns_name: String,
    /// Tailscale IP addresses of the peer.
    #[serde(rename = "TailscaleIPs")]
    pub tailscale_ips: Vec<IpAddr>,
    /// Transport type (direct, peer-relay, derp, unknown).
    #[serde(rename = "TransportType", default)]
    pub transport_type: TransportType,
    /// Online status.
    #[serde(rename = "Online", default)]
    pub online: bool,
    /// Last seen timestamp (Unix epoch seconds).
    #[serde(rename = "LastSeen", default)]
    pub last_seen: i64,
    /// User who owns the peer.
    #[serde(rename = "User", default)]
    pub user: String,
    /// OS of the peer.
    #[serde(rename = "OS", default)]
    pub os: String,
    /// Tags associated with the peer.
    #[serde(rename = "Tags", default)]
    pub tags: PeerTags,
    /// Whether the peer is active (based on LastSeen and Online).
    #[serde(skip)]
    pub active: bool,
}

impl Peer {
    /// Creates a new `Peer` with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Classifies the peer based on its tags and online status.
    pub fn classify(&self) -> PeerClassification {
        PeerClassification {
            is_tagged: self.tags.has_tags(),
            is_online: self.online,
            is_active: self.active,
        }
    }

    /// Updates the `active` field based on `LastSeen` and `Online`.
    pub fn update_active(&mut self) {
        use chrono::Utc;
        let now = Utc::now().timestamp();
        // Consider active if online and last seen within 5 minutes
        self.active = self.online && (now - self.last_seen) <= 300;
    }
}

impl Default for Peer {
    fn default() -> Self {
        Self {
            id: PeerId::nil(),
            hostname: String::new(),
            dns_name: String::new(),
            tailscale_ips: Vec::new(),
            transport_type: TransportType::Unknown,
            online: false,
            last_seen: 0,
            user: String::new(),
            os: String::new(),
            tags: PeerTags::new(),
            active: false,
        }
    }
}

/// Classification result for a Tailscale peer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerClassification {
    /// Whether the peer has tags (tagged vs untagged).
    pub is_tagged: bool,
    /// Whether the peer is online.
    pub is_online: bool,
    /// Whether the peer is considered active.
    pub is_active: bool,
}

impl PeerClassification {
    /// Returns a human-readable description of the classification.
    pub fn describe(&self) -> String {
        let tag_status = if self.is_tagged { "tagged" } else { "untagged" };
        let online_status = if self.is_online { "online" } else { "offline" };
        let active_status = if self.is_active { "active" } else { "idle" };
        format!("{tag_status}, {online_status}, {active_status}")
    }
}

/// Parses `tailscale status --json` output into a list of `Peer` objects.
pub fn parse_tailscale_status(output: &str) -> Result<Vec<Peer>> {
    #[derive(Deserialize)]
    struct TailscaleStatus {
        #[serde(rename = "Peer")]
        peers: std::collections::HashMap<String, RawPeer>,
    }

    #[derive(Deserialize)]
    struct RawPeer {
        #[serde(rename = "ID")]
        id: String,
        #[serde(rename = "Hostname")]
        hostname: String,
        #[serde(rename = "DNSName", default)]
        dns_name: String,
        #[serde(rename = "TailscaleIPs")]
        tailscale_ips: Vec<String>,
        #[serde(rename = "TransportType", default)]
        transport_type: TransportType,
        #[serde(rename = "Online", default)]
        online: bool,
        #[serde(rename = "LastSeen", default)]
        last_seen: i64,
        #[serde(rename = "User", default)]
        user: String,
        #[serde(rename = "OS", default)]
        os: String,
        #[serde(rename = "Tags", default)]
        tags: PeerTags,
    }

    let status: TailscaleStatus = serde_json::from_str(output)
        .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;

    let mut peers = Vec::new();
    for (_, raw) in status.peers {
        let id = PeerId::deserialize_from_string(&raw.id)
            .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;

        let mut ips = Vec::new();
        for ip_str in raw.tailscale_ips {
            let ip = ip_str
                .parse::<IpAddr>()
                .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;
            ips.push(ip);
        }

        let mut peer = Peer {
            id,
            hostname: raw.hostname,
            dns_name: raw.dns_name,
            tailscale_ips: ips,
            transport_type: raw.transport_type,
            online: raw.online,
            last_seen: raw.last_seen,
            user: raw.user,
            os: raw.os,
            tags: raw.tags,
            active: false,
        };
        peer.update_active();
        peers.push(peer);
    }

    Ok(peers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn transport_type_round_trip() {
        let types = vec![
            TransportType::Direct,
            TransportType::PeerRelay,
            TransportType::Derp,
            TransportType::Unknown,
        ];
        for t in types {
            let json = serde_json::to_string(&t).unwrap();
            let back: TransportType = serde_json::from_str(&json).unwrap();
            assert_eq!(t, back);
        }
    }

    #[test]
    fn peer_status_round_trip() {
        let statuses = vec![PeerStatus::Online, PeerStatus::Offline, PeerStatus::Unknown];
        for s in statuses {
            let json = serde_json::to_string(&s).unwrap();
            let back: PeerStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(s, back);
        }
    }

    #[test]
    fn peer_tags_has_tags() {
        let empty = PeerTags::new();
        assert!(!empty.has_tags());

        let with_tags = PeerTags::from_tags(vec!["tag:server".to_string()]);
        assert!(with_tags.has_tags());
        assert!(with_tags.has_tag("tag:server"));
        assert!(!with_tags.has_tag("tag:database"));
    }

    #[test]
    fn parse_tailscale_status_empty() {
        let output = r#"{"Peer":{}}"#;
        let peers = parse_tailscale_status(output).unwrap();
        assert!(peers.is_empty());
    }

    #[test]
    fn parse_tailscale_status_single_peer() {
        let output = json!({
            "Peer": {
                "peer-1": {
                    "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                    "Hostname": "server-1",
                    "DNSName": "server-1.example.com.",
                    "TailscaleIPs": ["100.64.0.1", "fd7a:115c:a1e0::1"],
                    "TransportType": "direct",
                    "Online": true,
                    "LastSeen": 1700000000,
                    "User": "user@example.com",
                    "OS": "linux",
                    "Tags": { "tags": ["tag:server"] }
                }
            }
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 1);
        let peer = &peers[0];
        assert_eq!(peer.hostname, "server-1");
        assert_eq!(peer.dns_name, "server-1.example.com.");
        assert_eq!(peer.tailscale_ips.len(), 2);
        assert_eq!(peer.transport_type, TransportType::Direct);
        assert!(peer.online);
        assert_eq!(peer.last_seen, 1700000000);
        assert_eq!(peer.user, "user@example.com");
        assert_eq!(peer.os, "linux");
        assert!(peer.tags.has_tag("tag:server"));

        let classification = peer.classify();
        assert!(classification.is_tagged);
        assert!(classification.is_online);
    }

    #[test]
    fn parse_tailscale_status_multiple_peers() {
        let output = json!({
            "Peer": {
                "peer-1": {
                    "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                    "Hostname": "server-1",
                    "DNSName": "",
                    "TailscaleIPs": ["100.64.0.1"],
                    "TransportType": "direct",
                    "Online": true,
                    "LastSeen": 1700000000,
                    "User": "user@example.com",
                    "OS": "linux",
                    "Tags": { "tags": [] }
                },
                "peer-2": {
                    "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAW",
                    "Hostname": "laptop-1",
                    "DNSName": "",
                    "TailscaleIPs": ["100.64.0.2"],
                    "TransportType": "derp",
                    "Online": false,
                    "LastSeen": 1690000000,
                    "User": "user@example.com",
                    "OS": "macos",
                    "Tags": { "tags": ["tag:device"] }
                }
            }
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 2);

        let peer1 = &peers[0];
        let classification1 = peer1.classify();
        assert!(!classification1.is_tagged);
        assert!(classification1.is_online);

        let peer2 = &peers[1];
        let classification2 = peer2.classify();
        assert!(classification2.is_tagged);
        assert!(!classification2.is_online);
    }

    #[test]
    fn peer_classification_describe() {
        let c = PeerClassification {
            is_tagged: true,
            is_online: true,
            is_active: true,
        };
        assert_eq!(c.describe(), "tagged, online, active");

        let c = PeerClassification {
            is_tagged: false,
            is_online: false,
            is_active: false,
        };
        assert_eq!(c.describe(), "untagged, offline, idle");
    }
}

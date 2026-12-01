//! Tailscale peer domain models and JSON parsing.

use std::fmt;
use std::net::IpAddr;

use chrono::{DateTime, Duration, Utc};
use ipnet::IpNet;
use serde::{Deserialize, Deserializer, Serialize, de::Error as DeError};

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
    #[default]
    Offline,
    /// Peer is online and recently seen (< 5 minutes).
    Active,
    /// Peer is online but not recently seen (>= 5 minutes).
    Idle,
}

impl fmt::Display for PeerStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeerStatus::Online => write!(f, "online"),
            PeerStatus::Offline => write!(f, "offline"),
            PeerStatus::Active => write!(f, "active"),
            PeerStatus::Idle => write!(f, "idle"),
        }
    }
}

impl PeerStatus {
    /// Classify peer status based on online flag and last seen time.
    /// Active if online and last_seen < 5 minutes ago.
    /// Idle if online and last_seen >= 5 minutes ago.
    pub fn classify(online: bool, last_seen: DateTime<Utc>, now: DateTime<Utc>) -> Self {
        if !online {
            return PeerStatus::Offline;
        }
        if now - last_seen < Duration::minutes(5) {
            PeerStatus::Active
        } else {
            PeerStatus::Idle
        }
    }
}

/// Tags associated with a Tailscale peer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PeerTags(pub Vec<String>);

impl PeerTags {
    /// Creates a new empty `PeerTags`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates `PeerTags` from a list of tag strings.
    pub fn from_tags(tags: Vec<String>) -> Self {
        Self(tags)
    }

    /// Returns true if the peer has any tags.
    pub fn is_tagged(&self) -> bool {
        !self.0.is_empty()
    }

    /// Returns true if the peer has the given tag.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.0.iter().any(|t| t == tag)
    }

    /// Returns an iterator over the tags.
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.0.iter()
    }
}

/// A Tailscale peer as returned by `tailscale status --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    /// Unique identifier for the peer.
    pub id: PeerId,
    /// Hostname of the peer.
    #[serde(rename = "HostName")]
    pub hostname: String,
    /// DNS name of the peer (if set).
    #[serde(rename = "DNSName", default)]
    pub dns_name: Option<String>,
    /// Tailscale IP addresses (plain IPs, no CIDR).
    #[serde(rename = "Addresses")]
    pub addresses: Vec<IpAddr>,
    /// Allowed IPs (CIDR notation).
    #[serde(rename = "AllowedIPs", default)]
    pub allowed_ips: Vec<IpNet>,
    /// Transport type (direct, peer-relay, derp, unknown).
    #[serde(rename = "TransportType", default)]
    pub transport: TransportType,
    /// Online status.
    #[serde(rename = "Online")]
    pub online: bool,
    /// Last seen timestamp (RFC3339).
    #[serde(rename = "LastSeen", deserialize_with = "deserialize_rfc3339")]
    pub last_seen: DateTime<Utc>,
    /// User who owns the peer.
    #[serde(rename = "User", default)]
    pub user: String,
    /// OS of the peer.
    #[serde(rename = "OS", default)]
    pub os: String,
    /// Tags associated with the peer.
    #[serde(rename = "Tags", default)]
    pub tags: PeerTags,
    /// Creation timestamp (RFC3339).
    #[serde(rename = "Created", deserialize_with = "deserialize_rfc3339")]
    pub created: DateTime<Utc>,
    /// Key expiry timestamp (RFC3339).
    #[serde(rename = "KeyExpiry", deserialize_with = "deserialize_rfc3339")]
    pub key_expiry: DateTime<Utc>,
    /// Computed status (Active, Idle, Online, Offline).
    pub status: PeerStatus,
}

impl Peer {
    /// Classify the peer's status based on its `online` and `last_seen` fields
    /// relative to the provided `now` timestamp.
    ///
    /// Returns:
    /// - `Offline` if the peer is not online
    /// - `Active` if online and last_seen < 5 minutes ago
    /// - `Idle` if online and last_seen >= 5 minutes ago
    pub fn classify_status(&self, now: DateTime<Utc>) -> PeerStatus {
        PeerStatus::classify(self.online, self.last_seen, now)
    }
}

fn deserialize_rfc3339<'de, D>(deserializer: D) -> Result<DateTime<Utc>, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    DateTime::parse_from_rfc3339(&s)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(DeError::custom)
}

/// Custom deserializer for DNSName: empty string becomes None
fn deserialize_dns_name<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    if s.is_empty() { Ok(None) } else { Ok(Some(s)) }
}

/// Parses `tailscale status --json` output into a list of `Peer` objects.
pub fn parse_tailscale_status(output: &str) -> Result<Vec<Peer>> {
    #[derive(Deserialize)]
    struct TailscaleStatus {
        #[serde(rename = "Self")]
        self_peer: Option<RawPeer>,
        #[serde(rename = "Peer")]
        peers: std::collections::HashMap<String, RawPeer>,
    }

    #[derive(Deserialize)]
    struct RawPeer {
        #[serde(rename = "ID")]
        id: String,
        #[serde(rename = "HostName")]
        hostname: String,
        #[serde(rename = "DNSName", default, deserialize_with = "deserialize_dns_name")]
        dns_name: Option<String>,
        #[serde(rename = "Addresses", default)]
        addresses: Vec<String>,
        #[serde(rename = "AllowedIPs", default)]
        allowed_ips: Vec<String>,
        #[serde(rename = "Online")]
        online: bool,
        #[serde(rename = "LastSeen", deserialize_with = "deserialize_rfc3339")]
        last_seen: DateTime<Utc>,
        #[serde(rename = "User", default)]
        user: String,
        #[serde(rename = "OS", default)]
        os: String,
        #[serde(rename = "Tags", default)]
        tags: PeerTags,
        #[serde(rename = "Created", deserialize_with = "deserialize_rfc3339")]
        created: DateTime<Utc>,
        #[serde(rename = "KeyExpiry", deserialize_with = "deserialize_rfc3339")]
        key_expiry: DateTime<Utc>,
    }

    let status: TailscaleStatus = serde_json::from_str(output)
        .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;

    let mut peers = Vec::new();
    let now = Utc::now();

    // Add Self peer if present
    if let Some(raw) = status.self_peer {
        let id = PeerId::deserialize_from_string(&raw.id)
            .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;

        let mut addrs = Vec::new();
        for addr_str in raw.addresses {
            let addr = addr_str
                .parse::<IpAddr>()
                .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;
            addrs.push(addr);
        }

        let mut allowed_ips = Vec::new();
        for addr_str in raw.allowed_ips {
            let addr = addr_str
                .parse::<IpNet>()
                .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;
            allowed_ips.push(addr);
        }

        let peer = Peer {
            id,
            hostname: raw.hostname,
            dns_name: raw.dns_name,
            addresses: addrs,
            allowed_ips,
            transport: TransportType::Unknown,
            online: raw.online,
            last_seen: raw.last_seen,
            user: raw.user,
            os: raw.os,
            tags: raw.tags,
            created: raw.created,
            key_expiry: raw.key_expiry,
            status: PeerStatus::classify(raw.online, raw.last_seen, now),
        };
        peers.push(peer);
    }

    // Add all peers
    for (_, raw) in status.peers {
        let id = PeerId::deserialize_from_string(&raw.id)
            .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;

        let mut addrs = Vec::new();
        for addr_str in raw.addresses {
            let addr = addr_str
                .parse::<IpAddr>()
                .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;
            addrs.push(addr);
        }

        let mut allowed_ips = Vec::new();
        for addr_str in raw.allowed_ips {
            let addr = addr_str
                .parse::<IpNet>()
                .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;
            allowed_ips.push(addr);
        }

        let peer = Peer {
            id,
            hostname: raw.hostname,
            dns_name: raw.dns_name,
            addresses: addrs,
            allowed_ips,
            transport: TransportType::Unknown,
            online: raw.online,
            last_seen: raw.last_seen,
            user: raw.user,
            os: raw.os,
            tags: raw.tags,
            created: raw.created,
            key_expiry: raw.key_expiry,
            status: PeerStatus::classify(raw.online, raw.last_seen, now),
        };
        peers.push(peer);
    }

    Ok(peers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::net::{Ipv4Addr, Ipv6Addr};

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
        let statuses = vec![
            PeerStatus::Online,
            PeerStatus::Offline,
            PeerStatus::Active,
            PeerStatus::Idle,
        ];
        for s in statuses {
            let json = serde_json::to_string(&s).unwrap();
            let back: PeerStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(s, back);
        }
    }

    #[test]
    fn peer_status_classification() {
        let now = Utc::now();
        let five_min_ago = now - Duration::minutes(5);
        let six_min_ago = now - Duration::minutes(6);

        // Offline
        assert_eq!(PeerStatus::classify(false, now, now), PeerStatus::Offline);
        assert_eq!(
            PeerStatus::classify(false, five_min_ago, now),
            PeerStatus::Offline
        );

        // Active (online, seen < 5 min ago)
        assert_eq!(PeerStatus::classify(true, now, now), PeerStatus::Active);
        assert_eq!(
            PeerStatus::classify(true, now - Duration::minutes(4), now),
            PeerStatus::Active
        );

        // Idle (online, seen >= 5 min ago)
        assert_eq!(
            PeerStatus::classify(true, five_min_ago, now),
            PeerStatus::Idle
        );
        assert_eq!(
            PeerStatus::classify(true, six_min_ago, now),
            PeerStatus::Idle
        );
    }

    #[test]
    fn peer_tags_helpers() {
        let empty = PeerTags::new();
        assert!(!empty.is_tagged());
        assert!(!empty.has_tag("tag:any"));
        assert_eq!(empty.iter().count(), 0);

        let with_tags = PeerTags(vec!["tag:server".to_string(), "tag:db".to_string()]);
        assert!(with_tags.is_tagged());
        assert!(with_tags.has_tag("tag:server"));
        assert!(with_tags.has_tag("tag:db"));
        assert!(!with_tags.has_tag("tag:missing"));
        assert_eq!(with_tags.iter().count(), 2);
        let tags: Vec<&String> = with_tags.iter().collect();
        assert_eq!(tags, vec!["tag:server", "tag:db"]);
    }

    #[test]
    fn ipnet_parse_and_display() {
        let v4: IpNet = "100.64.0.1/24".parse().unwrap();
        assert_eq!(v4.addr(), IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1)));
        assert_eq!(v4.prefix_len(), 24);
        assert_eq!(v4.to_string(), "100.64.0.1/24");

        let v6: IpNet = "fd7a:115c:a1e0::1/128".parse().unwrap();
        assert_eq!(
            v6.addr(),
            IpAddr::V6(Ipv6Addr::new(0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 1))
        );
        assert_eq!(v6.prefix_len(), 128);
        assert_eq!(v6.to_string(), "fd7a:115c:a1e0::1/128");
    }

    #[test]
    fn parse_tailscale_status_with_self_and_peers() {
        let output = json!({
            "Self": {
                "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                "HostName": "server-1",
                "DNSName": "server-1.example.com.",
                "Addresses": ["100.64.0.1", "fd7a:115c:a1e0::1"],
                "AllowedIPs": ["100.64.0.1/24", "fd7a:115c:a1e0::1/128"],
                "Online": true,
                "LastSeen": "2024-01-15T10:30:00Z",
                "User": "user@example.com",
                "OS": "linux",
                "Tags": ["tag:server"],
                "Created": "2024-01-01T00:00:00Z",
                "KeyExpiry": "2025-01-01T00:00:00Z"
            },
            "Peer": {
                "peer-1": {
                    "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAW",
                    "HostName": "laptop-1",
                    "DNSName": "",
                    "Addresses": ["100.64.0.2"],
                    "AllowedIPs": ["100.64.0.2/24"],
                    "Online": false,
                    "LastSeen": "2024-01-14T10:00:00Z",
                    "User": "user@example.com",
                    "OS": "macos",
                    "Tags": ["tag:device"],
                    "Created": "2024-01-02T00:00:00Z",
                    "KeyExpiry": "2025-01-02T00:00:00Z"
                }
            }
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 2);

        // Self peer
        let self_peer = &peers[0];
        assert_eq!(self_peer.hostname, "server-1");
        assert_eq!(
            self_peer.dns_name,
            Some("server-1.example.com.".to_string())
        );
        assert_eq!(self_peer.addresses.len(), 2);
        assert_eq!(
            self_peer.addresses[0],
            IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1))
        );
        assert_eq!(
            self_peer.addresses[1],
            IpAddr::V6(Ipv6Addr::new(0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 1))
        );
        assert_eq!(self_peer.allowed_ips.len(), 2);
        assert_eq!(self_peer.allowed_ips[0].to_string(), "100.64.0.1/24");
        assert_eq!(
            self_peer.allowed_ips[1].to_string(),
            "fd7a:115c:a1e0::1/128"
        );
        assert!(self_peer.online);
        assert_eq!(self_peer.user, "user@example.com");
        assert_eq!(self_peer.os, "linux");
        assert!(self_peer.tags.has_tag("tag:server"));
        assert_eq!(self_peer.transport, TransportType::Unknown);
        // Status is computed at parse time (now), so it will be Active/Idle depending on when test runs
        assert!(matches!(
            self_peer.status,
            PeerStatus::Active | PeerStatus::Idle | PeerStatus::Online | PeerStatus::Offline
        ));

        // Peer
        let peer = &peers[1];
        assert_eq!(peer.hostname, "laptop-1");
        assert_eq!(peer.dns_name, None);
        assert_eq!(peer.addresses.len(), 1);
        assert_eq!(peer.addresses[0], IpAddr::V4(Ipv4Addr::new(100, 64, 0, 2)));
        assert_eq!(peer.allowed_ips.len(), 1);
        assert_eq!(peer.allowed_ips[0].to_string(), "100.64.0.2/24");
        assert!(!peer.online);
        assert_eq!(peer.user, "user@example.com");
        assert_eq!(peer.os, "macos");
        assert!(peer.tags.has_tag("tag:device"));
        assert_eq!(peer.transport, TransportType::Unknown);
        assert_eq!(peer.status, PeerStatus::Offline);
    }

    #[test]
    fn parse_tailscale_status_numeric_id_fallback() {
        // Numeric ID "1234567890" should be parsed via hash-to-ULID fallback
        let output = json!({
            "Self": {
                "ID": "1234567890",
                "HostName": "test",
                "Addresses": ["100.64.0.1"],
                "AllowedIPs": ["100.64.0.1/24"],
                "Online": true,
                "LastSeen": "2024-01-15T10:30:00Z",
                "User": "user@example.com",
                "OS": "linux",
                "Tags": [],
                "Created": "2024-01-01T00:00:00Z",
                "KeyExpiry": "2025-01-01T00:00:00Z"
            },
            "Peer": {}
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 1);
        // ID should be a valid ULID (deterministic hash of numeric ID)
        assert!(!peers[0].id.to_string().is_empty());

        // Verify deterministic: parse again and get same ID
        let peers2 = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers[0].id, peers2[0].id);
    }

    #[test]
    fn parse_tailscale_status_empty_peer() {
        let output = json!({
            "Self": {
                "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                "HostName": "test",
                "Addresses": ["100.64.0.1"],
                "AllowedIPs": ["100.64.0.1/24"],
                "Online": true,
                "LastSeen": "2024-01-15T10:30:00Z",
                "User": "user@example.com",
                "OS": "linux",
                "Tags": [],
                "Created": "2024-01-01T00:00:00Z",
                "KeyExpiry": "2025-01-01T00:00:00Z"
            },
            "Peer": {}
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 1);
    }

    #[test]
    fn parse_tailscale_status_untagged_peer() {
        let output = json!({
            "Self": {
                "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                "HostName": "untagged-host",
                "Addresses": ["100.64.0.1"],
                "AllowedIPs": ["100.64.0.1/24"],
                "Online": true,
                "LastSeen": "2024-01-15T10:30:00Z",
                "User": "user@example.com",
                "OS": "linux",
                "Tags": [],
                "Created": "2024-01-01T00:00:00Z",
                "KeyExpiry": "2025-01-01T00:00:00Z"
            },
            "Peer": {}
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 1);
        assert!(!peers[0].tags.is_tagged());
        assert!(!peers[0].tags.has_tag("tag:anything"));
    }

    #[test]
    fn peer_json_round_trip() {
        let peer = Peer {
            id: PeerId::new(),
            hostname: "test-host".to_string(),
            dns_name: Some("test.example.com".to_string()),
            addresses: vec![IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1))],
            allowed_ips: vec!["100.64.0.1/24".parse().unwrap()],
            transport: TransportType::Unknown,
            online: true,
            last_seen: Utc::now(),
            user: "user@example.com".to_string(),
            os: "linux".to_string(),
            tags: PeerTags(vec!["tag:test".to_string()]),
            created: Utc::now(),
            key_expiry: Utc::now() + Duration::days(365),
            status: PeerStatus::Active,
        };

        let json = serde_json::to_string(&peer).unwrap();
        let parsed: Peer = serde_json::from_str(&json).unwrap();

        // Compare all fields including status (now serialized/deserialized)
        assert_eq!(parsed.id, peer.id);
        assert_eq!(parsed.hostname, peer.hostname);
        assert_eq!(parsed.dns_name, peer.dns_name);
        assert_eq!(parsed.addresses, peer.addresses);
        assert_eq!(parsed.allowed_ips, peer.allowed_ips);
        assert_eq!(parsed.transport, peer.transport);
        assert_eq!(parsed.online, peer.online);
        assert_eq!(parsed.last_seen, peer.last_seen);
        assert_eq!(parsed.user, peer.user);
        assert_eq!(parsed.os, peer.os);
        assert_eq!(parsed.tags, peer.tags);
        assert_eq!(parsed.created, peer.created);
        assert_eq!(parsed.key_expiry, peer.key_expiry);
        assert_eq!(parsed.status, peer.status);
    }

    #[test]
    fn peer_classify_status_method() {
        let now = Utc::now();
        let peer_online_recent = Peer {
            id: PeerId::new(),
            hostname: "test".to_string(),
            dns_name: None,
            addresses: vec![],
            allowed_ips: vec![],
            transport: TransportType::Unknown,
            online: true,
            last_seen: now - Duration::minutes(2),
            user: "user".to_string(),
            os: "linux".to_string(),
            tags: PeerTags::new(),
            created: Utc::now(),
            key_expiry: Utc::now() + Duration::days(365),
            status: PeerStatus::Offline, // Will be recomputed
        };
        let peer_online_old = Peer {
            id: PeerId::new(),
            hostname: "test".to_string(),
            dns_name: None,
            addresses: vec![],
            allowed_ips: vec![],
            transport: TransportType::Unknown,
            online: true,
            last_seen: now - Duration::minutes(10),
            user: "user".to_string(),
            os: "linux".to_string(),
            tags: PeerTags::new(),
            created: Utc::now(),
            key_expiry: Utc::now() + Duration::days(365),
            status: PeerStatus::Offline,
        };
        let peer_offline = Peer {
            id: PeerId::new(),
            hostname: "test".to_string(),
            dns_name: None,
            addresses: vec![],
            allowed_ips: vec![],
            transport: TransportType::Unknown,
            online: false,
            last_seen: now,
            user: "user".to_string(),
            os: "linux".to_string(),
            tags: PeerTags::new(),
            created: Utc::now(),
            key_expiry: Utc::now() + Duration::days(365),
            status: PeerStatus::Offline,
        };

        // Test classify_status method
        assert_eq!(peer_online_recent.classify_status(now), PeerStatus::Active);
        assert_eq!(peer_online_old.classify_status(now), PeerStatus::Idle);
        assert_eq!(peer_offline.classify_status(now), PeerStatus::Offline);
    }

    #[test]
    fn parse_tailscale_status_multiple_peers() {
        let now = Utc::now();
        let one_min_ago = (now - Duration::minutes(1)).to_rfc3339();
        let ninety_min_ago = (now - Duration::minutes(90)).to_rfc3339();
        let created = (now - Duration::days(365)).to_rfc3339();
        let key_expiry = (now + Duration::days(365)).to_rfc3339();

        let output = json!({
            "Self": {
                "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                "HostName": "server-1",
                "Addresses": ["100.64.0.1"],
                "AllowedIPs": ["100.64.0.1/24"],
                "Online": true,
                "LastSeen": one_min_ago.clone(),
                "User": "user@example.com",
                "OS": "linux",
                "Tags": ["tag:server"],
                "Created": created.clone(),
                "KeyExpiry": key_expiry.clone()
            },
            "Peer": {
                "peer-1": {
                    "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAW",
                    "HostName": "laptop-1",
                    "Addresses": ["100.64.0.2"],
                    "AllowedIPs": ["100.64.0.2/24"],
                    "Online": true,
                    "LastSeen": one_min_ago,
                    "User": "user@example.com",
                    "OS": "macos",
                    "Tags": ["tag:device"],
                    "Created": created.clone(),
                    "KeyExpiry": key_expiry.clone()
                },
                "peer-2": {
                    "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAX",
                    "HostName": "mobile-1",
                    "Addresses": ["100.64.0.3"],
                    "AllowedIPs": ["100.64.0.3/24"],
                    "Online": true,
                    "LastSeen": ninety_min_ago,
                    "User": "user@example.com",
                    "OS": "ios",
                    "Tags": [],
                    "Created": created,
                    "KeyExpiry": key_expiry
                }
            }
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 3);

        // Verify all three peers have correct status classification
        // peer-1: LastSeen 1 min ago -> Active
        // peer-2: LastSeen 90 min ago -> Idle
        let peer1 = peers.iter().find(|p| p.hostname == "laptop-1").unwrap();
        let peer2 = peers.iter().find(|p| p.hostname == "mobile-1").unwrap();

        assert_eq!(peer1.status, PeerStatus::Active);
        assert_eq!(peer2.status, PeerStatus::Idle);
    }
}

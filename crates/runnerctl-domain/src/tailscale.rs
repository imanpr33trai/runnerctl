//! Tailscale peer domain models and JSON parsing.

use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as DeError};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PeerStatus {
    /// Peer is online and reachable.
    Online,
    /// Peer is offline.
    Offline,
}

impl fmt::Display for PeerStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeerStatus::Online => write!(f, "online"),
            PeerStatus::Offline => write!(f, "offline"),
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

    /// Returns an iterator over the tags.
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.0.iter()
    }
}

/// A Tailscale peer as returned by `tailscale status --json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    /// Unique identifier for the peer.
    pub id: PeerId,
    /// Hostname of the peer.
    #[serde(rename = "HostName")]
    pub hostname: String,
    /// DNS name of the peer (if set).
    #[serde(rename = "DNSName", default)]
    pub dns_name: Option<String>,
    /// Tailscale IP addresses with CIDR notation.
    #[serde(rename = "Addresses")]
    pub addresses: Vec<IpNet>,
    /// Transport type (direct, peer-relay, derp, unknown).
    #[serde(rename = "TransportType", default)]
    pub transport_type: TransportType,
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
}

/// IP network with CIDR notation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IpNet(ipnet::IpNet);

impl IpNet {
    /// Creates a new `IpNet` from an address and prefix length.
    pub fn new(addr: IpAddr, prefix_len: u8) -> Result<Self, ipnet::PrefixLenError> {
        ipnet::IpNet::new(addr, prefix_len).map(Self)
    }

    /// Returns the IP address.
    pub fn addr(&self) -> IpAddr {
        self.0.addr()
    }

    /// Returns the prefix length.
    pub fn prefix_len(&self) -> u8 {
        self.0.prefix_len()
    }
}

impl fmt::Display for IpNet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for IpNet {
    type Err = ipnet::AddrParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(Self)
    }
}

impl<'de> Deserialize<'de> for IpNet {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        IpNet::from_str(&s).map_err(DeError::custom)
    }
}

impl Serialize for IpNet {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0.to_string())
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
        #[serde(rename = "Addresses")]
        addresses: Vec<String>,
        #[serde(rename = "TransportType", default)]
        #[allow(dead_code)]
        transport_type: TransportType,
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
    }

    let status: TailscaleStatus = serde_json::from_str(output)
        .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;

    let mut peers = Vec::new();

    // Add Self peer if present
    if let Some(raw) = status.self_peer {
        let id = PeerId::deserialize_from_string(&raw.id)
            .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;

        let mut addrs = Vec::new();
        for addr_str in raw.addresses {
            let addr = addr_str
                .parse::<IpNet>()
                .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;
            addrs.push(addr);
        }

        let peer = Peer {
            id,
            hostname: raw.hostname,
            dns_name: raw.dns_name,
            addresses: addrs,
            transport_type: TransportType::Unknown, // Always Unknown per spec
            online: raw.online,
            last_seen: raw.last_seen,
            user: raw.user,
            os: raw.os,
            tags: raw.tags,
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
                .parse::<IpNet>()
                .map_err(|e| Error::ConfigParse(DeError::custom(e.to_string())))?;
            addrs.push(addr);
        }

        let peer = Peer {
            id,
            hostname: raw.hostname,
            dns_name: raw.dns_name,
            addresses: addrs,
            transport_type: TransportType::Unknown, // Always Unknown per spec
            online: raw.online,
            last_seen: raw.last_seen,
            user: raw.user,
            os: raw.os,
            tags: raw.tags,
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
        let statuses = vec![PeerStatus::Online, PeerStatus::Offline];
        for s in statuses {
            let json = serde_json::to_string(&s).unwrap();
            let back: PeerStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(s, back);
        }
    }

    #[test]
    fn peer_tags_is_tagged_and_iter() {
        let empty = PeerTags::new();
        assert!(!empty.is_tagged());
        assert_eq!(empty.iter().count(), 0);

        let with_tags = PeerTags(vec!["tag:server".to_string(), "tag:db".to_string()]);
        assert!(with_tags.is_tagged());
        assert_eq!(with_tags.iter().count(), 2);
        let tags: Vec<&String> = with_tags.iter().collect();
        assert_eq!(tags, vec!["tag:server", "tag:db"]);
    }

    #[test]
    fn ipnet_parse_and_display() {
        let v4: IpNet = "100.64.0.1/24".parse().unwrap();
        assert_eq!(v4.0.addr(), IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1)));
        assert_eq!(v4.0.prefix_len(), 24);
        assert_eq!(v4.to_string(), "100.64.0.1/24");

        let v6: IpNet = "fd7a:115c:a1e0::1/128".parse().unwrap();
        assert_eq!(
            v6.0.addr(),
            IpAddr::V6(Ipv6Addr::new(0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 1))
        );
        assert_eq!(v6.0.prefix_len(), 128);
        assert_eq!(v6.to_string(), "fd7a:115c:a1e0::1/128");
    }

    #[test]
    fn parse_tailscale_status_with_self_and_peers() {
        let output = json!({
            "Self": {
                "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                "HostName": "server-1",
                "DNSName": "server-1.example.com.",
                "Addresses": ["100.64.0.1/24", "fd7a:115c:a1e0::1/128"],
                "TransportType": "direct",
                "Online": true,
                "LastSeen": "2024-01-15T10:30:00Z",
                "User": "user@example.com",
                "OS": "linux",
                "Tags": ["tag:server"]
            },
            "Peer": {
                "peer-1": {
                    "ID": "1234567890",
                    "HostName": "laptop-1",
                    "DNSName": "",
                    "Addresses": ["100.64.0.2/24"],
                    "TransportType": "derp",
                    "Online": false,
                    "LastSeen": "2024-01-14T10:00:00Z",
                    "User": "user@example.com",
                    "OS": "macos",
                    "Tags": ["tag:device"]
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
        assert_eq!(self_peer.addresses[0].0.to_string(), "100.64.0.1/24");
        assert_eq!(
            self_peer.addresses[1].0.to_string(),
            "fd7a:115c:a1e0::1/128"
        );
        assert!(self_peer.online);
        assert_eq!(self_peer.user, "user@example.com");
        assert_eq!(self_peer.os, "linux");
        assert!(self_peer.tags.0.contains(&"tag:server".to_string()));
        assert_eq!(self_peer.transport_type, TransportType::Unknown);

        // Peer
        let peer = &peers[1];
        assert_eq!(peer.hostname, "laptop-1");
        assert_eq!(peer.dns_name, None);
        assert_eq!(peer.addresses.len(), 1);
        assert_eq!(peer.addresses[0].0.to_string(), "100.64.0.2/24");
        assert!(!peer.online);
        assert_eq!(peer.user, "user@example.com");
        assert_eq!(peer.os, "macos");
        assert!(peer.tags.0.contains(&"tag:device".to_string()));
        assert_eq!(peer.transport_type, TransportType::Unknown);
    }

    #[test]
    fn parse_tailscale_status_numeric_id_fallback() {
        // Numeric ID "1234567890" should be parsed via hash-to-ULID fallback
        let output = json!({
            "Self": {
                "ID": "1234567890",
                "HostName": "test",
                "DNSName": "",
                "Addresses": ["100.64.0.1/24"],
                "TransportType": "direct",
                "Online": true,
                "LastSeen": "2024-01-15T10:30:00Z",
                "User": "user@example.com",
                "OS": "linux",
                "Tags": []
            },
            "Peer": {}
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 1);
        // ID should be a valid ULID (deterministic hash of numeric ID)
        assert!(!peers[0].id.to_string().is_empty());
    }

    #[test]
    fn parse_tailscale_status_empty_peer() {
        let output = json!({
            "Self": {
                "ID": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                "HostName": "test",
                "Addresses": ["100.64.0.1/24"],
                "TransportType": "direct",
                "Online": true,
                "LastSeen": "2024-01-15T10:30:00Z",
                "User": "user@example.com",
                "OS": "linux",
                "Tags": []
            },
            "Peer": {}
        })
        .to_string();

        let peers = parse_tailscale_status(&output).unwrap();
        assert_eq!(peers.len(), 1);
    }
}

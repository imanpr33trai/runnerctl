//! Typed identifiers backed by ULIDs.
//!
//! `Id<T>` wraps a [`Ulid`] so that identifiers of different domain types
//! cannot be mixed at compile time.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ulid::Ulid;

use runnerctl_error::{Error, Result};

/// A typed identifier: a ULID tagged with the domain type `T`.
///
/// The phantom type parameter keeps identifiers of different domain types
/// apart at compile time — a repository ID cannot be used where a workflow
/// ID is expected:
///
/// ```compile_fail
/// use runnerctl_domain::{Id, Repository, Workflow};
///
/// let repo_id: Id<Repository> = Id::new();
/// let workflow_id: Id<Workflow> = repo_id; // ERROR: mismatched types
/// ```
pub struct Id<T>(Ulid, PhantomData<T>);

// Manual impls so the traits hold for every `T`, not just `T: Trait`.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> Eq for Id<T> {}

impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<T> Id<T> {
    /// Generates a new, unique identifier.
    pub fn new() -> Self {
        Id(Ulid::new(), PhantomData)
    }

    /// Returns the all-zero identifier, useful as a sentinel in tests.
    pub fn nil() -> Self {
        Id(Ulid::nil(), PhantomData)
    }

    /// Deserializes an `Id<T>` from a ULID string.
    ///
    /// This is useful when parsing external JSON formats that don't use
    /// serde's deserializer (e.g., when manually parsing a field from a
    /// `serde_json::Value`).
    pub fn deserialize_from_string(s: &str) -> Result<Self> {
        Ulid::from_string(s)
            .map(|u| Id(u, PhantomData))
            .map_err(|e| Error::ConfigParse(serde::de::Error::custom(e.to_string())))
    }
}

impl<T> Default for Id<T> {
    fn default() -> Self {
        Self::nil()
    }
}

impl<T> fmt::Display for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({})", self.0)
    }
}

impl<T> Serialize for Id<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de, T> Deserialize<'de> for Id<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Ulid::from_string(&s)
            .map(|u| Id(u, PhantomData))
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tag;

    #[test]
    fn new_generates_unique_ids() {
        let a = Id::<Tag>::new();
        let b = Id::<Tag>::new();
        assert_ne!(a, b);
    }

    #[test]
    fn nil_is_distinct_from_generated() {
        assert_ne!(Id::<Tag>::nil(), Id::<Tag>::new());
        assert_eq!(Id::<Tag>::nil(), Id::<Tag>::default());
    }

    #[test]
    fn serialization_round_trip() {
        #[derive(Serialize, Deserialize)]
        struct Wrapper {
            id: Id<Tag>,
        }

        let w = Wrapper {
            id: Id::<Tag>::new(),
        };
        let text = toml::to_string(&w).unwrap();
        let back: Wrapper = toml::from_str(&text).unwrap();
        assert_eq!(w.id, back.id);
        assert!(text.contains(&w.id.to_string()));
    }

    #[test]
    fn deserializing_invalid_ulid_fails() {
        #[derive(Deserialize)]
        struct Wrapper {
            #[allow(dead_code)]
            id: Id<Tag>,
        }

        let result: Result<Wrapper, _> = toml::from_str("id = \"not-a-ulid\"");
        assert!(result.is_err());
    }

    #[test]
    fn deserialize_from_string_valid() {
        let id = Id::<Tag>::deserialize_from_string("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap();
        assert_eq!(id.to_string(), "01ARZ3NDEKTSV4RRFFQ69G5FAV");
    }

    #[test]
    fn deserialize_from_string_invalid() {
        let result = Id::<Tag>::deserialize_from_string("not-a-ulid");
        assert!(result.is_err());
    }
}

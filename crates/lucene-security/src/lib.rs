//! Exact-index authorization for authenticated search and indexing requests.
//!
//! The caller verifies the principal and resolves the concrete index under the
//! current cluster state. A client-supplied name or header is not an identity.
#![forbid(unsafe_code)]
pub mod identity;

use serde::de::{value::MapAccessDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::num::NonZeroU64;
use std::sync::RwLock;

/// Authentication domains are distinct even when the username is identical.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Realm {
    Basic,
    Proxy,
}

#[derive(Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(deny_unknown_fields)]
struct Grant {
    #[serde(deserialize_with = "realm")]
    realm: Realm,
    user: String,
    index: String,
    uuid: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    generation: NonZeroU64,
    grants: Vec<Object<Grant>>,
    #[serde(default)]
    index_grants: Vec<Object<Grant>>,
}

// Serde also accepts positional arrays for structs. Require named fields,
// without collecting into a JSON map that would collapse duplicate keys.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Fields<T>(std::marker::PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Fields<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a policy object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        d.deserialize_map(Fields(std::marker::PhantomData))
    }
}

fn realm<'de, D: Deserializer<'de>>(d: D) -> Result<Realm, D::Error> {
    match String::deserialize(d)?.as_str() {
        "basic" => Ok(Realm::Basic),
        "proxy" => Ok(Realm::Proxy),
        _ => Err(serde::de::Error::custom("unknown realm")),
    }
}

/// An immutable snapshot. Only a validated document can construct one.
pub struct Policy {
    generation: NonZeroU64,
    grants: Vec<Grant>,
    index_grants: Vec<Grant>,
}

/// Errors never contain policy content, usernames or request bytes.
#[derive(Debug, Eq, PartialEq)]
pub enum PolicyError {
    Invalid,
    Stale,
    Unavailable,
}

impl Policy {
    /// Reject the complete update on any error, including unsupported restrictions.
    pub fn parse(json: &[u8]) -> Result<Self, PolicyError> {
        let Object(Document {
            generation,
            grants,
            index_grants,
        }) = serde_json::from_slice(json).map_err(|_| PolicyError::Invalid)?;
        if generation.get() > i64::MAX as u64 {
            return Err(PolicyError::Invalid);
        }
        Ok(Self {
            generation,
            grants: Self::validate(grants)?,
            index_grants: Self::validate(index_grants)?,
        })
    }

    fn validate(entries: Vec<Object<Grant>>) -> Result<Vec<Grant>, PolicyError> {
        let mut grants: Vec<_> = entries.into_iter().map(|Object(grant)| grant).collect();
        grants.sort_unstable();
        if grants.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(PolicyError::Invalid);
        }
        for grant in &grants {
            if !valid_name(&grant.user)
                || !valid_name(&grant.index)
                || grant.index.starts_with(['.', '_', '-', '+'])
                || grant.index.bytes().any(|b| b.is_ascii_uppercase())
                || !valid_name(&grant.uuid)
                || grant.uuid == "_na_"
            {
                return Err(PolicyError::Invalid);
            }
        }
        Ok(grants)
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// A search on one resolved index. Check every shard against its own local
/// metadata and the policy generation admitted at the coordinating node.
#[derive(Clone, Copy)]
pub struct Search<'a> {
    pub realm: Realm,
    pub user: &'a str,
    pub index: &'a str,
    pub uuid: &'a str,
    pub action: &'a str,
    pub generation: u64,
}

/// One per plugin instance. Never retain the read lock while executing a query.
pub struct Policies(RwLock<Policy>);

impl Policies {
    pub fn new(initial: Policy) -> Self {
        Self(RwLock::new(initial))
    }

    /// The generation check and publication are one operation even with racing writers.
    pub fn publish(&self, next: Policy) -> Result<(), PolicyError> {
        let mut current = self.0.write().map_err(|_| PolicyError::Unavailable)?;
        if next.generation <= current.generation {
            return Err(PolicyError::Stale);
        }
        *current = next;
        Ok(())
    }

    /// Unrecognized actions, missing grants and a poisoned lock all deny access.
    pub fn permits(&self, request: Search<'_>) -> bool {
        matches!(
            request.action,
            "indices:data/read/search" | "indices:data/read/search[accelerated/direct]"
        ) && self.contains(
            request.realm,
            request.user,
            request.index,
            request.uuid,
            request.generation,
            |p| &p.grants,
        )
    }

    /// Only for a validated index/create item. There is no blanket bulk grant.
    /// Resolve every target and check the entire batch before submitting any item.
    pub fn permits_index(
        &self,
        realm: Realm,
        user: &str,
        index: &str,
        uuid: &str,
        generation: u64,
    ) -> bool {
        self.contains(realm, user, index, uuid, generation, |p| &p.index_grants)
    }

    fn contains(
        &self,
        realm: Realm,
        user: &str,
        index: &str,
        uuid: &str,
        generation: u64,
        grants: fn(&Policy) -> &[Grant],
    ) -> bool {
        let Ok(current) = self.0.read() else {
            return false;
        };
        current.generation.get() == generation
            && grants(&current)
                .binary_search_by(|grant| {
                    (
                        grant.realm,
                        grant.user.as_str(),
                        grant.index.as_str(),
                        grant.uuid.as_str(),
                    )
                        .cmp(&(realm, user, index, uuid))
                })
                .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poisoned_policy_is_unavailable() {
        let parse = || {
            Policy::parse(br#"{"generation":1,"grants":[{"realm":"proxy","user":"one","index":"data","uuid":"abc"}]}"#).unwrap()
        };
        let policies = Policies::new(parse());
        let request = Search {
            realm: Realm::Proxy,
            user: "one",
            index: "data",
            uuid: "abc",
            action: "indices:data/read/search",
            generation: 1,
        };
        assert!(policies.permits(request));
        let _ = std::panic::catch_unwind(|| {
            let _guard = policies.0.write().unwrap();
            panic!("interrupted update");
        });
        assert_eq!(policies.publish(parse()), Err(PolicyError::Unavailable));
        assert!(!policies.permits(request));
    }
}

//! Authenticated identities for a dedicated HTTPS listener.
//!
//! The TLS adapter supplies exactly one credential source per request. A proxy
//! certificate must already have passed chain, validity and client-purpose checks.
//! Its leaf fingerprint comes from the session, never from a request header.

use super::{valid_name, Realm};
use aws_lc_rs::{hmac, pbkdf2, rand::SystemRandom};
use std::num::NonZeroU32;
use std::sync::OnceLock;
use zeroize::Zeroizing;

/// PBKDF2-HMAC-SHA256 work factor from the OWASP Password Storage Cheat Sheet.
const ITERATIONS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();

/// A request principal. No password, verifier or TLS material travels with it.
#[derive(Clone, Copy)]
pub struct Principal<'a> {
    realm: Realm,
    user: &'a str,
}

impl<'a> Principal<'a> {
    pub fn realm(self) -> Realm {
        self.realm
    }

    pub fn user(self) -> &'a str {
        self.user
    }
}

/// One configured service account. Replace the entire verifier on rotation.
/// A warm hit verifies a keyed tag of the complete password. Its random key and
/// successful tag are confined to this account and never shared across restarts.
pub struct Basic {
    user: String,
    salt: [u8; 16],
    verifier: Zeroizing<[u8; 32]>,
    key: hmac::Key,
    verified: OnceLock<hmac::Tag>,
}

impl Basic {
    /// The caller loads a unique random salt and a derived verifier from secure
    /// settings. Missing randomness disables construction, never authentication.
    pub fn new(user: String, salt: [u8; 16], verifier: Zeroizing<[u8; 32]>) -> Option<Self> {
        if !valid_name(&user) {
            return None;
        }
        Some(Self {
            user,
            salt,
            verifier,
            key: hmac::Key::generate(hmac::HMAC_SHA256, &SystemRandom::new()).ok()?,
            verified: OnceLock::new(),
        })
    }

    /// The only username this verifier can authenticate.
    pub fn user(&self) -> &str {
        &self.user
    }

    /// Consume decoded Basic credentials lent for this call. The adapter clears
    /// the input after use and must bound work before scheduling cold checks.
    pub fn authenticate(&self, input: &[u8]) -> Option<Principal<'_>> {
        let password = input
            .strip_prefix(self.user.as_bytes())?
            .strip_prefix(b":")?;
        if password.is_empty() || password.iter().any(u8::is_ascii_control) {
            return None;
        }
        if let Some(tag) = self.verified.get() {
            hmac::verify(&self.key, password, tag.as_ref()).ok()?;
        } else {
            pbkdf2::verify(
                pbkdf2::PBKDF2_HMAC_SHA256,
                ITERATIONS,
                &self.salt,
                password,
                self.verifier.as_ref(),
            )
            .ok()?;
            self.verified
                .get_or_init(|| hmac::sign(&self.key, password));
        }
        Some(Principal {
            realm: Realm::Basic,
            user: &self.user,
        })
    }
}

/// A verified proxy is trusted to assert a username, never roles or grants.
pub struct Proxy {
    fingerprint: [u8; 32],
}

impl Proxy {
    pub fn new(fingerprint: [u8; 32]) -> Self {
        Self { fingerprint }
    }

    /// Accept only the configured mTLS peer and one unambiguous account name.
    pub fn authenticate<'a>(
        &self,
        verified_peer: &[u8; 32],
        user: &'a str,
    ) -> Option<Principal<'a>> {
        if verified_peer != &self.fingerprint || !valid_name(user) {
            return None;
        }
        Some(Principal {
            realm: Realm::Proxy,
            user,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_and_warm_checks_bind_every_password_byte_and_account() {
        let mut hash = Zeroizing::new([0; 32]);
        let salt = [19; 16];
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ITERATIONS,
            &salt,
            b"two:parts",
            hash.as_mut(),
        );
        assert!(Basic::new("bad:account".into(), salt, hash.clone()).is_none());
        let account = Basic::new("alice".into(), salt, hash).unwrap();
        assert_eq!(account.user(), "alice");
        for _ in 0..2 {
            for input in [
                b"bob:two:parts".as_slice(),
                b"alice",
                b"alice:",
                b"alice:two",
                b"alice:two:parts!",
                b"alice:two:parts\0",
            ] {
                assert!(account.authenticate(input).is_none());
            }
            let who = account.authenticate(b"alice:two:parts").unwrap();
            assert_eq!(who.user(), "alice");
            assert_eq!(who.realm(), Realm::Basic);
        }
        let rotated = Basic::new("alice".into(), salt, Zeroizing::new([0; 32])).unwrap();
        assert!(rotated.authenticate(b"alice:two:parts").is_none());
    }

    #[test]
    fn only_the_pinned_peer_may_assert_one_identity() {
        let proxy = Proxy::new([7; 32]);
        assert!(proxy.authenticate(&[8; 32], "alice").is_none());
        for user in ["", "alice,bob", "alice bob", "alice\n"] {
            assert!(proxy.authenticate(&[7; 32], user).is_none());
        }
        let who = proxy.authenticate(&[7; 32], "alice").unwrap();
        assert_eq!(who.realm(), Realm::Proxy);
        assert_eq!(who.user(), "alice");
    }
}

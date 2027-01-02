//! A plugin owns one generation-tagged handle. No credential or principal is
//! kept in thread-local state and errors never include request data.
use crate::error::{guard, FfiStatus};
use crate::raw::bytes_from_raw;
use lucene_engine::handle::{RegistryTag, SlotMap};
use lucene_security::identity::{Basic, Proxy};
use lucene_security::{Policies, Policy, Realm, Search};
use std::sync::{Arc, OnceLock, RwLock};
use zeroize::Zeroizing;

const MAX_CREDENTIAL_BYTES: usize = 8192;
const MAX_POLICY_BYTES: usize = 1048576;

enum Auth {
    Basic(Box<Basic>),
    Proxy(Proxy),
}

struct Service {
    auth: Auth,
    policies: Policies,
}

type Result<T> = std::result::Result<T, FfiStatus>;

fn registry() -> &'static RwLock<SlotMap<Arc<Service>>> {
    static SERVICES: OnceLock<RwLock<SlotMap<Arc<Service>>>> = OnceLock::new();
    SERVICES.get_or_init(|| RwLock::new(SlotMap::new(RegistryTag::Security)))
}

fn service(handle: u64) -> Result<Arc<Service>> {
    registry()
        .read()
        .map_err(|_| FfiStatus::InvalidHandle)?
        .get(handle)
        .cloned()
        .ok_or(FfiStatus::InvalidHandle)
}

fn text(input: &[u8]) -> Result<&str> {
    std::str::from_utf8(input).map_err(|_| FfiStatus::InvalidUtf8)
}

fn split<const N: usize>(data: &[u8]) -> Result<(&[u8; N], &[u8])> {
    data.split_first_chunk().ok_or(FfiStatus::InvalidArgument)
}

fn parse(bytes: &[u8]) -> Result<Policy> {
    Policy::parse(bytes).map_err(|_| FfiStatus::InvalidArgument)
}

/// Create a verifier. Basic configuration is salt (16 bytes), derived key
/// (32 bytes), then username. Proxy configuration is a leaf SHA-256 digest.
///
/// # Safety
/// Each input must span its stated length for the call. The aligned output
/// must be writable, exclusive and not overlap either input.
#[no_mangle]
pub unsafe extern "C" fn ffi_security_open(
    mode: i32,
    config: *const u8,
    size: usize,
    policy: *const u8,
    len: usize,
    out: *mut u64,
) -> i32 {
    guard(|| {
        if out.is_null() {
            return Err(FfiStatus::NullPointer);
        }
        if size > MAX_CREDENTIAL_BYTES || len > MAX_POLICY_BYTES {
            return Err(FfiStatus::InvalidArgument);
        }
        // SAFETY: the caller provides an exclusive output slot and readable inputs.
        let (config, policy) =
            unsafe { (bytes_from_raw(config, size)?, bytes_from_raw(policy, len)?) };
        let auth = match mode {
            1 => {
                let (salt, tail) = split::<16>(config)?;
                let (verifier, user) = split::<32>(tail)?;
                Auth::Basic(
                    Basic::new(text(user)?.to_owned(), *salt, Zeroizing::new(*verifier))
                        .map(Box::new)
                        .ok_or(FfiStatus::InvalidArgument)?,
                )
            }
            2 => Auth::Proxy(Proxy::new(
                config.try_into().map_err(|_| FfiStatus::InvalidArgument)?,
            )),
            _ => return Err(FfiStatus::InvalidArgument),
        };
        let entry = Arc::new(Service {
            auth,
            policies: Policies::new(parse(policy)?),
        });
        let handle = registry()
            .write()
            .map_err(|_| FfiStatus::InvalidHandle)?
            .insert_checked(entry)?;
        // SAFETY: the caller supplies one writable, aligned u64 slot.
        unsafe { out.write(handle) };
        Ok(())
    })
}

/// Verify decoded Basic credentials (1), a TLS peer digest and asserted user (2),
/// publish a policy (3), or check a coordinator (4) or shard (5) search,
/// or an individual index/create operation (6). Authorization
/// input is user, concrete name and UUID separated by NUL. Only 0 means success.
///
/// # Safety
/// The caller supplies len readable bytes for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn ffi_security_apply(
    handle: u64,
    operation: i32,
    generation: u64,
    input: *const u8,
    len: usize,
) -> i32 {
    guard(|| {
        let limit = if operation == 3 {
            MAX_POLICY_BYTES
        } else {
            MAX_CREDENTIAL_BYTES
        };
        if len > limit {
            return Err(FfiStatus::InvalidArgument);
        }
        let entry = service(handle)?;
        // SAFETY: the JVM keeps its input segment alive until this call returns.
        let data = unsafe { bytes_from_raw(input, len)? };
        let allowed = match (operation, &entry.auth) {
            (1, Auth::Basic(basic)) => basic.authenticate(data).is_some(),
            (2, Auth::Proxy(proxy)) => {
                let (peer, user) = split::<32>(data)?;
                proxy.authenticate(peer, text(user)?).is_some()
            }
            (3, _) => entry.policies.publish(parse(data)?).is_ok(),
            (4..=6, auth) => {
                let mut fields = text(data)?.split('\0');
                let (Some(user), Some(index), Some(uuid), None) =
                    (fields.next(), fields.next(), fields.next(), fields.next())
                else {
                    return Err(FfiStatus::InvalidArgument);
                };
                let realm = match auth {
                    Auth::Basic(basic) if basic.user() == user => Realm::Basic,
                    Auth::Basic(_) => return Err(FfiStatus::InvalidArgument),
                    Auth::Proxy(_) => Realm::Proxy,
                };
                if operation == 6 {
                    entry
                        .policies
                        .permits_index(realm, user, index, uuid, generation)
                } else {
                    entry.policies.permits(Search {
                        realm,
                        user,
                        index,
                        uuid,
                        generation,
                        action: if operation == 4 {
                            "indices:data/read/search"
                        } else {
                            "indices:data/read/search[accelerated/direct]"
                        },
                    })
                }
            }
            _ => false,
        };
        allowed.then_some(()).ok_or(FfiStatus::InvalidArgument)
    })
}

/// Stop accepting checks. In-flight readers retain their own Arc.
#[no_mangle]
pub extern "C" fn ffi_security_close(handle: u64) -> i32 {
    guard(|| {
        registry()
            .write()
            .map_err(|_| FfiStatus::InvalidHandle)?
            .remove(handle)
            .ok_or(FfiStatus::InvalidHandle)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: &[u8] = br#"{"generation":1,"grants":[{"realm":"proxy","user":"alice","index":"logs","uuid":"abc"}]}"#;

    fn open(mode: i32, config: &[u8], policy: &[u8]) -> Result<u64> {
        let mut handle = 0;
        // SAFETY: input slices live through the call and the local output does not overlap.
        let result = unsafe {
            ffi_security_open(
                mode,
                config.as_ptr(),
                config.len(),
                policy.as_ptr(),
                policy.len(),
                &mut handle,
            )
        };
        if result == 0 {
            Ok(handle)
        } else {
            Err(FfiStatus::InvalidArgument)
        }
    }

    fn apply(id: u64, op: i32, data: &[u8]) -> bool {
        // SAFETY: the slice is borrowed for the call.
        unsafe { ffi_security_apply(id, op, 1, data.as_ptr(), data.len()) == 0 }
    }

    #[test]
    fn malformed_inputs_do_not_create_a_handle() {
        // SAFETY: all lengths are zero and the null output is checked.
        let status = unsafe {
            ffi_security_open(
                1,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null_mut(),
            )
        };
        assert_eq!(status, FfiStatus::NullPointer.code());
        assert!(open(2, &[0; MAX_CREDENTIAL_BYTES + 1], POLICY).is_err());
        for (mode, bytes) in [
            (0, &[1; 32][..]),
            (1, &[0; 1]),
            (1, &[0; 48]),
            (1, &[255; 49]),
            (2, &[0; 31]),
        ] {
            assert!(open(mode, bytes, POLICY).is_err());
        }
        assert!(open(2, &[7; 32], b"{}").is_err());
    }

    #[test]
    fn stale_handles_never_select_their_replacement() {
        let first = open(2, &[1; 32], POLICY).unwrap();
        assert_eq!(ffi_security_close(first), 0);
        let handle = open(2, &[2; 32], POLICY).unwrap();
        assert_ne!(first, handle);
        let request = b"alice\0logs\0abc";
        assert!(!apply(first, 4, request));
        assert_ne!(ffi_security_close(first), 0);
        assert!(!apply(handle, 1, &[0; MAX_CREDENTIAL_BYTES + 1]));
        assert!(!apply(handle, 1, b"alice:x"));
        assert!(!apply(handle, 2, b"alice"));
        assert!(apply(handle, 2, &[&[2; 32][..], b"alice"].concat()));
        assert!(!apply(handle, 4, b"alice\0logs"));
        assert!(!apply(handle, 4, b"alice\0logs\0abc\0"));
        assert!(!apply(handle, 6, request));
        assert!(apply(handle, 4, request));
        assert!(apply(handle, 5, request));
        assert!(!apply(handle, 3, POLICY));
        assert!(apply(handle, 3, br#"{"generation":2,"grants":[]}"#));
        assert!(!apply(handle, 5, request));
        assert_eq!(ffi_security_close(handle), 0);
    }

    #[test]
    fn basic_account_cannot_use_another_users_grant() {
        let config = [&[0; 48][..], b"bob"].concat();
        let policy = std::str::from_utf8(POLICY)
            .unwrap()
            .replace("proxy", "basic");
        let handle = open(1, &config, policy.as_bytes()).unwrap();
        assert!(!apply(handle, 1, b"bob:"));
        assert!(!apply(handle, 4, b"bob\0logs\0abc"));
        assert!(!apply(handle, 4, b"alice\0logs\0abc"));
        assert_eq!(ffi_security_close(handle), 0);
    }
}

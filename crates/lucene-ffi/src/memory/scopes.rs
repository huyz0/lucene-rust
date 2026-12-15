//! Registry for cross-thread cancellation and deadlines. The registry keeps only weak
//! references. Release the bucket lock before signalling or dropping a scope.

use lucene_util::memory::Scope;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

#[repr(align(64))]
#[derive(Default)]
struct Bucket(Mutex<HashMap<i64, Weak<Scope>>>);

pub(super) struct Registry<const N: usize>([Bucket; N]);

impl<const N: usize> Registry<N> {
    pub(super) fn new() -> Self {
        assert!(N.is_power_of_two());
        Self(std::array::from_fn(|_| Bucket::default()))
    }

    fn bucket(&self, token: i64) -> std::sync::MutexGuard<'_, HashMap<i64, Weak<Scope>>> {
        // Java issues consecutive tokens. Each token always selects the same lock.
        self.0[token as usize & N.wrapping_sub(1)]
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn register(&self, token: i64, scope: &Arc<Scope>) {
        self.bucket(token).insert(token, Arc::downgrade(scope));
    }

    pub(super) fn remove(&self, token: i64) {
        self.bucket(token).remove(&token);
    }

    pub(super) fn lookup(&self, token: i64) -> Option<Arc<Scope>> {
        self.bucket(token).get(&token).and_then(Weak::upgrade)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colliding_tokens_are_independent_across_threads() {
        let registry = Registry::<32>::new();
        let tokens = [i64::MIN, -32, 0, 32, i64::MAX];
        let scopes = tokens.map(|token| {
            let scope = Scope::new("search", 0, None);
            registry.register(token, &scope);
            scope
        });
        std::thread::scope(|workers| {
            for (token, scope) in tokens.into_iter().zip(&scopes) {
                let registry = &registry;
                workers.spawn(move || {
                    assert!(Arc::ptr_eq(&registry.lookup(token).unwrap(), scope));
                    registry.remove(token);
                    assert!(registry.lookup(token).is_none());
                });
            }
        });
        registry.register(0, &scopes[0]);
        drop(scopes);
        assert!(registry.lookup(0).is_none());
    }
}

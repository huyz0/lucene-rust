//! Quota-backed local ranges shared by scorers of one demand-filled input.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::directory::Input;
use crate::error::Result;
use crate::lock::lock_ignoring_poison;

// Tiny ranges still need an entry, so the byte quota alone cannot bound
// metadata. A saturated map of in-use entries can serve a range uncached.
const MAX_ENTRIES: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Backing {
    Disk,
    Heap,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LocalRange {
    pub(crate) file: u64,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) backing: Backing,
}

#[derive(Default)]
struct Slot {
    used: AtomicU64,
    input: Mutex<Option<Arc<Input>>>,
}

impl Slot {
    fn idle(slot: &Arc<Self>) -> bool {
        Arc::strong_count(slot) == 1
            && lock_ignoring_poison(&slot.input)
                .as_ref()
                .is_some_and(|input| Arc::strong_count(input) == 1)
    }
}

#[derive(Default)]
pub(crate) struct LocalSlices {
    clock: AtomicU64,
    slots: Mutex<HashMap<LocalRange, Arc<Slot>>>,
}

impl LocalSlices {
    fn slot(&self, key: LocalRange) -> Option<Arc<Slot>> {
        let mut slots = lock_ignoring_poison(&self.slots);
        if let Some(slot) = slots.get(&key) {
            return Some(Arc::clone(slot));
        }
        if slots.len() == MAX_ENTRIES {
            let vacant = slots
                .iter()
                .find(|(_, slot)| {
                    Arc::strong_count(slot) == 1 && lock_ignoring_poison(&slot.input).is_none()
                })
                .map(|(key, _)| *key)?;
            slots.remove(&vacant);
        }
        let slot = Arc::new(Slot::default());
        slots.insert(key, Arc::clone(&slot));
        Some(slot)
    }

    fn load(&self, backing: Backing, build: impl Fn() -> Result<Input>) -> Result<Input> {
        let error = match build() {
            Ok(input) => return Ok(input),
            Err(error) => error,
        };
        if error
            .local_input_shortfall_bytes()
            .is_some_and(|missing| self.evict_for(backing, missing))
        {
            return build();
        }
        Err(error)
    }

    fn evict_for(&self, backing: Backing, missing: u64) -> bool {
        let mut slots = lock_ignoring_poison(&self.slots);
        let mut idle: Vec<_> = slots
            .iter()
            .filter(|(key, slot)| key.backing == backing && Slot::idle(slot))
            .map(|(key, slot)| (*key, slot.used.load(Ordering::Relaxed)))
            .collect();
        let bytes = |key: LocalRange| key.end.saturating_sub(key.start) as u64;
        if idle
            .iter()
            .fold(0u64, |total, (key, _)| total.saturating_add(bytes(*key)))
            < missing
        {
            return false;
        }
        idle.sort_unstable_by_key(|(_, used)| *used);
        let mut remaining = missing;
        for (key, _) in idle {
            if remaining == 0 {
                break;
            }
            slots.remove(&key);
            remaining = remaining.saturating_sub(bytes(key));
        }
        true
    }

    pub(crate) fn get_or_load(
        &self,
        key: LocalRange,
        build: impl Fn() -> Result<Input>,
    ) -> Result<Input> {
        let Some(slot) = self.slot(key) else {
            return self.load(key.backing, build);
        };
        // A miss holds only this cell during I/O. The shared map remains
        // available to caches for other ranges and to quota reclamation.
        let mut input = lock_ignoring_poison(&slot.input);
        if input.is_none() {
            *input = Some(Arc::new(self.load(key.backing, build)?));
        }
        let local = input.as_ref().expect("range was loaded");
        slot.used.store(
            self.clock.fetch_add(1, Ordering::Relaxed),
            Ordering::Relaxed,
        );
        Input::slice_of(local, 0, local.len())
    }

    pub(crate) fn forget_file(&self, file: u64) {
        lock_ignoring_poison(&self.slots).retain(|range, _| range.file != file);
    }

    pub(crate) fn evict_idle_heap(&self) -> bool {
        let mut slots = lock_ignoring_poison(&self.slots);
        let before = slots.len();
        slots.retain(|key, slot| key.backing != Backing::Heap || !Slot::idle(slot));
        slots.len() < before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_ranges_cannot_grow_the_cache_metadata() {
        let cache = LocalSlices::default();
        let key = |start: usize| LocalRange {
            file: 1,
            start,
            end: start.saturating_add(1),
            backing: Backing::Heap,
        };
        let load = || Ok(Input::Owned(vec![5]));
        let held: Vec<_> = (0..MAX_ENTRIES)
            .map(|start| cache.get_or_load(key(start), load).unwrap())
            .collect();
        let extra = key(MAX_ENTRIES);
        assert_eq!(&*cache.get_or_load(extra, load).unwrap(), &[5]);
        assert!(!lock_ignoring_poison(&cache.slots).contains_key(&extra));

        drop(held);
        cache.get_or_load(extra, load).unwrap();
        let slots = lock_ignoring_poison(&cache.slots);
        assert_eq!(slots.len(), MAX_ENTRIES);
        assert!(!slots.contains_key(&extra));
        assert!(slots.contains_key(&key(0)));
    }

    #[test]
    fn quota_retry_evicts_only_the_oldest_idle_range_of_the_right_kind() {
        let cache = LocalSlices::default();
        let key = |file, backing| LocalRange {
            file,
            start: 0,
            end: 4,
            backing,
        };
        let load = || Ok(Input::Owned(vec![5; 4]));
        let heap = key(1, Backing::Heap);
        let busy = key(2, Backing::Disk);
        let cold = key(3, Backing::Disk);
        let hot = key(4, Backing::Disk);
        cache.get_or_load(heap, load).unwrap();
        let held = cache.get_or_load(busy, load).unwrap();
        cache.get_or_load(hot, load).unwrap();
        cache.get_or_load(cold, load).unwrap();
        cache
            .get_or_load(hot, || panic!("expected cache hit"))
            .unwrap();
        let attempts = std::cell::Cell::new(0usize);
        let added = cache
            .get_or_load(key(5, Backing::Disk), || {
                attempts.set(attempts.get().saturating_add(1usize));
                if attempts.get() == 1 {
                    return Err(crate::Error::local_input_shortfall(
                        "full".into(),
                        12,
                        4,
                        12,
                    ));
                }
                load()
            })
            .unwrap();
        assert_eq!(attempts.get(), 2);
        assert_eq!(&*added, &[5; 4]);
        assert_eq!(&*held, &[5; 4]);
        {
            let slots = lock_ignoring_poison(&cache.slots);
            assert!(!slots.contains_key(&cold));
            assert!(
                slots.contains_key(&busy) && slots.contains_key(&hot) && slots.contains_key(&heap)
            );
        }
        assert!(cache.evict_idle_heap());
        assert!(!cache.evict_idle_heap());
        cache.forget_file(2);
        assert!(!lock_ignoring_poison(&cache.slots).contains_key(&busy));
        assert_eq!(&*held, &[5; 4]);
    }

    #[test]
    fn impossible_admission_keeps_an_idle_range_warm() {
        use crate::error::Error;

        let cache = LocalSlices::default();
        let warm = LocalRange {
            file: 1,
            start: 0,
            end: 4096,
            backing: Backing::Disk,
        };
        cache
            .get_or_load(warm, || Ok(Input::Owned(vec![5; 4096])))
            .unwrap();

        for (requested, limit) in [(8192, 4096), (8192, 8192)] {
            let too_large = LocalRange {
                file: 2,
                end: 8192,
                ..warm
            };
            let refuse = || {
                Err(Error::local_input_shortfall(
                    "quota exhausted".into(),
                    8192,
                    requested,
                    limit,
                ))
            };
            assert!(cache.get_or_load(too_large, refuse).is_err());
            let cached = cache
                .get_or_load(warm, || panic!("warm input was evicted"))
                .unwrap();
            assert_eq!(cached[0], 5);
        }
    }
}

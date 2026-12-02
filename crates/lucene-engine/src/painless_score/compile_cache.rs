//! A bounded cache of compiled Painless source, so a script is compiled once
//! and not once a segment or a request: a compile is tens of microseconds
//! even for a one-line script, and a query decodes its tree per segment.
//!
//! Keyed by the context kind and the source, which decide the script alone;
//! a failure is not kept. Process-wide, bounded by entries and source bytes
//! (with the front end's IR node cap, the size of each script).

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use lucene_painless::ir;

/// Scripts the cache holds at most.
const MAX_ENTRIES: usize = 64;

/// Source bytes the cache holds at most.
const MAX_SOURCE_BYTES: usize = 256 << 10;

type Key = (u8, Box<str>);

#[derive(Default)]
struct State {
    map: HashMap<Key, (ir::Script, bool)>,
    order: VecDeque<Key>,
    bytes: usize,
    hits: u64,
    misses: u64,
}

/// Compiled scripts by kind and source, oldest out.
pub(super) struct CompileCache {
    max_entries: usize,
    max_bytes: usize,
    state: Mutex<State>,
}

impl CompileCache {
    pub(super) fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries,
            max_bytes,
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The script of `source` as `kind`, compiled by `compile` and kept when
    /// it is not here. An error is returned and not kept.
    pub(super) fn get_or_compile<E>(
        &self,
        kind: u8,
        source: &str,
        compile: impl FnOnce() -> Result<(ir::Script, bool), E>,
    ) -> Result<(ir::Script, bool), E> {
        let key: Key = (kind, Box::from(source)); // alloc-ok: one copy of the source, at most 65,535 bytes
        {
            let mut s = self.lock();
            if let Some(v) = s.map.get(&key) {
                let v = v.clone();
                s.hits = s.hits.saturating_add(1);
                return Ok(v);
            }
            s.misses = s.misses.saturating_add(1);
        }
        // Compiled outside the lock: the compile is the slow part.
        let value = compile()?;
        let size = source.len();
        if size > self.max_bytes {
            return Ok(value);
        }
        let mut s = self.lock();
        if s.map.contains_key(&key) {
            return Ok(value);
        }
        while !s.order.is_empty()
            && (s.map.len() >= self.max_entries || s.bytes.saturating_add(size) > self.max_bytes)
        {
            if let Some(old) = s.order.pop_front() {
                if s.map.remove(&old).is_some() {
                    s.bytes = s.bytes.saturating_sub(old.1.len());
                }
            }
        }
        s.order.push_back(key.clone());
        s.map.insert(key, value.clone());
        s.bytes = s.bytes.saturating_add(size);
        Ok(value)
    }

    /// Hits and misses so far.
    #[cfg(test)]
    pub(super) fn counts(&self) -> (u64, u64) {
        let s = self.lock();
        (s.hits, s.misses)
    }

    /// Scripts and source bytes held now.
    #[cfg(test)]
    pub(super) fn held(&self) -> (usize, usize) {
        let s = self.lock();
        (s.map.len(), s.bytes)
    }
}

/// The process's cache.
pub(super) fn shared() -> &'static CompileCache {
    static CACHE: OnceLock<CompileCache> = OnceLock::new();
    CACHE.get_or_init(|| CompileCache::new(MAX_ENTRIES, MAX_SOURCE_BYTES))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compiled(kind: u8, source: &str) -> Result<(ir::Script, bool), String> {
        super::super::source::script(source, kind).map_err(|e| e.to_string())
    }

    #[test]
    fn a_repeated_source_is_compiled_once_and_equals_a_fresh_compile() {
        let c = CompileCache::new(8, 1 << 10);
        let src = "doc['price'].value * 2";
        let first = c
            .get_or_compile(0, src, || compiled(0, src))
            .expect("compiles");
        let again = c
            .get_or_compile(0, src, || -> Result<_, String> { panic!("compiled twice") })
            .expect("cached");
        assert_eq!(first, again);
        assert_eq!(first, compiled(0, src).expect("compiles"));
        assert_eq!(c.counts(), (1, 1));
        // Another kind is another script.
        let filter = c.get_or_compile(2, "doc['price'].value > 3", || {
            compiled(2, "doc['price'].value > 3")
        });
        assert!(filter.is_ok());
        assert_eq!(c.counts(), (1, 2));
    }

    #[test]
    fn a_failure_is_not_kept() {
        let c = CompileCache::new(8, 1 << 10);
        assert!(c.get_or_compile(0, "1 +", || compiled(0, "1 +")).is_err());
        assert!(c.get_or_compile(0, "1 +", || compiled(0, "1 +")).is_err());
        assert_eq!(c.counts(), (0, 2));
        assert_eq!(c.held(), (0, 0));
    }

    #[test]
    fn the_cache_holds_no_more_than_its_entries_and_bytes() {
        let c = CompileCache::new(2, 40);
        for i in 0..5 {
            let src = format!("doc['price'].value * {i}");
            c.get_or_compile(0, &src, || compiled(0, &src))
                .expect("compiles");
            let (n, bytes) = c.held();
            assert!(n <= 2 && bytes <= 40, "{n} {bytes}");
        }
        // The oldest went first: the newest is still a hit.
        let src = "doc['price'].value * 4";
        c.get_or_compile(0, src, || -> Result<_, String> { panic!("evicted") })
            .expect("held");
        // A source over the byte budget is compiled and not kept.
        let long = format!("doc['price'].value * 1{}", " ".repeat(40));
        c.get_or_compile(0, &long, || compiled(0, &long))
            .expect("compiles");
        assert!(c.held().1 <= 40);
    }
}

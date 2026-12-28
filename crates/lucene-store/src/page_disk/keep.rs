//! Keeping a disk tier across a restart.
//!
//! [`DiskTier::save`] freezes the tier (no page is stored and no slot's
//! space released from then on), syncs the slabs, and writes every published
//! page's record to `index` beside them: written to `index.tmp`, synced,
//! renamed, the directory synced. [`load`] reads it back when the tier is
//! opened with the same identity, page size and slot sizes, then removes it
//! and syncs the directory before anything is written: a crash after the
//! load finds no index and starts empty, never from records that no longer
//! describe the slabs. Each record holds a CRC-32 of its page's bytes,
//! checked on the page's first read, so bytes that changed under a record
//! (a torn or lost write, a disk restored from elsewhere) are a miss, never
//! a wrong page.
//!
//! The directory is locked ([`std::fs::File::try_lock`]) while the tier is
//! open: two processes never share the slabs.
//!
//! Index layout, little-endian: `MAGIC`, version (u32), identity (u32
//! length, bytes), page size (u64), class sizes (u32 count, u32 each), hand (u64), files (u32
//! count; each u32 id, u32 key length, key bytes), each class's slots (u32
//! count; each u32 file, u32 page, u32 length, u32 CRC, u8 chances, u8
//! hits), the ring (u32 count, u32 slot each), then a CRC-32 of everything
//! before it.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use super::{
    join, split, Class, DiskTier, FileSlots, Slot, State, CHANCE_MASK, CHANCE_SHIFT, INDEX_MASK,
    NONE, SLOTS_PER_SLAB, UNVERIFIED, WRITING,
};
use crate::error::{Error, Result};
use crate::lock::lock_ignoring_poison;

const MAGIC: &[u8; 8] = b"LRDTKEEP";
const VERSION: u32 = 2;
const INDEX: &str = "index";
const INDEX_TMP: &str = "index.tmp";
const LOCK: &str = "lock";
/// The longest identity or file key an index may hold.
const MAX_TEXT: u32 = 64 << 10;

/// What a kept tier was opened as.
pub(crate) struct Kept {
    identity: String,
    /// Held locked until the tier is saved or dropped.
    lock: Mutex<Option<File>>,
}

impl Kept {
    /// Locks `root` (which exists) for this process.
    pub(crate) fn lock(root: &Path, identity: &str) -> Result<Kept> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join(LOCK))?;
        file.try_lock().map_err(|e| {
            Error::Io(std::io::Error::other(format!(
                "the disk tier at {} is in use by another process: {e}",
                root.display()
            )))
        })?;
        Ok(Kept {
            identity: identity.to_owned(),
            lock: Mutex::new(Some(file)),
        })
    }
}

/// What opening a kept tier found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    /// Pages loaded from the saved index (after any eviction to the budget).
    pub pages: u64,
    /// Bytes those pages hold.
    pub bytes: u64,
    /// Why the tier started empty instead, when it did: no index (the
    /// last stop did not save, or the directory is new), or one that does
    /// not match or does not read.
    pub empty_because: Option<String>,
}

/// What [`DiskTier::save`] wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    /// Pages the index names.
    pub pages: u64,
    /// Bytes those pages hold.
    pub bytes: u64,
    /// The index file's length.
    pub index_bytes: u64,
}

impl DiskTier {
    /// Freezes the tier and writes its index, naming the published pages of
    /// the files whose key `keep_key` accepts. The tier serves reads after
    /// it but stores nothing more, and saves only once. An error leaves
    /// either no index, so the next start is empty, or a complete one.
    pub(crate) fn save(&self, keep_key: &dyn Fn(&str) -> bool) -> Result<Saved> {
        let Some(kept) = &self.kept else {
            return Err(Error::IllegalArgument(
                "only a kept disk tier can be saved".into(),
            ));
        };
        let keys: Vec<(Arc<str>, u32)> = {
            let st = lock_ignoring_poison(&self.state);
            if self.frozen.swap(true, Ordering::AcqRel) {
                return Err(Error::IllegalArgument(
                    "the disk tier was already saved".into(),
                ));
            }
            st.ids.iter().map(|(k, id)| (Arc::clone(k), *id)).collect()
        };
        // Asked without the tier's lock, so `keep_key` may use the cache. A
        // frozen tier only loses files meanwhile, never gains them.
        let kept_ids: HashSet<u32> = keys
            .into_iter()
            .filter(|(key, _)| keep_key(key))
            .map(|(_, id)| id)
            .collect();
        let (bytes, pages, held) = {
            let st = lock_ignoring_poison(&self.state);
            encode(
                &st,
                &kept.identity,
                self.page_size,
                &self.class_len,
                &kept_ids,
            )
        };
        for files in lock_ignoring_poison(&self.slabs).iter() {
            for file in files {
                file.sync_data()?;
            }
        }
        let tmp = self.root.join(INDEX_TMP);
        {
            let mut out = File::create(&tmp)?;
            out.write_all(&bytes)?;
            out.sync_all()?;
        }
        std::fs::rename(&tmp, self.root.join(INDEX))?;
        sync_dir(&self.root)?;
        // Saved and frozen: it reads and writes nothing more, so the next
        // opener (another process, or this one) may have the directory.
        drop(lock_ignoring_poison(&kept.lock).take());
        Ok(Saved {
            pages,
            bytes: held,
            index_bytes: bytes.len() as u64,
        })
    }
}

/// Loads the index left in `tier`'s directory into the empty `tier`, then
/// removes it and everything else there that is not a slab it names.
pub(crate) fn load(tier: &DiskTier) -> Result<Loaded> {
    let Some(kept) = &tier.kept else {
        return Ok(Loaded::default());
    };
    let path = tier.root.join(INDEX);
    let read = match read_index(&path, max_index_bytes(tier.budget)) {
        Ok(bytes) => decode(
            &bytes,
            &kept.identity,
            tier.page_size,
            &tier.class_len,
            tier.max_chances,
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("no saved index".to_owned()),
        Err(e) => Err(format!("the saved index does not read: {e}")),
    };
    // Gone, and its removal durable, before any slab is written.
    match std::fs::remove_file(&path) {
        Ok(()) => sync_dir(&tier.root)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let (state, empty_because) = match read {
        Ok(state) => (Some(state), None),
        Err(why) => (None, Some(why)),
    };
    let mut slabs = vec![0usize; tier.class_len.len()];
    if let Some(state) = &state {
        for (c, class) in state.classes.iter().enumerate() {
            slabs[c] = class.slots.len().div_ceil(SLOTS_PER_SLAB as usize);
        }
    }
    clean(&tier.root, &slabs)?;
    let Some(state) = state else {
        return Ok(Loaded {
            empty_because,
            ..Loaded::default()
        });
    };
    let mut st = lock_ignoring_poison(&tier.state);
    *st = state;
    // Free slots' space goes back to the filesystem: a file the index left
    // out, or a page being written when it was saved, still has bytes there.
    let free: Vec<u32> = st
        .classes
        .iter()
        .enumerate()
        .flat_map(|(c, class)| class.free.iter().filter_map(move |&i| join(c, i as usize)))
        .collect();
    tier.discard_all(&free);
    if st.footprint > tier.budget {
        let mut evicted = Vec::new();
        tier.evict(&mut st, 0, &mut evicted);
        tier.discard_all(&evicted);
    }
    let pages = st
        .classes
        .iter()
        .flat_map(|c| c.slots.iter())
        .filter(|s| s.file != NONE)
        .count() as u64;
    Ok(Loaded {
        pages,
        bytes: st.used,
        empty_because: None,
    })
}

/// The longest index a tier of `budget` bytes can have written: a record
/// and a ring entry for every 4 KiB slot it could hold, plus room for keys.
fn max_index_bytes(budget: u64) -> u64 {
    (budget / 4096).saturating_mul(32).saturating_add(256 << 20)
}

/// The index at `path`, refused past `max` bytes so a damaged length cannot
/// ask for unbounded memory.
fn read_index(path: &Path, max: u64) -> std::io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    if len > max {
        return Err(std::io::Error::other(format!(
            "{len} bytes, more than a tier of this budget writes ({max})"
        )));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    BufReader::new(file).take(max).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Locks `root`'s lock file, if there is one, only to see that no kept tier
/// holds it: an error when one does.
pub(crate) fn refuse_if_locked(root: &Path) -> Result<()> {
    match File::open(root.join(LOCK)) {
        Ok(file) => file.try_lock().map_err(|e| {
            Error::Io(std::io::Error::other(format!(
                "the disk tier at {} is in use by another process: {e}",
                root.display()
            )))
        }),
        Err(_) => Ok(()),
    }
}

/// Removes everything in `root` but the lock and the first `slabs[c]` slab
/// files of each class `c`.
fn clean(root: &Path, slabs: &[usize]) -> Result<()> {
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let keep = name
            .to_str()
            .is_some_and(|n| n == LOCK || is_kept_slab(n, slabs));
        if keep {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn is_kept_slab(name: &str, slabs: &[usize]) -> bool {
    let Some((class, n)) = name.strip_prefix("slab-").and_then(|r| r.split_once('-')) else {
        return false;
    };
    let (Ok(class), Ok(n)) = (class.parse::<usize>(), n.parse::<usize>()) else {
        return false;
    };
    // Only the canonical spelling: `slab-01-0` is not a slab.
    format!("slab-{class}-{n}") == name && slabs.get(class).is_some_and(|&count| n < count)
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> Result<()> {
    File::open(dir)?.sync_all()?;
    Ok(())
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> Result<()> {
    Ok(())
}

/// The index of `st`: its bytes, the pages it names and their bytes.
fn encode(
    st: &State,
    identity: &str,
    page_size: usize,
    class_len: &[u32],
    kept: &HashSet<u32>,
) -> (Vec<u8>, u64, u64) {
    let saved = |s: &Slot| s.file != NONE && s.flags & WRITING == 0 && kept.contains(&s.file);
    // Only files with a page in the index.
    let named: HashSet<u32> = st
        .classes
        .iter()
        .flat_map(|c| c.slots.iter())
        .filter(|s| saved(s))
        .map(|s| s.file)
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u32(&mut out, VERSION);
    put_text(&mut out, identity);
    out.extend_from_slice(&(page_size as u64).to_le_bytes());
    put_u32(&mut out, class_len.len() as u32);
    for len in class_len {
        put_u32(&mut out, *len);
    }
    out.extend_from_slice(&(st.hand as u64).to_le_bytes());
    let files: Vec<(&Arc<str>, u32)> = st
        .ids
        .iter()
        .filter(|(_, id)| named.contains(id))
        .map(|(key, id)| (key, *id))
        .collect();
    put_u32(&mut out, files.len() as u32);
    for (key, id) in files {
        put_u32(&mut out, id);
        put_text(&mut out, key);
    }
    let (mut pages, mut bytes) = (0u64, 0u64);
    for class in &st.classes {
        put_u32(&mut out, class.slots.len() as u32);
        for s in &class.slots {
            let s = if saved(s) {
                pages = pages.saturating_add(1);
                bytes = bytes.saturating_add(u64::from(s.len));
                *s
            } else {
                Slot {
                    file: NONE,
                    ..Slot::default()
                }
            };
            put_u32(&mut out, s.file);
            put_u32(&mut out, s.page);
            put_u32(&mut out, s.len);
            put_u32(&mut out, s.crc);
            out.push((s.flags & CHANCE_MASK) >> CHANCE_SHIFT);
            out.push(s.hits);
        }
    }
    put_u32(&mut out, st.ring.len() as u32);
    for slot in &st.ring {
        put_u32(&mut out, *slot);
    }
    let sum = crc32fast::hash(&out);
    put_u32(&mut out, sum);
    (out, pages, bytes)
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    put_u32(out, text.len() as u32);
    out.extend_from_slice(text.as_bytes());
}

/// Reads an index body whose checksum matched.
struct Input<'a> {
    inner: &'a [u8],
}

impl Input<'_> {
    fn bytes<const N: usize>(&mut self) -> std::result::Result<[u8; N], String> {
        let mut b = [0u8; N];
        self.inner
            .read_exact(&mut b)
            .map_err(|e| format!("the saved index is cut short: {e}"))?;
        Ok(b)
    }

    fn u8(&mut self) -> std::result::Result<u8, String> {
        Ok(self.bytes::<1>()?[0])
    }

    fn u32(&mut self) -> std::result::Result<u32, String> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }

    fn u64(&mut self) -> std::result::Result<u64, String> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }

    fn text(&mut self) -> std::result::Result<String, String> {
        let len = self.u32()?;
        if len > MAX_TEXT {
            return Err(format!("the saved index holds a text of {len} bytes"));
        }
        let mut b = vec![0u8; len as usize];
        self.inner
            .read_exact(&mut b)
            .map_err(|e| format!("the saved index is cut short: {e}"))?;
        String::from_utf8(b).map_err(|_| "the saved index holds a key that is not UTF-8".to_owned())
    }
}

/// The state an index describes, or why it cannot be used.
fn decode(
    bytes: &[u8],
    identity: &str,
    page_size: usize,
    class_len: &[u32],
    max_chances: u8,
) -> std::result::Result<State, String> {
    // The checksum first: nothing is sized from a field it does not vouch for.
    let body_len = bytes
        .len()
        .checked_sub(4)
        .ok_or("the saved index is cut short")?;
    let (body, trailer) = bytes.split_at(body_len);
    let trailer: [u8; 4] = trailer
        .try_into()
        .map_err(|_| "the saved index is cut short")?;
    if u32::from_le_bytes(trailer) != crc32fast::hash(body) {
        return Err("the saved index does not match its checksum".to_owned());
    }
    let mut input = Input { inner: body };
    if &input.bytes::<8>()? != MAGIC {
        return Err("the saved index is not an index".to_owned());
    }
    let version = input.u32()?;
    if version != VERSION {
        return Err(format!(
            "the saved index is version {version}, not {VERSION}"
        ));
    }
    if input.text()? != identity {
        return Err("the saved index belongs to another store or build".to_owned());
    }
    // The slot sizes are rounded, so they alone do not tell page sizes apart.
    if input.u64()? != page_size as u64 {
        return Err("the saved index has another page size".to_owned());
    }
    let classes = input.u32()?;
    let mut lens = Vec::new();
    for _ in 0..classes.min(64) {
        lens.push(input.u32()?);
    }
    if lens != class_len {
        return Err("the saved index has other slot sizes".to_owned());
    }
    let hand = input.u64()?;
    let nfiles = input.u32()?;
    let mut ids = HashMap::new();
    let mut files = HashMap::new();
    let mut next_id = 0u32;
    for _ in 0..nfiles {
        let id = input.u32()?;
        let key: Arc<str> = Arc::from(input.text()?);
        if id >= NONE - 1 {
            return Err("the saved index names a file past the ids".to_owned());
        }
        if files.contains_key(&id) || ids.contains_key(&key) {
            return Err("the saved index names a file twice".to_owned());
        }
        next_id = next_id.max(id.saturating_add(1));
        ids.insert(key, id);
        files.insert(
            id,
            FileSlots {
                pages: Vec::new(),
                pinned: false,
            },
        );
    }
    let mut st = State {
        ids,
        files,
        next_id,
        ..State::default()
    };
    let mut total = 0usize;
    for (c, &slot_len) in class_len.iter().enumerate() {
        let n = input.u32()?;
        if n > INDEX_MASK {
            return Err("the saved index holds too many slots".to_owned());
        }
        let mut class = Class::default();
        for i in 0..n {
            let file = input.u32()?;
            let page = input.u32()?;
            let len = input.u32()?;
            let crc = input.u32()?;
            let chances = input.u8()?.min(max_chances);
            let hits = input.u8()?;
            let slot = join(c, i as usize).ok_or("the saved index holds a slot past the ids")?;
            if file == NONE {
                class.slots.push(Slot {
                    file: NONE,
                    ..Slot::default()
                });
                class.free.push(i);
                continue;
            }
            if len > slot_len {
                return Err("the saved index holds a page longer than its slot".to_owned());
            }
            let f = st
                .files
                .get_mut(&file)
                .ok_or("the saved index holds a page of no file")?;
            let p = page as usize;
            if f.pages.len() <= p {
                f.pages.resize(p.saturating_add(1), NONE);
            }
            if f.pages[p] != NONE {
                return Err("the saved index holds a page twice".to_owned());
            }
            f.pages[p] = slot;
            st.used = st.used.saturating_add(u64::from(len));
            st.footprint = st.footprint.saturating_add(u64::from(slot_len));
            class.slots.push(Slot {
                file,
                page,
                len,
                crc,
                generation: 0,
                flags: UNVERIFIED | (chances << CHANCE_SHIFT),
                hits,
            });
        }
        total = total.saturating_add(n as usize);
        st.classes.push(class);
    }
    let nring = input.u32()? as usize;
    if nring != total {
        return Err("the saved index's ring does not hold every slot".to_owned());
    }
    let mut seen = HashSet::with_capacity(nring);
    for _ in 0..nring {
        let slot = input.u32()?;
        let (c, i) = split(slot);
        let known = st.classes.get(c).is_some_and(|class| i < class.slots.len());
        if !known || !seen.insert(slot) {
            return Err("the saved index's ring names a slot it does not hold".to_owned());
        }
        st.ring.push(slot);
    }
    st.hand = usize::try_from(hand).unwrap_or(0);
    if st.hand >= st.ring.len() {
        st.hand = 0;
    }
    if !input.inner.is_empty() {
        return Err("the saved index runs past its ring".to_owned());
    }
    Ok(st)
}

#[cfg(test)]
mod tests;

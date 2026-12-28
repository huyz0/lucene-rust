#![cfg(test)]
// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use lucene_util::test_support::TempDir;

const PAGE: usize = 4096;

fn key(s: &str) -> Arc<str> {
    Arc::from(s)
}

fn open(root: &Path, budget: u64, identity: &str) -> (DiskTier, Loaded) {
    DiskTier::open_kept(root, budget, PAGE, 3, identity).expect("opens")
}

fn all(_: &str) -> bool {
    true
}

fn names(root: &Path) -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    n.sort();
    n
}

/// A tier holding pages of `a` and `b`, saved, and its directory.
fn saved(tmp: &TempDir) -> std::path::PathBuf {
    let root = tmp.path().join("t");
    let (d, loaded) = open(&root, 1 << 20, "id");
    assert_eq!(loaded.empty_because.as_deref(), Some("no saved index"));
    d.put(&key("a"), 0, &[1; 100]);
    d.put(&key("a"), 3, &[2; 4096]);
    d.put(&key("b"), 1, &[3; 5000]);
    d.get(&key("a"), 3).unwrap();
    d.get(&key("a"), 3).unwrap();
    let s = d.save(&all).unwrap();
    assert_eq!((s.pages, s.bytes), (3, 100 + 4096 + 5000));
    assert!(s.index_bytes > 0);
    root
}

#[test]
fn a_saved_tier_is_loaded_with_its_reads_and_its_index_is_gone_once_loaded() {
    let tmp = TempDir::new("keep-round-trip");
    let root = saved(&tmp);
    let (d, loaded) = open(&root, 1 << 20, "id");
    assert_eq!(
        loaded,
        Loaded {
            pages: 3,
            bytes: 100 + 4096 + 5000,
            empty_because: None
        }
    );
    assert!(!root.join(INDEX).exists(), "a crash from here starts empty");
    assert_eq!(d.used(), 100 + 4096 + 5000);
    assert_eq!(d.footprint(), 4096 + 4096 + 8192);
    let hot = d.resident(&["a"], 10);
    assert_eq!(hot[0].iter().find(|r| r.page == 3).unwrap().hits, 2);
    assert_eq!(&d.get(&key("a"), 0).unwrap()[..], &[1; 100][..]);
    assert_eq!(&d.get(&key("a"), 3).unwrap()[..], &[2; 4096][..]);
    assert_eq!(&d.get(&key("b"), 1).unwrap()[..], &[3; 5000][..]);
    // Checked once: the page is now an ordinary one.
    assert_eq!(&d.get(&key("b"), 1).unwrap()[..], &[3; 5000][..]);
    assert_eq!(d.rejected(), 0);
    // New pages go into free slots and new ones after the loaded slabs.
    d.put(&key("c"), 0, &[4; 10]);
    assert_eq!(&d.get(&key("c"), 0).unwrap()[..], &[4; 10][..]);
    assert_eq!(&d.get(&key("a"), 0).unwrap()[..], &[1; 100][..]);
    drop(d);
    let (_d, again) = open(&root, 1 << 20, "id");
    assert_eq!(again.empty_because.as_deref(), Some("no saved index"));
    assert_eq!(names(&root), [LOCK]);
}

#[test]
fn another_identity_or_page_size_starts_empty_and_clears_the_directory() {
    let tmp = TempDir::new("keep-identity");
    let root = saved(&tmp);
    std::fs::write(root.join("stray"), b"x").unwrap();
    std::fs::create_dir(root.join("dir")).unwrap();
    let (d, loaded) = open(&root, 1 << 20, "other");
    assert_eq!(
        loaded.empty_because.as_deref(),
        Some("the saved index belongs to another store or build")
    );
    assert_eq!(loaded.pages, 0);
    assert!(d.get(&key("a"), 0).is_none());
    assert_eq!(names(&root), [LOCK]);
    drop(d);

    let tmp = TempDir::new("keep-page-size");
    let root = saved(&tmp);
    let (_d, loaded) = DiskTier::open_kept(&root, 1 << 20, 2 * PAGE, 1, "id").unwrap();
    assert!(loaded.empty_because.unwrap().contains("another page size"));
    drop(_d);
    // A page size whose slots round to the same sizes: a page number names
    // other bytes of the file all the same.
    let tmp = TempDir::new("keep-page-size-rounded");
    let root = saved(&tmp);
    let (d, loaded) = DiskTier::open_kept(&root, 1 << 20, PAGE - 1024, 1, "id").unwrap();
    assert_eq!(d.class_len, open_classes(&tmp));
    assert!(loaded.empty_because.unwrap().contains("another page size"));
    assert!(d.get(&key("a"), 3).is_none());
}

/// The slot sizes of a tier of [`PAGE`]-byte pages.
fn open_classes(tmp: &TempDir) -> Vec<u32> {
    let d = DiskTier::open(&tmp.path().join("other"), 1 << 20, PAGE, 1).unwrap();
    d.class_len.clone()
}

#[test]
fn a_page_whose_bytes_changed_is_a_miss_and_its_slot_is_freed() {
    let tmp = TempDir::new("keep-crc");
    let root = saved(&tmp);
    // `a`'s page 3 is the second 4 KiB slot of the first class: overwrite it.
    let slab = root.join("slab-0-0");
    let mut bytes = std::fs::read(&slab).unwrap();
    bytes[4096] ^= 0xff;
    std::fs::write(&slab, &bytes).unwrap();
    let (d, _) = open(&root, 1 << 20, "id");
    assert!(d.get(&key("a"), 3).is_none());
    assert!(!d.contains(&key("a"), 3));
    assert_eq!(d.rejected(), 1);
    assert_eq!(&d.get(&key("a"), 0).unwrap()[..], &[1; 100][..]);
    // Refetched and stored again, it is served.
    d.put(&key("a"), 3, &[5; 4096]);
    assert_eq!(&d.get(&key("a"), 3).unwrap()[..], &[5; 4096][..]);
}

#[test]
fn a_saved_tier_stores_and_serves_nothing_more_and_lets_go_of_its_directory() {
    let tmp = TempDir::new("keep-frozen");
    let root = tmp.path().join("t");
    let (d, _) = open(&root, 1 << 20, "id");
    d.put(&key("a"), 0, &[1; 100]);
    d.save(&all).unwrap();
    d.put(&key("a"), 1, &[2; 100]);
    assert!(!d.contains(&key("a"), 1));
    // The next opener may write the slabs: a saved tier reads none.
    assert!(d.get(&key("a"), 0).is_none());
    // A forgotten file's slot is not released: the index still names it.
    d.forget_prefix("a");
    // Opened again while the saved tier is still alive, in this process.
    let (again, loaded) = open(&root, 1 << 20, "id");
    assert_eq!(loaded.pages, 1);
    assert_eq!(&again.get(&key("a"), 0).unwrap()[..], &[1; 100][..]);
    drop(d);
    assert_eq!(&again.get(&key("a"), 0).unwrap()[..], &[1; 100][..]);
}

#[test]
fn only_the_files_kept_are_saved() {
    let tmp = TempDir::new("keep-filter");
    let root = tmp.path().join("t");
    let (d, _) = open(&root, 1 << 20, "id");
    d.put(&key("keep/x"), 0, &[1; 100]);
    d.put(&key("drop/y"), 0, &[2; 100]);
    let s = d.save(&|k| k.starts_with("keep/")).unwrap();
    assert_eq!(s.pages, 1);
    drop(d);
    let (d, loaded) = open(&root, 1 << 20, "id");
    assert_eq!((loaded.pages, loaded.bytes), (1, 100));
    assert!(d.get(&key("drop/y"), 0).is_none());
    assert_eq!(d.footprint(), 4096);
}

#[test]
fn a_smaller_budget_evicts_down_to_it_at_load() {
    let tmp = TempDir::new("keep-budget");
    let root = saved(&tmp);
    let (d, loaded) = open(&root, 8192, "id");
    assert!(d.footprint() <= 8192, "{}", d.footprint());
    assert!(loaded.pages < 3);
    assert_eq!(loaded.bytes, d.used());
}

#[test]
fn a_tier_in_use_cannot_be_opened_again() {
    let tmp = TempDir::new("keep-lock");
    let root = tmp.path().join("t");
    let (d, _) = open(&root, 1 << 20, "id");
    let second = DiskTier::open_kept(&root, 1 << 20, PAGE, 1, "id");
    assert!(
        matches!(&second, Err(Error::Io(e)) if e.to_string().contains("in use")),
        "{:?}",
        second.err()
    );
    drop(d);
    assert!(DiskTier::open_kept(&root, 1 << 20, PAGE, 1, "id").is_ok());
}

#[test]
fn only_a_kept_tier_saves() {
    let tmp = TempDir::new("keep-plain");
    let d = DiskTier::open(&tmp.path().join("t"), 1 << 20, PAGE, 1).unwrap();
    assert!(matches!(d.save(&all), Err(Error::IllegalArgument(_))));
}

#[test]
fn slab_names_are_kept_only_in_their_canonical_spelling_and_count() {
    assert!(is_kept_slab("slab-0-0", &[1]));
    assert!(!is_kept_slab("slab-0-1", &[1]));
    assert!(!is_kept_slab("slab-1-0", &[1]));
    assert!(!is_kept_slab("slab-00-0", &[1]));
    assert!(!is_kept_slab("slab-0", &[1]));
    assert!(!is_kept_slab("slab-x-0", &[1]));
    assert!(!is_kept_slab("other", &[1]));
}

/// The saved index of [`saved`], rewritten by `edit` with its checksum
/// recomputed, and what loading it says.
fn load_edited(name: &str, edit: impl FnOnce(&mut Vec<u8>)) -> Loaded {
    let tmp = TempDir::new(name);
    let root = saved(&tmp);
    let mut bytes = std::fs::read(root.join(INDEX)).unwrap();
    bytes.truncate(bytes.len() - 4);
    edit(&mut bytes);
    let sum = crc32fast::hash(&bytes);
    bytes.extend_from_slice(&sum.to_le_bytes());
    std::fs::write(root.join(INDEX), &bytes).unwrap();
    let (_d, loaded) = open(&root, 1 << 20, "id");
    loaded
}

fn why(loaded: Loaded) -> String {
    assert_eq!(loaded.pages, 0);
    loaded.empty_because.expect("empty")
}

/// Offsets in the index [`saved`] writes: magic 8, version 4, identity
/// 4 + 2, page size 8, class count 4 and 2 classes of 4, hand 8.
const FILES_AT: usize = 8 + 4 + 6 + 8 + 4 + 8 + 8;

#[test]
fn an_index_that_does_not_read_or_hold_together_starts_the_tier_empty() {
    let w = why(load_edited("keep-magic", |b| b[0] = b'X'));
    assert!(w.contains("not an index"), "{w}");
    let w = why(load_edited("keep-version", |b| b[8] = 9));
    assert!(w.contains("version 9"), "{w}");
    let w = why(load_edited("keep-text", |b| {
        b[12..16].copy_from_slice(&(MAX_TEXT + 1).to_le_bytes())
    }));
    assert!(w.contains("a text of"), "{w}");
    let w = why(load_edited("keep-utf8", |b| b[16] = 0xff));
    assert!(w.contains("UTF-8"), "{w}");
    let w = why(load_edited("keep-cut", |b| b.truncate(FILES_AT + 2)));
    assert!(w.contains("cut short"), "{w}");
    let w = why(load_edited("keep-past", |b| b.push(0)));
    assert!(w.contains("runs past its ring"), "{w}");
    let w = why(load_edited("keep-id", |b| {
        b[FILES_AT + 4..FILES_AT + 8].copy_from_slice(&(NONE - 1).to_le_bytes())
    }));
    assert!(w.contains("past the ids"), "{w}");
    // Two files with one id.
    let w = why(load_edited("keep-dup", |b| {
        let first = u32::from_le_bytes(b[FILES_AT + 4..FILES_AT + 8].try_into().unwrap());
        // The second file follows the first's id (4), key length (4) and key (1).
        b[FILES_AT + 4 + 9..FILES_AT + 4 + 13].copy_from_slice(&first.to_le_bytes());
    }));
    assert!(w.contains("names a file twice"), "{w}");
}

#[test]
fn an_index_whose_slots_or_ring_do_not_hold_together_starts_the_tier_empty() {
    // The first class's slots follow the two files (each 4 + 4 + 1 bytes).
    const SLOTS_AT: usize = FILES_AT + 4 + 2 * 9;
    let slot = |i: usize| SLOTS_AT + 4 + i * 18;
    let w = why(load_edited("keep-nofile", |b| {
        b[slot(0)..slot(0) + 4].copy_from_slice(&77u32.to_le_bytes())
    }));
    assert!(w.contains("page of no file"), "{w}");
    let w = why(load_edited("keep-long", |b| {
        b[slot(0) + 8..slot(0) + 12].copy_from_slice(&5000u32.to_le_bytes())
    }));
    assert!(w.contains("longer than its slot"), "{w}");
    let w = why(load_edited("keep-twice", |b| {
        let (file, page) = (b[slot(0)..slot(0) + 8].to_vec(), slot(1));
        b[page..page + 8].copy_from_slice(&file);
    }));
    assert!(w.contains("page twice"), "{w}");
    let w = why(load_edited("keep-many", |b| {
        b[SLOTS_AT..SLOTS_AT + 4].copy_from_slice(&(INDEX_MASK + 1).to_le_bytes())
    }));
    assert!(w.contains("too many slots"), "{w}");
    // The ring is the last 3 slots (4 bytes each) before the checksum.
    let w = why(load_edited("keep-ring", |b| {
        let at = b.len() - 4;
        b[at..].copy_from_slice(&u32::MAX.to_le_bytes());
    }));
    assert!(w.contains("ring names a slot"), "{w}");
    let w = why(load_edited("keep-ring-count", |b| {
        let at = b.len() - 16;
        b[at..at + 4].copy_from_slice(&9u32.to_le_bytes());
    }));
    assert!(w.contains("ring does not hold"), "{w}");
}

#[test]
fn a_bad_checksum_or_trailing_bytes_start_the_tier_empty() {
    let tmp = TempDir::new("keep-sum");
    let root = saved(&tmp);
    let mut bytes = std::fs::read(root.join(INDEX)).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(root.join(INDEX), &bytes).unwrap();
    let (_d, loaded) = open(&root, 1 << 20, "id");
    assert!(why(loaded).contains("checksum"));

    let tmp = TempDir::new("keep-trailing");
    let root = saved(&tmp);
    let mut bytes = std::fs::read(root.join(INDEX)).unwrap();
    bytes.push(0);
    std::fs::write(root.join(INDEX), &bytes).unwrap();
    let (_d, loaded) = open(&root, 1 << 20, "id");
    assert!(why(loaded).contains("checksum"));

    // A page number damaged by one bit is refused by the checksum before
    // anything is sized from it.
    let tmp = TempDir::new("keep-page-bit");
    let root = saved(&tmp);
    let mut bytes = std::fs::read(root.join(INDEX)).unwrap();
    let page = FILES_AT + 4 + 2 * 9 + 4 + 4 + 3;
    bytes[page] ^= 0x80;
    std::fs::write(root.join(INDEX), &bytes).unwrap();
    let (_d, loaded) = open(&root, 1 << 20, "id");
    assert!(why(loaded).contains("checksum"));

    let tmp = TempDir::new("keep-short");
    let root = saved(&tmp);
    std::fs::write(root.join(INDEX), [1, 2]).unwrap();
    let (_d, loaded) = open(&root, 1 << 20, "id");
    assert!(why(loaded).contains("cut short"));
}

#[test]
fn an_index_longer_than_its_budget_could_write_is_not_read() {
    assert_eq!(max_index_bytes(0), 256 << 20);
    let tmp = TempDir::new("keep-huge");
    let root = saved(&tmp);
    let index = root.join(INDEX);
    std::fs::OpenOptions::new()
        .write(true)
        .open(&index)
        .unwrap()
        .set_len(max_index_bytes(1 << 20) + 1)
        .unwrap();
    let (_d, loaded) = open(&root, 1 << 20, "id");
    assert!(why(loaded).contains("more than a tier"));
}

#[test]
fn a_tier_saves_once_and_keep_key_may_use_the_tier() {
    let tmp = TempDir::new("keep-once");
    let root = tmp.path().join("t");
    let (d, _) = open(&root, 1 << 20, "id");
    d.put(&key("a"), 0, &[1; 100]);
    let s = d.save(&|k| d.contains(&key(k), 0)).unwrap();
    assert_eq!(s.pages, 1);
    assert!(matches!(d.save(&all), Err(Error::IllegalArgument(_))));
}

#[test]
fn a_plain_tier_does_not_empty_a_kept_one_in_use() {
    let tmp = TempDir::new("keep-plain-lock");
    let root = tmp.path().join("t");
    let (d, _) = open(&root, 1 << 20, "id");
    d.put(&key("a"), 0, &[1; 100]);
    assert!(DiskTier::open(&root, 1 << 20, PAGE, 1).is_err());
    assert_eq!(&d.get(&key("a"), 0).unwrap()[..], &[1; 100][..]);
    drop(d);
    assert!(DiskTier::open(&root, 1 << 20, PAGE, 1).is_ok());
}

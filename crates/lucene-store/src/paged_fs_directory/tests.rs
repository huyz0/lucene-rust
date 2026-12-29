#![cfg(test)]
// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use crate::data_output::DataOutput;
use lucene_util::test_support::TempDir;

fn write(dir: &dyn Directory, name: &str, bytes: &[u8]) {
    let mut out = dir.create_output(name).unwrap();
    out.write_bytes(bytes);
    out.close().unwrap();
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i.wrapping_mul(31) ^ (i >> 9)) as u8)
        .collect()
}

#[test]
fn reads_match_the_file() {
    let tmp = TempDir::new("paged-fs");
    let dir = PagedFsDirectory::open(tmp.path());
    // Not a whole number of pages, so the last page is short.
    for &len in &[0usize, 10, 4096, 64 << 10, (64 << 10) + 1, 1_000_003] {
        let name = format!("f{len}.dat");
        let bytes = pattern(len);
        write(&dir, &name, &bytes);
        let input = dir.open(&name).unwrap();
        assert_eq!(&input[..], &bytes[..], "len {len}");
        assert_eq!(dir.file_length(&name).unwrap(), len as u64);
        // Out-of-order touches fault pages in independently.
        if len > 0 {
            let mid = len / 2;
            assert_eq!(input[mid], bytes[mid]);
            assert_eq!(input[len - 1], bytes[len - 1]);
        }
    }
}

#[test]
fn will_need_and_prefetch_fill_ahead() {
    let tmp = TempDir::new("paged-fs-prefetch");
    let dir = PagedFsDirectory::open(tmp.path());
    let bytes = pattern(3 << 20);
    write(&dir, "big.dat", &bytes);
    let input = dir.open("big.dat").unwrap();
    input.will_need(1 << 20, 512 << 10).unwrap();
    crate::prefetch(&[&input[2 << 20..(2 << 20) + 100]]).unwrap();
    if dir.is_paged() {
        assert!(crate::is_prefetchable(&input));
        assert!(crate::is_resident(&input[1 << 20..(1 << 20) + 10]));
        assert!(!crate::is_resident(&input[(7 << 18)..(7 << 18) + 10]));
    }
    assert_eq!(&input[..], &bytes[..]);
}

#[test]
fn pinned_files_are_read_whole() {
    let tmp = TempDir::new("paged-fs-pinned");
    let dir = PagedFsDirectory::open(tmp.path());
    let bytes = pattern(1 << 20);
    write(&dir, "_0.tip", &bytes);
    let before = whole_file_bytes();
    let input = dir.open("_0.tip").unwrap();
    assert!(!crate::paged_input::is_paged(&input));
    assert_eq!(&input[..], &bytes[..]);
    let again = dir.open("_0.tip").unwrap();
    if dir.is_paged() {
        assert!(whole_file_bytes() >= before + (1 << 20));
        // A second open shares the bytes read at the first.
        assert_eq!(again.as_ptr(), input.as_ptr());
    } else {
        // Without a pager both opens delegate to MmapDirectory.
        assert!(matches!(input, crate::directory::Input::Mapped(_)));
        assert!(matches!(again, crate::directory::Input::Mapped(_)));
        assert_eq!(&again[..], &bytes[..]);
    }
}

/// A plain file's read failure is recorded under its full path, where
/// a call on its shard looks for it.
#[test]
fn an_unreadable_page_is_recorded_under_the_shard() {
    if crate::paged_input::Pager::global().is_none() {
        return;
    }
    let tmp = TempDir::new("paged-fs-unreadable");
    let root = tmp.path().to_string_lossy().to_string();
    let dir = PagedFsDirectory::open(tmp.path());
    write(&dir, "_0.doc", &pattern(4 << 20));
    let input = dir.open("_0.doc").unwrap();
    let since = crate::read_failures::epoch();
    // Cut the file under the open input: its last pages cannot be read.
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(tmp.path().join("_0.doc"))
        .unwrap();
    f.set_len(1 << 20).unwrap();
    crate::read_failures::set_checked(true);
    assert_eq!(input[3 << 20], 0);
    crate::read_failures::set_checked(false);
    let recorded = crate::read_failures::failure_under(&root, since).expect("recorded");
    assert!(recorded.contains("_0.doc"), "{recorded}");
}

#[test]
fn opens_of_one_file_share_its_pages() {
    if crate::paged_input::Pager::global().is_none() {
        return;
    }
    let tmp = TempDir::new("paged-fs-shared");
    let dir = PagedFsDirectory::open(tmp.path());
    let bytes = pattern(4 << 20);
    write(&dir, "_0.doc", &bytes);
    let a = dir.open("_0.doc").unwrap();
    let b = PagedFsDirectory::open(tmp.path()).open("_0.doc").unwrap();
    assert_eq!(a.as_ptr(), b.as_ptr());
    assert_eq!(b[3 << 20], bytes[3 << 20]);
    assert_eq!(a[3 << 20], bytes[3 << 20]);
    drop((a, b));
    // A file rewritten under the same name is a new file.
    let other = pattern(5 << 20);
    dir.delete_file("_0.doc").unwrap();
    write(&dir, "_0.doc", &other);
    let c = dir.open("_0.doc").unwrap();
    assert_eq!(&c[..], &other[..]);
}

#[test]
fn a_file_too_large_to_stay_resident_gets_a_page_from_its_advice() {
    use crate::read_advice::ReadAdvice;
    assert_eq!(super::small_page("xyz", ReadAdvice::Random), 16 << 10);
    assert_eq!(super::small_page("xyz", ReadAdvice::Normal), 16 << 10);
    assert_eq!(super::small_page("xyz", ReadAdvice::Auto), 16 << 10);
    assert_eq!(super::small_page("xyz", ReadAdvice::WillNeed), 16 << 10);
    // Vector data stays small when no advice says so.
    assert_eq!(super::small_page("vec", ReadAdvice::Normal), 4 << 10);
    // A scan keeps the large page: the caller takes the smaller of this and
    // the configured page.
    assert_eq!(super::small_page("doc", ReadAdvice::Sequential), usize::MAX);
    // The graph and quantized codes are advised random but keep 16 KiB.
    let c = PagedFsConfig::default();
    assert_eq!(c.page_size_for("_0_X_0.vex", 60 << 20, 100 << 20), 16 << 10);
    assert_eq!(c.page_size_for("_0_X_0.vec", 60 << 20, 100 << 20), 4 << 10);
}

#[test]
fn adaptive_pages_and_pins_follow_the_budget() {
    let c = PagedFsConfig::default();
    let budget = 100 << 20;
    // Fits: the default page; too large to stay resident: small pages.
    assert_eq!(c.page_size_for("_0.doc", 10 << 20, budget), c.page_size);
    assert_eq!(c.page_size_for("_0.doc", 60 << 20, budget), 16 << 10);
    assert_eq!(c.page_size_for("_0_X_0.vec", 60 << 20, budget), 4 << 10);
    // Search structures are pinned while small against the budget.
    assert!(c.pins("_0_X_0.vex", 12 << 20, budget));
    assert!(!c.pins("_0_X_0.vex", 13 << 20, budget));
    assert!(c.pins("_0.tip", 1 << 30, budget));
    assert!(!c.pins("_0.doc", 1, budget));
    // Explicit settings win; without `adaptive` sizes are fixed.
    let explicit = PagedFsConfig {
        page_sizes: vec![("vec".into(), 32 << 10)],
        ..PagedFsConfig::default()
    };
    assert_eq!(explicit.page_size_for("_0.vec", 1 << 30, budget), 32 << 10);
    let fixed = PagedFsConfig {
        adaptive: false,
        ..PagedFsConfig::default()
    };
    assert_eq!(
        fixed.page_size_for("_0.vec", 1 << 30, budget),
        fixed.page_size
    );
    assert!(!fixed.pins("_0.vex", 1, budget));
}

#[test]
fn vectors_only_maps_the_other_files() {
    let tmp = TempDir::new("paged-fs-vectors-only");
    let dir = PagedFsDirectory::with_config(tmp.path(), PagedFsConfig::vectors_only());
    let bytes = pattern(1 << 20);
    write(&dir, "_0.doc", &bytes);
    write(&dir, "_0_X_0.vec", &bytes);
    let doc = dir.open("_0.doc").unwrap();
    let vec = dir.open("_0_X_0.vec").unwrap();
    assert!(matches!(doc, Input::Mapped(_)));
    if dir.is_paged() {
        assert!(crate::is_prefetchable(&vec));
        assert!(!crate::is_prefetchable(&doc));
    }
    assert_eq!(&doc[..], &bytes[..]);
    assert_eq!(&vec[..], &bytes[..]);
}

#[test]
fn buffered_reads_match_too() {
    let tmp = TempDir::new("paged-fs-buffered");
    let dir = PagedFsDirectory::with_config(
        tmp.path(),
        PagedFsConfig {
            direct_io: false,
            page_size: 16 << 10,
            ..PagedFsConfig::default()
        },
    );
    let bytes = pattern(777_777);
    write(&dir, "b.dat", &bytes);
    assert_eq!(&dir.open("b.dat").unwrap()[..], &bytes[..]);
    assert_eq!(dir.read_at("b.dat", 1000, 50).unwrap(), &bytes[1000..1050]);
}

#[test]
fn aligned_files_get_whole_blocks_per_page() {
    if crate::paged_input::Pager::global().is_none() {
        return;
    }
    let tmp = TempDir::new("paged-fs-aligned");
    let dir = PagedFsDirectory::with_config(
        tmp.path(),
        PagedFsConfig {
            page_size: 4 << 10,
            adaptive: false,
            ..PagedFsConfig::default()
        },
    );
    let bytes = pattern(1 << 20);
    write(&dir, "_0.fdt", &bytes);
    let input = dir.open_aligned("_0.fdt", 16 << 10).unwrap();
    assert_eq!(&input[..], &bytes[..]);
    assert!(dir.open_aligned("_0.fdt", 12 << 10).is_err());
}

#[test]
fn open_file_survives_delete() {
    let tmp = TempDir::new("paged-fs-delete");
    let dir = PagedFsDirectory::open(tmp.path());
    let bytes = pattern(1 << 20);
    write(&dir, "d.dat", &bytes);
    let input = dir.open("d.dat").unwrap();
    dir.delete_file("d.dat").unwrap();
    assert_eq!(&input[..], &bytes[..]);
}

/// A test encoding: a 37-byte header (so units start unaligned), then
/// units of `UNIT` bytes XOR 0x5A followed by a 4-byte sum of them.
const UNIT: usize = 4096;
const HEADER: usize = 37;

fn sum(index: u64, plain: &[u8]) -> u32 {
    plain.iter().fold(index as u32, |a, &b| {
        a.wrapping_mul(31).wrapping_add(u32::from(b))
    })
}

fn encode(plain: &[u8]) -> Vec<u8> {
    let mut out = vec![7u8; HEADER];
    for (i, unit) in plain.chunks(UNIT).enumerate() {
        out.extend(unit.iter().map(|b| b ^ 0x5A));
        out.extend_from_slice(&sum(i as u64, unit).to_le_bytes());
    }
    out
}

struct SumCodec {
    plain_len: u64,
}

impl crate::page_cache::PageCodec for SumCodec {
    fn layout(&self) -> crate::page_cache::UnitLayout {
        crate::page_cache::UnitLayout {
            origin: HEADER as u64,
            stored_unit: UNIT as u64 + 4,
            plain_unit: UNIT as u64,
            plain_len: self.plain_len,
        }
    }

    fn decode(&self, first_unit: u64, stored: &[u8], out: &mut [u8]) -> Result<()> {
        let mut at = 0;
        for (i, unit) in stored.chunks(UNIT + 4).enumerate() {
            let n = unit.len() - 4;
            let plain = &mut out[at..at + n];
            for (o, b) in plain.iter_mut().zip(&unit[..n]) {
                *o = b ^ 0x5A;
            }
            let want = u32::from_le_bytes(unit[n..].try_into().unwrap());
            if sum(first_unit + i as u64, plain) != want {
                return Err(crate::error::Error::Corrupted(format!(
                    "unit {} failed its check",
                    first_unit + i as u64
                )));
            }
            at += n;
        }
        assert_eq!(at, out.len(), "the stored units decode to exactly `out`");
        Ok(())
    }
}

struct SumDecoder;

impl PageDecoder for SumDecoder {
    fn identity(&self) -> Option<std::borrow::Cow<'static, str>> {
        Some("sum".into())
    }

    fn codec(
        &self,
        name: &str,
        stored_len: u64,
        dir: &dyn Directory,
    ) -> Result<std::sync::Arc<dyn crate::page_cache::PageCodec>> {
        assert_eq!(dir.read_at(name, 0, HEADER)?, vec![7u8; HEADER]);
        let body = stored_len - HEADER as u64;
        let units = body.div_ceil(UNIT as u64 + 4);
        Ok(std::sync::Arc::new(SumCodec {
            plain_len: body - 4 * units,
        }))
    }
}

fn decoded_dir(tmp: &TempDir, page: usize, pinned: bool) -> PagedFsDirectory {
    PagedFsDirectory::with_config(
        tmp.path(),
        PagedFsConfig {
            page_size: page,
            adaptive: false,
            pinned_extensions: if pinned {
                vec!["fdt".into()]
            } else {
                Vec::new()
            },
            ..PagedFsConfig::default()
        },
    )
}

/// The bytes read at open for the decoder's header hold the first
/// page: it is installed then, not read again. A first page that does
/// not decode is left to the pager, whose reads of it fail.
#[test]
fn a_decoded_open_installs_the_first_page_it_read() {
    if crate::paged_input::Pager::global().is_none() {
        return;
    }
    let tmp = TempDir::new("paged-fs-decoded-head");
    let dir = decoded_dir(&tmp, UNIT, false);
    let plain = pattern(40 * UNIT);
    write(&dir, "_h.fdt", &encode(&plain));
    let input = dir.open_decoded("_h.fdt", &SumDecoder).unwrap().unwrap();
    assert!(crate::is_resident(&input[..1]));
    assert!(!crate::is_resident(&input[20 * UNIT..20 * UNIT + 1]));
    assert!(input[..] == plain[..]);
    let mut raw = encode(&plain);
    raw[HEADER + 100] ^= 1;
    write(&dir, "_b.fdt", &raw);
    let bad = dir.open_decoded("_b.fdt", &SumDecoder).unwrap().unwrap();
    assert!(!crate::is_resident(&bad[..1]));
    assert!(bad.will_need(0, 1).is_err());
}

/// Decoded files read back through the pager at every tail length and
/// with pages of several units, pinned files read whole, and the
/// stored bytes are never what a reader sees.
#[test]
fn decoded_files_read_back_page_by_page() {
    if crate::paged_input::Pager::global().is_none() {
        return;
    }
    let tmp = TempDir::new("paged-fs-decoded");
    for (page, pinned) in [(UNIT, false), (3 * UNIT, false), (UNIT, true)] {
        let dir = decoded_dir(&tmp, page, pinned);
        for len in [0usize, 1, UNIT - 1, UNIT, UNIT + 1, 10 * UNIT + 5, 300_000] {
            let plain = pattern(len);
            let name = format!("_{len}_{page}_{pinned}.fdt");
            write(&dir, &name, &encode(&plain));
            let input = dir.open_decoded(&name, &SumDecoder).unwrap().unwrap();
            assert_eq!(input.len(), len);
            // Out of order first, then all of it.
            for at in (0..len).step_by(UNIT * 2 + 7).rev() {
                assert_eq!(input[at], plain[at], "{name}[{at}]");
            }
            assert!(input[..] == plain[..], "{name}");
            input.will_need(0, len).unwrap();
        }
    }
    // Where units are not whole OS pages the caller decodes instead.
    struct Odd;
    impl PageDecoder for Odd {
        fn codec(
            &self,
            _: &str,
            _: u64,
            _: &dyn Directory,
        ) -> Result<std::sync::Arc<dyn crate::page_cache::PageCodec>> {
            struct C;
            impl crate::page_cache::PageCodec for C {
                fn layout(&self) -> crate::page_cache::UnitLayout {
                    crate::page_cache::UnitLayout {
                        origin: 0,
                        stored_unit: 100,
                        plain_unit: 100,
                        plain_len: 1000,
                    }
                }
                fn decode(&self, _: u64, _: &[u8], _: &mut [u8]) -> Result<()> {
                    unreachable!()
                }
            }
            Ok(std::sync::Arc::new(C))
        }
    }
    let dir = decoded_dir(&tmp, UNIT, false);
    write(&dir, "odd.fdt", &[0u8; 1000]);
    assert!(dir.open_decoded("odd.fdt", &Odd).is_none());
}

/// A unit that fails its check fails announced reads with an error and
/// reads as zeros otherwise, recorded under the file's path until the
/// input is dropped; the process carries on. Truncation is reported the
/// same way.
#[test]
fn a_bad_unit_fails_reads_with_an_error_not_an_abort() {
    // A closed file's record goes once the pager's last hold on it
    // (a read in flight) ends.
    let cleared = |root: &str| {
        (0..200).any(|_| {
            let gone =
                crate::read_failures::failure_under(root, crate::read_failures::epoch()).is_none();
            if !gone {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            gone
        })
    };
    if crate::paged_input::Pager::global().is_none() {
        return;
    }
    let tmp = TempDir::new("paged-fs-decoded-bad");
    let root = tmp.path().to_string_lossy().to_string();
    let dir = decoded_dir(&tmp, UNIT, false);
    let plain = pattern(20 * UNIT);
    write(&dir, "_1.fdt", &encode(&plain));
    let input = dir.open_decoded("_1.fdt", &SumDecoder).unwrap().unwrap();
    assert_eq!(input[3 * UNIT], plain[3 * UNIT]);
    assert_eq!(
        crate::read_failures::failure_under(&root, crate::read_failures::epoch()),
        None
    );
    // Corrupt unit 7 on disk under the open input.
    let path = tmp.path().join("_1.fdt");
    let mut raw = std::fs::read(&path).unwrap();
    raw[HEADER + 7 * (UNIT + 4) + 100] ^= 1;
    std::fs::write(&path, &raw).unwrap();
    assert_eq!(&input[7 * UNIT..7 * UNIT + 16], &[0u8; 16]);
    let recorded = crate::read_failures::failure_under(&root, crate::read_failures::epoch())
        .expect("recorded");
    assert!(recorded.contains("unit 7 failed its check"), "{recorded}");
    let err = input.will_need(0, 1).unwrap_err();
    assert!(matches!(err, crate::error::Error::Corrupted(_)), "{err}");
    assert!(crate::prefetch(&[&input[..1]]).is_err());
    // Other pages still read.
    assert_eq!(input[12 * UNIT + 9], plain[12 * UNIT + 9]);
    drop(input);
    assert!(cleared(&root));

    // A unit corrupt at open time fails a pinned (whole) read.
    let pinned = decoded_dir(&tmp, UNIT, true);
    assert!(matches!(
        pinned.open_decoded("_1.fdt", &SumDecoder).unwrap(),
        Err(crate::error::Error::Corrupted(_))
    ));
    // A file truncated under an open input: its missing units fail too.
    std::fs::write(&path, encode(&plain)).unwrap();
    let input = dir.open_decoded("_1.fdt", &SumDecoder).unwrap().unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_len((HEADER + 15 * (UNIT + 4)) as u64).unwrap();
    assert!(input.will_need(17 * UNIT, 1).is_err());
    assert_eq!(input[18 * UNIT], 0);
    assert!(crate::read_failures::failure_under(&root, crate::read_failures::epoch()).is_some());
    drop(input);
    assert!(cleared(&root));
}

/// A container of three members: filler, a vector file starting on a page,
/// and a vector file starting off one.
fn container(dir: &dyn Directory) -> (Vec<u8>, u64, u64) {
    let vectors = pattern(300 << 10);
    let mut bytes = pattern(5000);
    bytes.resize(8192, 0);
    let vec_at = bytes.len() as u64;
    bytes.extend_from_slice(&vectors);
    write(dir, "_0.cfs", &bytes);
    (vectors, vec_at, vectors_len())
}

fn vectors_len() -> u64 {
    300 << 10
}

#[test]
fn a_vector_member_is_read_as_a_file_of_its_own() {
    let tmp = TempDir::new("paged-fs-member");
    let dir = PagedFsDirectory::with_config(tmp.path(), PagedFsConfig::vectors_only());
    let (vectors, at, len) = container(&dir);
    let whole = dir.open("_0.cfs").unwrap();
    // The archive itself is mapped under `vectors_only`; its vector member
    // is paged on its own, with the bytes the archive holds there.
    assert!(matches!(whole, Input::Mapped(_)));
    let member = dir.open_member("_0.cfs", at, len, "_0_X_0.vec").unwrap();
    if dir.is_paged() {
        let member = member.expect("a vector member is paged");
        assert!(crate::is_prefetchable(&member));
        assert_eq!(member.len() as u64, len);
        assert_eq!(&member[..], &vectors[..]);
        // The same member opened again shares its pages.
        let again = dir
            .open_member("_0.cfs", at, len, "_0_X_1.vec")
            .unwrap()
            .unwrap();
        assert_eq!(&again[10..20], &vectors[10..20]);
    } else {
        assert!(member.is_none());
    }
    // Not a vector file, not on a page, or not inside the container: the
    // caller slices the archive (or, inside it, is refused).
    assert!(dir
        .open_member("_0.cfs", at, len, "_0.fdt")
        .unwrap()
        .is_none());
    assert!(dir
        .open_member("_0.cfs", at + 1, len - 1, "_0_X_0.vec")
        .unwrap()
        .is_none());
    assert!(dir
        .open_member("_0.cfs", at, 0, "_0_X_0.vec")
        .unwrap()
        .is_none());
    if dir.is_paged() {
        assert!(dir
            .open_member("_0.cfs", at, len + 4096, "_0_X_0.vec")
            .is_err());
    }
}

#[test]
fn a_member_gets_the_page_size_and_residency_of_its_kind() {
    let tmp = TempDir::new("paged-fs-member-kind");
    let dir = PagedFsDirectory::open(tmp.path());
    let (vectors, at, len) = container(&dir);
    if !dir.is_paged() {
        return;
    }
    // A graph member small against the budget is read whole, as a loose
    // `.vex` is; the same bytes as a `.vec` are demand paged.
    let budget = crate::paged_input::Pager::global().unwrap().budget();
    assert!(dir.config.pins("_0.vex", len, budget) || len > budget / 8);
    let vec = dir
        .open_member("_0.cfs", at, len, "_0_X_0.vec")
        .unwrap()
        .unwrap();
    assert_eq!(&vec[..], &vectors[..]);
    let vex = dir
        .open_member("_0.cfs", at, len, "_0_X_0.vex")
        .unwrap()
        .unwrap();
    assert_eq!(&vex[..], &vectors[..]);
}

/// The local reader must preserve compound member boundaries even when
/// adjacent and scattered pages are batched by different I/O threads.
#[cfg(target_os = "linux")]
#[test]
fn local_reader_bounds_plain_pages_to_the_member() {
    use crate::paged_input::PageFiller;

    let tmp = TempDir::new("local-member-pages");
    let path = tmp.path().join("_0.cfs");
    let contents = pattern(6 * UNIT + 37);
    std::fs::write(&path, &contents).unwrap();
    let member = &contents[UNIT..];

    for direct in [false, true] {
        let mut file = local::LocalFile::open(&path, direct).unwrap();
        assert!(file.view(1, UNIT as u64).is_err());
        assert!(file.view(UNIT as u64, contents.len() as u64).is_err());
        file.view(UNIT as u64, member.len() as u64).unwrap();
        file.set_page(UNIT);
        assert_eq!(file.read_whole().unwrap(), member);

        let pages = file.fill(&[0, 1, 3, 5]).unwrap();
        let expected = [
            &member[..UNIT],
            &member[UNIT..2 * UNIT],
            &member[3 * UNIT..4 * UNIT],
            &member[5 * UNIT..],
        ];
        assert_eq!(
            pages.iter().map(AsRef::as_ref).collect::<Vec<&[u8]>>(),
            expected
        );
        assert!(file
            .fill(&[6])
            .unwrap_err()
            .to_string()
            .contains("past the end"));
    }
}

/// Opening a decoded file reuses the stored header and any full first page.
/// Pages that were not read at open still decode at the correct unit offset.
#[cfg(target_os = "linux")]
#[test]
fn local_reader_decodes_the_opening_bytes_and_later_pages() {
    use crate::paged_input::PageFiller;

    let tmp = TempDir::new("local-decoded-pages");
    let dir = PagedFsDirectory::open(tmp.path());
    let name = "_0.fdt";
    let path = tmp.path().join(name);
    let plain = pattern(8 * UNIT + 17);
    let stored = encode(&plain);
    std::fs::write(&path, &stored).unwrap();

    let mut file = local::LocalFile::open(&path, true).unwrap();
    let head = file.read_head(HEADER + 2 * (UNIT + 4)).unwrap();
    let codec = local::with_stash(name, &head, || {
        assert_eq!(local::stashed(name, 0, HEADER).unwrap(), stored[..HEADER]);
        assert!(local::stashed("_1.fdt", 0, HEADER).is_none());
        let tail = stored.len() - 4;
        assert!(local::stashed(name, tail as u64, 4).is_none());
        assert_eq!(dir.read_at(name, tail as u64, 4).unwrap(), stored[tail..]);
        SumDecoder.codec(name, stored.len() as u64, &dir).unwrap()
    });
    assert!(local::stashed(name, 0, HEADER).is_none());
    let layout = codec.layout();
    file.set_page(2 * UNIT);
    file.set_decode(codec, layout, 2);

    assert_eq!(
        file.decode_first_page(&head).unwrap().unwrap(),
        plain[..2 * UNIT]
    );
    assert!(file.decode_head(&head, plain.len()).unwrap().is_none());
    let full_head = file.read_head(stored.len() + 10).unwrap();
    assert_eq!(
        file.decode_head(&full_head, plain.len()).unwrap().unwrap(),
        plain
    );
    assert_eq!(file.read_whole_decoded(plain.len()).unwrap(), plain);
    let pages = file.fill(&[1, 4]).unwrap();
    assert_eq!(pages[0].as_ref(), &plain[2 * UNIT..4 * UNIT]);
    assert_eq!(pages[1].as_ref(), &plain[8 * UNIT..]);
}

/// A failed checksum or a truncated unit must surface as a decode error,
/// including on the reads done before the pager is registered.
#[cfg(target_os = "linux")]
#[test]
fn local_reader_reports_a_bad_decoded_unit_at_open() {
    use std::sync::Arc;

    let tmp = TempDir::new("local-decoded-error");
    let path = tmp.path().join("_0.fdt");
    let plain = pattern(3 * UNIT + 13);
    let mut stored = encode(&plain);
    stored[HEADER + 27] ^= 1;
    std::fs::write(&path, &stored).unwrap();

    let mut file = local::LocalFile::open(&path, false).unwrap();
    let codec: Arc<dyn crate::page_cache::PageCodec> = Arc::new(SumCodec {
        plain_len: plain.len() as u64,
    });
    let layout = codec.layout();
    file.set_decode(codec, layout, 1);

    let head = file.read_head(stored.len()).unwrap();
    assert!(file.decode_first_page(&head).unwrap().is_none());
    for err in [
        file.decode_head(&head, plain.len()).unwrap_err(),
        file.read_whole_decoded(plain.len()).unwrap_err(),
    ] {
        assert!(matches!(err, crate::Error::Corrupted(_)));
        assert!(err.to_string().contains("unit 0 failed its check"));
    }

    // Truncate under the open descriptor, after restoring the first unit.
    let good = encode(&plain);
    std::fs::write(&path, &good[..HEADER + UNIT + 4]).unwrap();
    let err = file.read_whole_decoded(plain.len()).unwrap_err();
    assert!(matches!(err, crate::Error::Corrupted(_)));
    assert!(err.to_string().contains("short read"));
}

/// Completion of a scattered background read reports a failed run even
/// when another run already delivered valid pages.
#[cfg(target_os = "linux")]
#[test]
fn local_background_reads_report_each_batch() {
    use crate::paged_input::{PageFiller, PageSink};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::Duration;

    let tmp = TempDir::new("local-background-pages");
    let path = tmp.path().join("_0.doc");
    let contents = pattern(4 * UNIT + 37);
    std::fs::write(&path, &contents).unwrap();
    let file = local::LocalFile::open(&path, false).unwrap();
    for last in [4, 5] {
        let received = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&received);
        let sink: PageSink = Arc::new(move |page, bytes| {
            into.lock().unwrap().push((page, bytes.to_vec()));
        });
        let (tx, rx) = mpsc::channel();
        assert!(file.fill_background(
            vec![0, 1, last],
            sink,
            Box::new(move |result| tx.send(result).unwrap())
        ));
        let result = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let mut received = received.lock().unwrap();
        received.sort_unstable_by_key(|&(page, _)| page);
        assert_eq!(received[0], (0, contents[..UNIT].to_vec()));
        assert_eq!(received[1], (1, contents[UNIT..2 * UNIT].to_vec()));
        if last == 4 {
            result.unwrap();
            assert_eq!(received[2], (4, contents[4 * UNIT..].to_vec()));
        } else {
            assert!(result.unwrap_err().to_string().contains("past the end"));
            assert_eq!(received.len(), 2);
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn shared_whole_inputs_keep_the_same_view_alive() {
    let tmp = TempDir::new("local-shared-whole");
    let path = tmp.path().join("_0.cfs");
    let contents = pattern(3 * UNIT);
    std::fs::write(&path, &contents).unwrap();

    let mut file = local::LocalFile::open(&path, false).unwrap();
    file.view(UNIT as u64, UNIT as u64).unwrap();
    let member = shared::Key::of(&file, &path, UNIT, shared::View::Stored, true).unwrap();
    let decoded = shared::Key::of(&file, &path, UNIT, shared::View::Decoded(None), true).unwrap();
    assert!(shared::reuse(&member).is_none());
    let input = shared::share_whole(member.clone(), file.read_whole().unwrap());
    let reopened = shared::reuse(&member).unwrap();
    let concurrent = shared::share_whole(member.clone(), file.read_whole().unwrap());
    assert_eq!(&input[..], &contents[UNIT..2 * UNIT]);
    assert_eq!(reopened.as_ptr(), input.as_ptr());
    assert_eq!(concurrent.as_ptr(), input.as_ptr());
    assert!(shared::reuse(&decoded).is_none());
    drop((input, reopened, concurrent));
    assert!(shared::reuse(&member).is_none());
}

#[test]
fn filesystem_operations_remain_available_through_the_paged_directory() {
    use crate::index_output::IndexOutput;

    let tmp = TempDir::new("paged-fs-directory-operations");
    let dir = PagedFsDirectory::open(tmp.path());
    let mut out = dir.create_output_with_estimate("_0.tip", Some(3)).unwrap();
    out.write_bytes(b"tip");
    out.close().unwrap();
    let mut out = dir
        .create_temp_output_with_estimate("segment", "meta", Some(4))
        .unwrap();
    let temp_name = out.name().to_string();
    out.write_bytes(b"meta");
    out.close().unwrap();

    dir.sync(&dir.list_all().unwrap()).unwrap();
    dir.rename(&temp_name, "_0.si").unwrap();
    dir.sync_meta_data().unwrap();
    assert_eq!(&dir.open_aligned("_0.tip", UNIT).unwrap()[..], b"tip");
    assert_eq!(dir.read_at("_0.si", 1, 10).unwrap(), b"eta");
    assert_eq!(dir.fs_directory_path(), Some(tmp.path()));
    let lock = dir.obtain_lock("write.lock").unwrap();
    assert!(dir.obtain_lock("write.lock").is_err());
    drop(lock);
    assert!(dir.obtain_lock("write.lock").is_ok());

    dir.delete_file("_0.si").unwrap();
    assert!(dir.open("_0.si").is_err());
    assert!(dir.pending_deletions().unwrap().is_empty());
}

#[test]
fn mapped_files_keep_their_read_policy_through_directory_wrappers() {
    use crate::index_output::IndexOutput;
    let tmp = TempDir::new("paged-fs-wrapped");
    let config = PagedFsConfig {
        mapped_extensions: vec!["vec".into()],
        ..Default::default()
    };
    let dir = std::sync::Arc::new(PagedFsDirectory::with_config(tmp.path(), config));
    assert_eq!(dir.config().mapped_extensions, ["vec"]);
    assert!(format!("{dir:?}").contains(&tmp.path().display().to_string()));
    let mut out = dir.create_temp_output("staging", "vectors").unwrap();
    let name = out.name().to_owned();
    out.write_bytes(b"123456");
    out.close().unwrap();
    dir.rename(&name, "_0.vec").unwrap();
    let wrapped = crate::directory::EstimatedWrites::new(&dir, 6);
    let reader: &dyn Directory = &dir;
    assert!(!reader.disable_virus_checker());
    assert!(!reader.supports_deferred_local());
    assert!(reader.defer_local("_0.vec", Some(1..3)).unwrap().is_none());
    assert!(reader
        .open_member("_0.vec", 1, 2, "data")
        .unwrap()
        .is_none());
    assert_eq!(&*wrapped.open_aligned("_0.vec", 4096).unwrap(), b"123456");
    assert!(wrapped.open_aligned("_0.vec", 3).is_err());
    assert_eq!(wrapped.read_at("_0.vec", 3, 10).unwrap(), b"456");
    assert!(wrapped.read_at("_0.vec", 6, 1).unwrap().is_empty());
}

#[test]
fn estimated_writes_keep_the_delegates_decoded_read_path() {
    let tmp = TempDir::new("paged-fs-encoded-wrapped");
    let dir = std::sync::Arc::new(decoded_dir(&tmp, UNIT, false));
    let wrapped = crate::directory::EstimatedWrites::new(&dir, 128);
    let plain = pattern(2 * UNIT + 7);
    write(&wrapped, "_x.fdt", &encode(&plain));
    wrapped
        .prefetch_files_decoded(&["_x.fdt".into()], &SumDecoder)
        .unwrap();
    let decoded = wrapped.open_decoded("_x.fdt", &SumDecoder);
    if dir.is_paged() {
        assert_eq!(&*decoded.unwrap().unwrap(), &plain);
    } else {
        assert!(decoded.is_none());
        assert_eq!(&*wrapped.open("_x.fdt").unwrap(), &encode(&plain));
    }
}

/// Two decoders of one file do not read each other's bytes, whether the file
/// is read whole or by page, and one without an identity shares nothing.
#[test]
fn a_file_open_through_one_decoder_is_not_shared_with_another() {
    if crate::paged_input::Pager::global().is_none() {
        return;
    }
    struct Add(u8, bool);
    struct Adding(u8, u64);
    impl crate::page_cache::PageCodec for Adding {
        fn layout(&self) -> crate::page_cache::UnitLayout {
            crate::page_cache::UnitLayout {
                origin: 0,
                stored_unit: UNIT as u64,
                plain_unit: UNIT as u64,
                plain_len: self.1,
            }
        }
        fn decode(&self, _: u64, stored: &[u8], out: &mut [u8]) -> Result<()> {
            for (o, s) in out.iter_mut().zip(stored) {
                *o = s.wrapping_add(self.0);
            }
            Ok(())
        }
    }
    impl PageDecoder for Add {
        fn identity(&self) -> Option<std::borrow::Cow<'static, str>> {
            self.1.then(|| format!("add {}", self.0).into())
        }
        fn codec(
            &self,
            _: &str,
            stored_len: u64,
            _: &dyn Directory,
        ) -> Result<std::sync::Arc<dyn crate::page_cache::PageCodec>> {
            Ok(std::sync::Arc::new(Adding(self.0, stored_len)))
        }
    }
    let tmp = TempDir::new("paged-fs-decoders");
    let dir = decoded_dir(&tmp, UNIT, false);
    for (name, len) in [("_0.fdt", UNIT), ("_1.fdt", 8 * UNIT)] {
        write(&dir, name, &vec![1u8; len]);
        for named in [false, true] {
            let one = dir.open_decoded(name, &Add(1, named)).unwrap().unwrap();
            let two = dir.open_decoded(name, &Add(2, named)).unwrap().unwrap();
            assert!(one.iter().all(|&b| b == 2), "{name} named {named}");
            assert!(two.iter().all(|&b| b == 3), "{name} named {named}");
        }
    }
}

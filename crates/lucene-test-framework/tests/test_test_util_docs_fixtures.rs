//! Differential test against `fixtures/src/testframework/GenTestFrameworkTestUtilDocs.java`:
//! [`docs`] asks the terms enum for the postings features Lucene 10.5.0's
//! `TestUtil.docs` does for 200 seeds and three caller flags, drawing as
//! much; [`string_to_char_sequence`] draws its one `nextInt(5)`; and
//! [`bytes_ref_to_string`] prints valid UTF-8 as Java does.
//!
//! Regenerate with `scripts/gen-test-framework-fixtures.sh --only TestFrameworkTestUtilDocs`.

use std::fs;
use std::path::PathBuf;

use lucene_codecs::blocktree::SeekStatus;
use lucene_index::document::{Document, Store, TextField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::reader::{LeafReader, PostingsEnum, PostingsFlags, TermsEnum, NO_MORE_DOCS};
use lucene_store::ByteBuffersDirectory;
use lucene_test_framework::util::test_util::{bytes_ref_to_string, docs, string_to_char_sequence};
use lucene_util::java_random::JavaRandom;

/// Forward to the actual index, as the generator's FilterTermsEnum does.
struct Recording<'a> {
    inner: Box<dyn TermsEnum + 'a>,
    asked: Option<PostingsFlags>,
}

impl TermsEnum for Recording<'_> {
    fn next(&mut self) -> lucene_search::Result<Option<&[u8]>> {
        self.inner.next()
    }
    fn term(&self) -> Option<&[u8]> {
        self.inner.term()
    }
    fn try_seek_ceil(&mut self, target: &[u8]) -> lucene_search::Result<SeekStatus> {
        self.inner.try_seek_ceil(target)
    }
    fn doc_freq(&mut self) -> lucene_search::Result<i32> {
        self.inner.doc_freq()
    }
    fn total_term_freq(&mut self) -> lucene_search::Result<i64> {
        self.inner.total_term_freq()
    }
    fn postings(&mut self, flags: PostingsFlags) -> lucene_search::Result<Box<dyn PostingsEnum>> {
        assert!(
            self.asked.replace(flags).is_none(),
            "multiple requests for one draw"
        );
        self.inner.postings(flags)
    }
}

fn flags(name: &str) -> PostingsFlags {
    match name {
        "None" => PostingsFlags::None,
        "Freqs" => PostingsFlags::Freqs,
        "All" => PostingsFlags::All,
        other => panic!("caller flags {other}"),
    }
}

fn unhex(s: &str) -> Vec<u8> {
    let s = s.strip_prefix('-').unwrap();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn test_util_helpers_match_lucene() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/testframework/data/test_util_docs.txt");
    let fixture = fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let dir = ByteBuffersDirectory::new();
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    let mut doc = Document::new();
    doc.add(TextField::new("f", "a b", Store::No));
    writer.add_fields_document(&doc).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let terms = reader.segment_readers()[0].terms("f").unwrap().unwrap();
    let mut rec = Recording {
        inner: terms.iterator().unwrap(),
        asked: None,
    };
    assert_eq!(rec.next().unwrap(), Some(b"a".as_slice()));
    let mut counts = [0; 3];
    for line in fixture.lines() {
        let (kind, rest) = line.split_once(' ').unwrap();
        match kind {
            "docs" => {
                let parts: Vec<&str> = rest.split(' ').collect();
                let seed: i64 = parts[0].parse().unwrap();
                let mut r = JavaRandom::new(seed);
                let mut postings = docs(&mut r, &mut rec, flags(parts[1])).unwrap();
                let asked = rec.asked.take().unwrap();
                assert_eq!(format!("{asked:?}"), parts[2], "{line}");
                assert_eq!(rec.term(), Some(b"a".as_slice()), "{line}");
                assert_eq!(postings.next_doc().unwrap(), 0);
                assert_eq!(postings.freq(), 1);
                if asked.wants_positions() {
                    assert_eq!(postings.next_position().unwrap(), 0);
                }
                assert_eq!(postings.next_doc().unwrap(), NO_MORE_DOCS);
                assert_eq!(r.next_int().to_string(), parts[3], "{line}: draws");
                counts[0] += 1;
            }
            "chars" => {
                let (seed, next) = rest.split_once(' ').unwrap();
                let mut r = JavaRandom::new(seed.parse().unwrap());
                assert_eq!(string_to_char_sequence("h\u{e9}llo", &mut r), "h\u{e9}llo");
                assert_eq!(r.next_int().to_string(), next, "{line}");
                counts[1] += 1;
            }
            "bytes" => {
                let (hex, expected) = rest.split_once(' ').unwrap();
                assert_eq!(bytes_ref_to_string(Some(&unhex(hex))), expected, "{line}");
                counts[2] += 1;
            }
            other => panic!("unknown fixture line {other}"),
        }
    }
    assert_eq!(counts, [600, 20, 3]);
    // Repeated postings requests leave the dictionary cursor intact.
    assert_eq!(rec.next().unwrap(), Some(b"b".as_slice()));
    assert_eq!(rec.doc_freq().unwrap(), 1);
    assert_eq!(rec.total_term_freq().unwrap(), 1);
    assert_eq!(rec.next().unwrap(), None);
    assert!(rec.try_seek_exact(b"a").unwrap());
    assert_eq!(rec.term(), Some(b"a".as_slice()));
}

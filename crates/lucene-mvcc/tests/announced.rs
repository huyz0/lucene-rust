//! What a search over several sealed segments is about to read, it announces
//! in all of them before it waits for any. In a process of its own: a pager
//! is registered once.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use lucene_codecs::field_infos::{
    FieldInfo, IndexOptions, VectorEncoding, VectorSimilarityFunction,
};
use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
use lucene_mvcc::{Change, Document, Schema, VersionedIndex};
use lucene_search::knn_search::{KnnTarget, Probes};
use lucene_search::query::{BooleanQuery, Clause, PhraseQuery, TermQuery};
use lucene_store::byte_buffers_directory::ByteBuffersDirectory;
use lucene_store::directory::Directory;
use lucene_store::{register_external_pager, ExternalPager};

const SEGMENTS: u64 = 4;
const ROWS: u64 = 3000;

/// Says of its files that no byte is there, but for a kind that it keeps, whole or all but some
/// part, and notes what is asked for.
#[derive(Clone, Default)]
struct Notes(
    Arc<Mutex<(Vec<File>, Vec<Asked>)>>,
    Arc<Mutex<Option<(&'static str, bool)>>>,
);

struct File {
    segment: usize,
    name: String,
    memory: Range<usize>,
}

#[derive(Debug, Clone)]
struct Asked {
    segment: usize,
    name: String,
    len: usize,
}

impl Notes {
    fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut self.0.lock().unwrap().1)
    }
}

impl ExternalPager for Notes {
    fn resident(&self, bytes: &[u8]) -> Option<bool> {
        let at = bytes.as_ptr() as usize;
        let notes = self.0.lock().unwrap();
        let file = notes.0.iter().find(|f| f.memory.contains(&at))?;
        let of_file = |(kind, whole): (&str, bool)| {
            file.name.ends_with(kind) && (whole || bytes.len() < file.memory.len())
        };
        Some(self.1.lock().unwrap().is_some_and(of_file))
    }

    fn announce(&self, ranges: &[&[u8]]) {
        let (files, asked) = &mut *self.0.lock().unwrap();
        for bytes in ranges {
            let at = bytes.as_ptr() as usize;
            if let Some(file) = files.iter().find(|f| f.memory.contains(&at)) {
                asked.push(Asked {
                    segment: file.segment,
                    name: file.name.clone(),
                    len: bytes.len(),
                });
            }
        }
    }

    fn list_ahead(&self) -> usize {
        1000
    }
}

/// The segments in the order they were asked for files of `kind`, each once
/// for a run.
fn order(asked: &[Asked], kind: &str) -> Vec<usize> {
    let of_kind = asked.iter().filter(|a| a.name.ends_with(kind));
    let mut segments: Vec<usize> = of_kind.map(|a| a.segment).collect();
    segments.dedup();
    segments
}

/// Where the first `kind` was asked for, and the last.
fn span(asked: &[Asked], kind: &str) -> (usize, usize) {
    let is = |a: &Asked| a.name.ends_with(kind);
    let first = asked.iter().position(is);
    let last = asked.iter().rposition(is);
    first
        .zip(last)
        .unwrap_or_else(|| panic!("no {kind} in {asked:?}"))
}

fn schema() -> Schema {
    Schema::new(vec![
        FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        FieldInfo::new("vec", 1).with_vectors(
            8,
            VectorEncoding::Float32,
            VectorSimilarityFunction::Euclidean,
        ),
    ])
    .unwrap()
}

#[test]
fn all_segments_are_asked_before_any_is_waited_for() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs: Vec<_> = (0..SEGMENTS).map(|_| ByteBuffersDirectory::new()).collect();
    for (segment, dir) in (0u64..).zip(&dirs) {
        let row = |row: u64| {
            let key = segment * ROWS + row;
            let vector = (0..8).map(|i| ((key * 31 + i * 7) % 97) as f32).collect();
            let tokens = ["all".to_string(), format!("w{}", row % 700), "rows".into()];
            let doc = Document::default()
                .with_text(0, &tokens)
                .with_vector("vec", vector);
            Change::upsert(key.to_be_bytes(), doc)
        };
        index
            .apply(segment + 1, (0..ROWS).map(row).collect())
            .unwrap();
        let ivf = |w: &mut lucene_index::index_writer::IndexWriter<'_>| {
            w.set_knn_vectors_format_for_field("vec", KnnVectorsFormat::ivf(64, 0).unwrap());
            Ok(())
        };
        index.seal_with(dir, 0, ivf).unwrap().unwrap();
    }
    // Opened once, so that only the searches below are noted.
    let snapshot = index.snapshot(SEGMENTS).unwrap();
    let phrase = PhraseQuery::new("body", vec![b"w7".to_vec(), b"rows".to_vec()]);
    let mut query = BooleanQuery::new();
    query
        .must
        .push(Clause::Term(TermQuery::new("body", b"all".to_vec())));
    query.must.push(Clause::Phrase(phrase));
    let target = KnnTarget::Float(vec![40.0; 8]);
    let hits = snapshot.search(&query, 5).unwrap();
    let near = snapshot.knn("vec", &target, 5, 20, 0, None).unwrap();
    // One that may read every cluster finds the nearest of them all.
    let grown = Probes::Growing {
        least: usize::MAX,
        most: usize::MAX,
        hits: 5,
    };
    let grown = snapshot.knn_with("vec", &target, 5, 20, grown, None);
    let every = snapshot.knn("vec", &target, 5, 20, usize::MAX, None);
    assert_eq!(grown.unwrap(), every.unwrap());

    let notes = Notes::default();
    for (segment, dir) in dirs.iter().enumerate() {
        for name in dir.list_all().unwrap() {
            let input = dir.open(&name).unwrap();
            let from = input.as_ptr() as usize;
            let memory = from..from + input.len();
            notes.0.lock().unwrap().0.push(File {
                segment,
                name,
                memory,
            });
        }
    }
    assert!(register_external_pager(Box::new(notes.clone())));
    let every: Vec<usize> = (0..dirs.len()).collect();

    assert_eq!(snapshot.search(&query, 5).unwrap(), hits);
    let asked = notes.asked();
    for kind in [".tim", ".doc", ".pos"] {
        assert_eq!(
            order(&asked, kind)[..dirs.len()],
            every,
            "{kind}: {asked:?}"
        );
    }
    assert!(span(&asked, ".tim").1 < span(&asked, ".doc").0);
    // A list as far as its length says, and no farther than the pager does.
    let lists: Vec<usize> = asked.iter().map(|a| a.len).filter(|len| *len > 1).collect();
    assert!(
        lists.contains(&1000) && lists.iter().all(|len| *len <= 1000),
        "{lists:?}"
    );

    assert_eq!(snapshot.knn("vec", &target, 5, 20, 0, None).unwrap(), near);
    let asked = notes.asked();
    // Those to rerank are asked for in all of them, then once more in turn.
    let twice = every.repeat(2);
    assert_eq!(order(&asked, ".ivp"), twice, "{asked:?}");
    assert_eq!(order(&asked, ".ivv"), twice, "{asked:?}");
    let mut begun: Vec<usize> = asked[..span(&asked, ".ivv").0]
        .iter()
        .map(|a| a.segment)
        .collect();
    begun.sort_unstable();
    begun.dedup();
    assert_eq!(begun, every);

    // A pager that has the terms, or those of the query: that says nothing of their postings.
    for whole in [true, false] {
        *notes.1.lock().unwrap() = Some((".tim", whole));
        assert_eq!(snapshot.search(&query, 5).unwrap(), hits);
        let asked = notes.asked();
        for kind in [".doc", ".pos"] {
            assert_eq!(
                order(&asked, kind)[..dirs.len()],
                every,
                "{kind}: {asked:?}"
            );
        }
    }

    let searched = |what: &str| {
        let asked = notes.asked();
        assert_eq!(
            order(&asked, ".doc")[..dirs.len()],
            every,
            "{what}: {asked:?}"
        );
    };
    snapshot.count(&query).unwrap();
    searched("a count");
    let clause = Clause::Term(TermQuery::new("body", b"w7".to_vec()));
    snapshot
        .knn("vec", &target, 5, 20, 0, Some(&clause))
        .unwrap();
    searched("a filter of vectors");
    // Rows in the buffer bring statistics of their own.
    let tokens = ["all".to_string(), "w7".into(), "rows".into()];
    let doc = Document::default().with_text(0, &tokens);
    let row = Change::upsert(u64::MAX.to_be_bytes(), doc);
    index.apply(SEGMENTS + 1, vec![row]).unwrap();
    let newer = index.snapshot(SEGMENTS + 1).unwrap();
    assert_eq!(newer.search(&query, 5).unwrap().len(), 5);
    searched("with a buffer");

    // The first search of vectors after an open: which row each is of is asked for with the lists.
    let again: Vec<&dyn Directory> = dirs.iter().map(|d| d as &dyn Directory).collect();
    let again = VersionedIndex::open(schema(), &again).unwrap();
    let again = again.snapshot(SEGMENTS).unwrap();
    notes.asked();
    assert_eq!(again.knn("vec", &target, 5, 20, 0, None).unwrap(), near);
    let asked = notes.asked();
    let table = |a: &&Asked| a.name.ends_with(".ivv") && a.len == ROWS as usize * 8;
    let tables: Vec<usize> = asked.iter().filter(table).map(|a| a.segment).collect();
    assert_eq!(tables, every);
    let last = asked.iter().rposition(|a| table(&a)).unwrap();
    let vector = asked
        .iter()
        .position(|a| a.name.ends_with(".ivv") && a.len == 32);
    assert!(last < vector.unwrap(), "{asked:?}");
}

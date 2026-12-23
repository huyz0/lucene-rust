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
use lucene_search::knn_search::KnnTarget;
use lucene_search::query::{BooleanQuery, Clause, PhraseQuery, TermQuery};
use lucene_store::byte_buffers_directory::ByteBuffersDirectory;
use lucene_store::directory::Directory;
use lucene_store::{register_external_pager, ExternalPager};

const SEGMENTS: u64 = 4;
const ROWS: u64 = 3000;

/// Says of all of its files that no byte is there, and notes what is asked for.
#[derive(Clone, Default)]
struct Notes(Arc<Mutex<(Vec<File>, Vec<Asked>)>>);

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
        notes
            .0
            .iter()
            .any(|f| f.memory.contains(&at))
            .then_some(false)
    }

    fn announce(&self, bytes: &[u8]) {
        let at = bytes.as_ptr() as usize;
        let (files, asked) = &mut *self.0.lock().unwrap();
        if let Some(file) = files.iter().find(|f| f.memory.contains(&at)) {
            asked.push(Asked {
                segment: file.segment,
                name: file.name.clone(),
                len: bytes.len(),
            });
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

#[test]
fn all_segments_are_asked_before_any_is_waited_for() {
    let schema = Schema::new(vec![
        FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        FieldInfo::new("vec", 1).with_vectors(
            8,
            VectorEncoding::Float32,
            VectorSimilarityFunction::Euclidean,
        ),
    ]);
    let index = VersionedIndex::new(schema.unwrap()).unwrap();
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
}

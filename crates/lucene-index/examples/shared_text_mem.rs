//! Peak resident memory of indexing one huge text field, owned versus shared
//! (set `CONC=1` to add it through a `ConcurrentIndexWriter` and flush, and
//! `VOCAB=n` for the number of distinct terms, 5000 by default):
//! `cargo run --release -p lucene-index --example shared_text_mem -- 200 shared`
//! (`owned` for the `String` path, `string` for a `String` shared as it is,
//! with no copy); the text is handed over after the baseline is read, so the
//! copy `shared` makes (`Arc<str>::from(String)`) is inside the measurement. A third argument `store` also stores the
//! field. Linux only: it reads `/proc/self`.
#![allow(missing_docs, clippy::arithmetic_side_effects)]
use lucene_index::document::{Document, Store, TextField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_store::directory::FsDirectory;
use std::sync::Arc;

fn status(key: &str) -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines()
        .find(|l| l.starts_with(key))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u64>()
        .unwrap()
        / 1024
}
fn main() {
    let mb: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mode = std::env::args().nth(2).unwrap();
    let store = if std::env::args().nth(3).as_deref() == Some("store") {
        Store::Yes
    } else {
        Store::No
    };
    let mut text = String::with_capacity(mb << 20);
    let mut i = 0u64;
    while text.len() < mb << 20 {
        let v: u64 = std::env::var("VOCAB")
            .ok()
            .and_then(|x| x.parse().ok())
            .unwrap_or(5000);
        let h = i.wrapping_mul(0x9E3779B97F4A7C15) >> 20;
        text.push_str(&format!("w{} ", h % v));
        i += 1;
    }
    // a block of DOCS documents shares one copy of the text
    let n_docs: usize = std::env::var("DOCS")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(1);
    let shared: Option<Arc<str>> = (n_docs > 1).then(|| Arc::from(text.as_str()));
    let tmp = std::env::temp_dir().join(format!("stm-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let dir = FsDirectory::open(&tmp);
    let mut w = IndexWriter::open(
        &dir,
        Vec::new(),
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor: 5,
            bugfix: 0,
        },
    )
    .unwrap();
    let t = std::time::Instant::now();
    // forget the transient peak of building the text; only handing it over
    // and indexing it are measured
    std::fs::write("/proc/self/clear_refs", "5").unwrap();
    let base = status("VmRSS:");
    let before = status("VmHWM:");
    let mut d = Document::new();
    match mode.as_str() {
        "shared" => {
            let a: Arc<str> = Arc::from(text); // copies the text
            d.add(TextField::new_shared("body", a, store));
        }
        "string" => d.add(TextField::new_shared("body", text, store)),
        _ => d.add(TextField::new("body", text, store)),
    }
    if std::env::var("CONC").is_ok() {
        let cw = lucene_index::concurrent_writer::ConcurrentIndexWriter::new(w, 2).unwrap();
        let block: Vec<Document> = match &shared {
            Some(arc) => (0..n_docs)
                .map(|_| {
                    let mut e = Document::new();
                    e.add(TextField::new_shared("body", arc.clone(), store));
                    e
                })
                .collect(),
            None => vec![d],
        };
        cw.add_fields_documents(&block).unwrap();
        let after_add = status("VmHWM:");
        cw.flush().unwrap();
        println!(
            "{mb} MiB conc: base {base}, after add {after_add}, after flush {}",
            status("VmHWM:")
        );
        std::fs::remove_dir_all(&tmp).ok();
        return;
    }
    w.add_fields_document(&d).unwrap();
    let after_add = status("VmHWM:");
    w.commit().unwrap();
    println!("{mb} MiB {}: base_rss {base} MiB, hwm before add {before}, after add {after_add}, after commit {} ; {:?}", mode, status("VmHWM:"), t.elapsed());
    std::fs::remove_dir_all(&tmp).ok();
}

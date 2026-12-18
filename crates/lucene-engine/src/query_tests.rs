//! Exercise JVM query and aggregation encodings against the same four documents.
use crate::reader_handle::JvmReaderHandle;
use lucene_index::document::{
    Document, Field, LongPoint, NumericDocValuesField, SortedDocValuesField,
    SortedNumericDocValuesField, Store, StoredValue, StringField,
};
use lucene_store::{ByteBuffersDirectory, Directory};

mod agg_tree;
mod function_score;
mod join;

fn index(split: bool) -> (ByteBuffersDirectory, i64) {
    let dir = ByteBuffersDirectory::new();
    let mut w = lucene_index::index_writer::IndexWriter::open(
        &dir,
        Vec::new(),
        "Lucene104",
        crate::writer::VERSION,
    )
    .unwrap();
    w.set_use_compound_file(false);
    // With separate leaves, A has ordinal 0 among children and 1 among parents.
    // Joining on raw ordinals would select the unrelated parent at price 30.
    for (kind, family, price) in [
        ("child", "A", 10),
        ("child", "B", 20),
        ("parent", if split { "0" } else { "B" }, 30),
        ("parent", "A", 40),
    ] {
        let mut d = Document::new();
        d.add(StringField::new("kind", kind, Store::Yes));
        d.add(SortedDocValuesField::new(
            "family",
            family.as_bytes().to_vec(),
        ));
        d.add(LongPoint::new("price", &[price]).unwrap());
        d.add(NumericDocValuesField::new("price", price));
        if price == 10 {
            d.add(Field::stored(
                "_id",
                StoredValue::Binary(vec![0xfe, 0x12, 0x3f]),
            ));
            d.add(SortedNumericDocValuesField::new("geo", 0));
            // (0,90) in LatLonDocValuesField's packed encoding.
            d.add(SortedNumericDocValuesField::new("geo", 1 << 30));
        }
        d.add(Field::stored("title", StoredValue::String(family.into())));
        w.add_fields_document(&d).unwrap();
        if split && price == 20 {
            w.commit().unwrap();
        }
    }
    let generation = w.commit().unwrap().generation;
    w.close().unwrap();
    (dir, generation)
}

fn open(dir: &ByteBuffersDirectory, generation: i64, max_docs: &[i32]) -> JvmReaderHandle {
    let bytes = dir
        .open(&format!(
            "segments_{}",
            lucene_util::base36::to_base36(generation)
        ))
        .unwrap();
    crate::reader_handle::open_reader("memory", dir, &bytes, generation, None, max_docs, None, &[])
        .unwrap()
}

pub(crate) fn reader() -> JvmReaderHandle {
    let (dir, generation) = index(false);
    open(&dir, generation, &[4])
}

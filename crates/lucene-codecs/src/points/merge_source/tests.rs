#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]

use lucene_store::codec_util::ID_LENGTH;
use lucene_store::{ByteBuffersDirectory, Directory};

use super::super::*;

const ID: [u8; ID_LENGTH] = [3; ID_LENGTH];
const DOCS: i32 = 20_000;

/// A segment of `DOCS` documents with a point each.
fn segment(dims: usize, seed: u64) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut field = PackedPointsField {
        field_number: 4,
        num_dims: dims as i32,
        num_index_dims: dims as i32,
        bytes_per_dim: 4,
        ..PackedPointsField::default()
    };
    for doc in 0..DOCS {
        field.docs.push(doc);
        for dim in 0..dims as u64 {
            let value = (doc as u64 + 1).wrapping_mul(2_654_435_761 * (dim + 1) + seed) as u32;
            field.values.extend_from_slice(&value.to_be_bytes());
        }
    }
    write_packed(vec![field], 512, DOCS, &ID, "").unwrap()
}

/// Read from the sources' files and streamed to one, a merge writes the
/// bytes it writes from gathered points, whatever the path through the
/// writer, and leaves out deleted documents.
#[test]
fn a_streamed_merge_writes_the_same_bytes() {
    for (dims, native_merge) in [(1, true), (1, false), (2, true)] {
        let files = [segment(dims, 1), segment(dims, 77)];
        let readers: Vec<PointsReader<'_>> = files
            .iter()
            .map(|(meta, index, data)| open(meta, index, data, &ID, "").unwrap())
            .collect();
        let first: Vec<i32> = (0..DOCS).map(|d| if d % 7 == 0 { -1 } else { d }).collect();
        let second: Vec<i32> = (DOCS..2 * DOCS).collect();
        let field = MergePointsField {
            field_number: 9,
            field_name: "f".to_string(),
            num_dims: dims as i32,
            num_index_dims: dims as i32,
            bytes_per_dim: 4,
            sources: [(&readers[0], &first), (&readers[1], &second)]
                .map(|(reader, doc_map)| PointsReaderSource {
                    reader,
                    field_number: 4,
                    doc_map,
                })
                .to_vec(),
            max_point_count: 2 * DOCS as u64,
        };
        assert_eq!(field.sources[0].point_count(), DOCS as u64);
        let gathered = field.clone().gather().unwrap();
        let deleted = first.iter().filter(|&&d| d < 0).count();
        assert_eq!(gathered.sources[0].docs.len(), DOCS as usize - deleted);

        let dir = ByteBuffersDirectory::new();
        let whole = write_merged_with_mode(
            vec![gathered],
            512,
            2 * DOCS,
            &dir,
            "_0",
            &ID,
            "",
            native_merge,
        )
        .unwrap();
        let ((meta, index, none), out) = write_merged_streaming(
            vec![field],
            512,
            2 * DOCS,
            &dir,
            "_0",
            &ID,
            "",
            native_merge,
            dir.create_output("_0.kdd").unwrap(),
        )
        .unwrap();
        out.expect("the output comes back").close().unwrap();
        assert!(none.is_empty());
        assert!(whole.2.len() > 2 * (1 << 16), "too small to spill");
        assert_eq!(whole.2[..], dir.open("_0.kdd").unwrap()[..]);
        assert_eq!((whole.0, whole.1), (meta, index));
    }
}

/// A field a source's reader does not have is refused, not read as empty.
#[test]
fn a_source_without_the_field_is_refused() {
    let reader = PointsReader::empty();
    let source = PointsReaderSource {
        reader: &reader,
        field_number: 4,
        doc_map: &[],
    };
    assert_eq!(source.point_count(), 0);
    assert!(matches!(
        source.cursor(9, 4),
        Err(Error::IllegalFieldNumber(4))
    ));
}

/// A source whose points are narrower or wider than the merged field's is
/// refused, not cut into values of the wrong width.
#[test]
fn a_source_of_another_width_is_refused() {
    let (meta, index, data) = segment(1, 1);
    let reader = open(&meta, &index, &data, &ID, "").unwrap();
    let doc_map: Vec<i32> = (0..DOCS).collect();
    let source = PointsReaderSource {
        reader: &reader,
        field_number: 4,
        doc_map: &doc_map,
    };
    assert!(source.cursor(9, 4).is_ok());
    assert!(matches!(
        source.cursor(9, 8),
        Err(Error::MergeSourceWidth {
            field_number: 9,
            expected: 8,
            actual: 4,
        })
    ));
}

//! Compare every document with GenDocValuesOverlays.java's DirectoryReader.
use lucene_codecs::doc_values::{BinaryReader, NumericReader, SortedNumericReader};
use lucene_index::{check_index, segment_infos};
use lucene_search::directory_reader::DirectoryReader;
use lucene_store::FsDirectory;
use std::path::Path;

fn fixture(layout: &str) -> lucene_util::test_support::TempDir {
    let tmp = lucene_util::test_support::TempDir::new("dv-overlay");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/dv_overlays");
    for file in std::fs::read_dir(root.join(layout)).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), tmp.path().join(file.file_name())).unwrap();
    }
    tmp
}

#[test]
fn corrupted_layers_are_not_reencoded_with_a_fresh_checksum() {
    for layer in ["_0_1", "_0_2", "_0"] {
        for extension in ["dvd", "dvp", "dvs"] {
            let tmp = fixture("loose");
            let file = tmp.path().join(format!("{layer}_Lucene90_0.{extension}"));
            let mut data = std::fs::read(&file).unwrap();
            // An empty skip index has no payload. Damage the stored CRC.
            let at = data.len() - if extension == "dvs" { 1 } else { 17 };
            data[at] ^= 1;
            std::fs::write(file, data).unwrap();
            assert!(
                DirectoryReader::open(&FsDirectory::open(tmp.path())).is_err(),
                "{layer}.{extension}"
            );
        }
    }
}

#[test]
fn missing_delta_is_not_silently_ignored() {
    for extension in ["dvd", "dvm", "dvp", "dvs"] {
        let tmp = fixture("loose");
        let dir = FsDirectory::open(tmp.path());
        std::fs::remove_file(tmp.path().join(format!("_0_2_Lucene90_0.{extension}"))).unwrap();
        assert!(DirectoryReader::open(&dir).is_err(), "{extension}");
    }
}

#[test]
fn layer_versions_must_agree_even_with_valid_checksums() {
    use lucene_store::codec_util::{write_footer, FOOTER_LENGTH};
    for ext in ["dvd", "dvs"] {
        let tmp = fixture("loose");
        let file = tmp.path().join(format!("_0_2_Lucene90_0.{ext}"));
        let mut bytes = std::fs::read(&file).unwrap();
        // Codec header: magic, a short ASCII codec name, then the version.
        let start = 5 + usize::from(bytes[4]);
        assert_eq!(&bytes[start..start + 4], &3_i32.to_be_bytes());
        bytes[start..start + 4].copy_from_slice(&2_i32.to_be_bytes());
        bytes.truncate(bytes.len() - FOOTER_LENGTH);
        write_footer(&mut bytes);
        std::fs::write(file, bytes).unwrap();
        assert!(
            DirectoryReader::open(&FsDirectory::open(tmp.path())).is_err(),
            "{ext}"
        );
    }
}

#[test]
fn unlisted_overlay_files_are_not_safe_to_reuse() {
    let tmp = fixture("compound");
    let dir = FsDirectory::open(tmp.path());
    let reader = DirectoryReader::open(&dir).unwrap();
    let field = reader.segment_readers()[0]
        .field_infos()
        .field_by_name("n")
        .unwrap();
    let commit = segment_infos::read_latest(&dir).unwrap();
    for ext in [".dvm", ".dvd", ".dvs", ".dvp"] {
        let mut segment = commit.segments[0].clone();
        let (_, files) = segment
            .dv_update_files
            .iter_mut()
            .find(|(n, _)| *n == field.number)
            .unwrap();
        let at = files.iter().position(|file| file.ends_with(ext)).unwrap();
        files.remove(at);
        assert!(
            lucene_index::field_updates::open_overlay(&dir, &segment, field).is_err(),
            "{ext}"
        );
    }
}

#[test]
fn dense_replacement_and_merge_keep_untouched_values() {
    use lucene_index::buffered_updates::Term;
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::segment_info::LuceneVersion;
    let tmp = fixture("compound");
    let other = fixture("loose");
    let dir = FsDirectory::open(tmp.path());
    let src = FsDirectory::open(other.path());
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut fields = reader.segment_readers()[0].field_infos().fields.clone();
    for field in &mut fields {
        field.doc_values_gen = -1;
    }
    let mut writer = IndexWriter::open(
        &dir,
        fields,
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor: 6,
            bugfix: 1,
        },
    )
    .unwrap();
    writer
        .update_numeric_doc_value(Term::new("id", b"2"), "n", 99)
        .unwrap();
    writer
        .update_binary_doc_value(Term::new("id", b"2"), "b", b"updated")
        .unwrap();
    writer.commit().unwrap();
    assert_eq!(
        segment_infos::read_latest(&dir).unwrap().segments[0]
            .dv_overlays
            .len(),
        2
    );
    let updated = DirectoryReader::open(&dir).unwrap();
    let leaf = &updated.segment_readers()[0];
    let f = leaf.field_infos().field_by_name("n").unwrap().number;
    let (m, d) = leaf.doc_values_for_field(f).unwrap();
    let mut r = NumericReader::new(d, m.numeric_entry(f).unwrap());
    assert_eq!(r.value(1).unwrap(), Some(1022));
    assert_eq!(r.value(2).unwrap(), Some(99));
    assert_eq!(r.value(3).unwrap(), Some(1018));
    writer.add_indexes(&[&src]).unwrap();
    writer.force_merge(1).unwrap();
    writer.commit().unwrap();
    drop(writer);
    let merged = DirectoryReader::open(&dir).unwrap();
    assert_eq!(merged.segment_readers().len(), 1);
    let seg = &merged.segment_readers()[0];
    let f = seg.field_infos().field_by_name("n").unwrap().number;
    let (m, d) = seg.doc_values_for_field(f).unwrap();
    let mut r = NumericReader::new(d, m.numeric_entry(f).unwrap());
    // Merge policy can reorder the two equal-sized segments.
    let mut values = (0..24)
        .filter_map(|doc| r.value(doc).unwrap())
        .collect::<Vec<_>>();
    values.sort_unstable();
    assert_eq!(
        values,
        [2, 4, 4, 5, 5, 7, 7, 8, 8, 10, 10, 11, 11, 99, 1018, 1018, 1022, 1022]
    );
    let f = seg.field_infos().field_by_name("b").unwrap().number;
    let (m, d) = seg.doc_values_for_field(f).unwrap();
    let mut b = BinaryReader::new(d, m.binary_entry(f).unwrap());
    assert_eq!(
        (0..24)
            .filter(|&doc| b.value_ref(doc).unwrap() == Some(b"updated"))
            .count(),
        1
    );
    // Only scripts/verify-interop.sh enables JVM verification.
    if let Some(cp) = std::env::var_os("LUCENE_VERIFY_OVERLAYS_CP") {
        let manifest =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/dv_overlays");
        let status = std::process::Command::new("java")
            .arg("-cp")
            .arg(cp)
            .arg("VerifyDocValuesOverlays")
            .arg(tmp.path())
            .arg(manifest)
            .status()
            .unwrap();
        assert!(status.success());
    }
}

#[test]
fn newest_delta_wins_and_missing_values_fall_through() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/dv_overlays");
    for layout in ["compound", "loose"] {
        let dir = FsDirectory::open(root.join(layout));
        let commit = segment_infos::read_latest(&dir).unwrap();
        let overlays = &commit.segments[0].dv_overlays;
        assert_eq!(overlays.len(), 4);
        assert!(overlays.iter().all(|(_, _, deltas)| deltas.len() == 3));
        assert_eq!(
            overlays.iter().filter(|(_, base, _)| *base > 0).count(),
            usize::from(layout == "loose")
        );
        let reader = DirectoryReader::open(&dir).unwrap();
        let seg = &reader.segment_readers()[0];
        let column = |name: &str| {
            let f = seg.field_infos().field_by_name(name).unwrap();
            let (meta, data) = seg.doc_values_for_field(f.number).unwrap();
            (meta, data, f.number)
        };
        let (m, d, f) = column("n");
        let mut n = NumericReader::new(d, m.numeric_entry(f).unwrap());
        let (m, d, f) = column("b");
        let mut b = BinaryReader::new(d, m.binary_entry(f).unwrap());
        let (m, d, f) = column("s");
        let mut s = SortedNumericReader::new(d, m.sorted_numeric_entry(f).unwrap());
        let (m, d, f) = column("late");
        let mut late = NumericReader::new(d, m.numeric_entry(f).unwrap());
        let expected = std::fs::read_to_string(root.join(format!("{layout}.tsv"))).unwrap();
        assert_eq!(expected.lines().count(), 12);
        let mut values = Vec::new();
        for (doc, line) in (0..12).zip(expected.lines()) {
            let num = n
                .value(doc)
                .unwrap()
                .map_or_else(|| "-".into(), |v| v.to_string());
            let bin = std::str::from_utf8(b.value_ref(doc).unwrap().unwrap_or(b"-")).unwrap();
            s.values(doc, &mut values).unwrap();
            let sorted = values
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let sorted = if sorted.is_empty() { "-" } else { &sorted };
            let added = late
                .value(doc)
                .unwrap()
                .map_or_else(|| "-".into(), |v| v.to_string());
            assert_eq!(
                format!("{num}\t{bin}\t{sorted}\t{added}"),
                line,
                "{layout} doc {doc}"
            );
        }
        for result in check_index::check_directory(&dir).unwrap() {
            assert!(result.all_passed(), "{:?}", result.failures());
        }
    }
}

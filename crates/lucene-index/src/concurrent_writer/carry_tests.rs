#![cfg(test)]
//! Doc values updated on a merge's sources while it runs:
//! `commitMergedDeletesAndUpdates`.

use super::*;
use crate::field_updates::{
    member_files, open_compound, per_field_component, read_current_column, read_current_field_infos,
};
use lucene_codecs::field_infos::DocValuesType;

/// Every document's value of the NUMERIC or BINARY field `name` in the latest
/// commit, by id: as text, `None` without one. A hard-deleted document is
/// left out.
fn values_by_id(dir: &FsDirectory, name: &str) -> BTreeMap<String, Option<String>> {
    let mut out = BTreeMap::new();
    for sci in &segment_infos::read_latest(dir).unwrap().segments {
        let segment = &sci.segment_name;
        let si = segment_info::parse_for_commit(&dir.open(&format!("{segment}.si")).unwrap(), sci)
            .unwrap();
        let compound = open_compound(dir, sci, &si).unwrap();
        let read: &dyn Directory = match &compound {
            Some(c) => c,
            None => dir,
        };
        let files = member_files(&si, compound.as_ref());
        let stored = |ext| read.open(&format!("{segment}.{ext}")).unwrap();
        let (fdt, fdx, fdm) = (stored("fdt"), stored("fdx"), stored("fdm"));
        let reader = stored_fields::open(&fdt, &fdx, &fdm, &sci.segment_id, "").unwrap();
        let live = (sci.del_gen >= 0).then(|| {
            let liv = dir
                .open(&deletes::liv_file_name(segment, sci.del_gen))
                .unwrap();
            let (docs, dels) = (si.doc_count as usize, sci.del_count as usize);
            lucene_codecs::live_docs::parse(&liv, &sci.segment_id, sci.del_gen, docs, dels).unwrap()
        });
        let infos = read_current_field_infos(read, sci, &files).unwrap();
        let column = infos
            .fields
            .iter()
            .position(|f| f.name == name)
            .and_then(|at| {
                let per_field = per_field_component(&infos.fields[at], "");
                let c = read_current_column(read, sci, &files, &infos, at, &per_field).unwrap()?;
                Some((infos.fields[at].clone(), c))
            });
        for doc in 0..si.doc_count {
            if live.as_ref().is_some_and(|l| !l.get(doc as usize)) {
                continue;
            }
            let id = match &reader.document(doc).unwrap().fields[0].value {
                FieldValue::String(s) => s.clone(),
                other => panic!("{other:?}"),
            };
            let value = column.as_ref().and_then(|(field, (meta, data))| {
                if field.doc_values_type == DocValuesType::Binary {
                    let entry = meta.binary_entry(field.number).unwrap();
                    let mut r = lucene_codecs::doc_values::BinaryReader::new(data, entry);
                    let v = r.value_ref(doc).unwrap()?;
                    Some(String::from_utf8(v.to_vec()).unwrap())
                } else {
                    let entry = meta.numeric_entry(field.number).unwrap();
                    let mut r = lucene_codecs::doc_values::NumericReader::new(data, entry);
                    r.value(doc).unwrap().map(|v| v.to_string())
                }
            });
            out.insert(id, value);
        }
    }
    out
}

fn id(text: &str) -> Term {
    Term::new("id", text.as_bytes().to_vec())
}

fn number(of: &str, field: &str, value: Option<i64>) -> DocValuesUpdate {
    DocValuesUpdate::Numeric {
        term: id(of),
        field: field.into(),
        value,
    }
}

/// A set value, a value taken away, a second update of the same document, a
/// field no source had, a soft delete and a hard delete all reach the merged
/// segment; what was not updated keeps its value.
fn updates_are_carried(compound: bool) {
    let tmp = TempDir::new("concurrent-merge-carry-values");
    let dir = FsDirectory::open(&tmp);
    let w = committed_segments(&dir, compound);
    w.with_writer(|w| w.enable_explicit_documents()).unwrap();
    let dv = |name: &str, number, ty| FieldInfo {
        doc_values_type: ty,
        ..FieldInfo::new(name, number)
    };
    w.register_field(dv("blob", 4, DocValuesType::Binary))
        .unwrap();
    w.register_field(dv("soft", 5, DocValuesType::Numeric).with_soft_deletes_field(true))
        .unwrap();
    let blob = |of: &str, value: Option<&[u8]>| DocValuesUpdate::Binary {
        term: id(of),
        field: "blob".into(),
        value: value.map(<[u8]>::to_vec),
    };
    // Before the merge starts: its sources have a generation already.
    w.update_doc_values(id("m3"), &[blob("m3", Some(b"old"))])
        .unwrap();
    w.update_doc_values(id("m0"), &[blob("m0", Some(b"kept"))])
        .unwrap();
    w.flush().unwrap();

    let plan = {
        let mut core = lock(&w.core);
        let names: Vec<String> = core
            .writer
            .live_infos()
            .segments
            .iter()
            .map(|s| s.segment_name.clone())
            .collect();
        core.writer.begin_merge(&names).unwrap()
    };
    let outcome = w.cfg().run_merge(&dir, &plan).unwrap();
    for (of, updates) in [
        ("m0", vec![number("m0", "score", Some(6))]),
        ("m0", vec![number("m0", "score", Some(7))]),
        ("m1", vec![number("m1", "score", None)]),
        ("m1", vec![number("m1", "soft", Some(1))]),
        ("m2", vec![number("m2", "score", Some(9))]),
        ("m3", vec![blob("m3", Some(b"newer"))]),
        ("m4", vec![blob("m4", Some(b""))]),
    ] {
        w.update_doc_values(id(of), &updates).unwrap();
        w.flush().unwrap();
    }
    w.delete_documents_by_term(&[id("m2")]).unwrap();
    w.flush().unwrap();
    assert_eq!(w.cfg().merging_segments_buffering(), plan.names.len());
    assert!(lock(&w.core).writer.finish_merge(plan, outcome).unwrap());
    assert_eq!(w.cfg().merging_segments_buffering(), 0);
    w.commit().unwrap();

    let infos = segment_infos::read_latest(&dir).unwrap();
    assert_eq!(infos.segments.len(), 1, "one merged segment");
    assert_eq!(infos.segments[0].soft_del_count, 1);
    assert_eq!(infos.segments[0].del_count, 1);
    let by_id = |name: &str| -> Vec<(String, Option<String>)> {
        values_by_id(&dir, name).into_iter().collect()
    };
    let expect = |values: [Option<&str>; 4]| -> Vec<(String, Option<String>)> {
        ["m0", "m1", "m3", "m4"]
            .iter()
            .zip(values)
            .map(|(id, v)| (id.to_string(), v.map(str::to_string)))
            .collect()
    };
    assert_eq!(
        by_id("score"),
        expect([Some("7"), None, Some("400"), Some("500")])
    );
    assert_eq!(
        by_id("rank"),
        expect([Some("1"), Some("2"), Some("4"), Some("5")])
    );
    assert_eq!(
        by_id("blob"),
        expect([Some("kept"), None, Some("newer"), Some("")])
    );
    assert_eq!(by_id("soft"), expect([None, Some("1"), None, None]));
    assert_clean(&dir);
    // The merged segment takes further updates, and merges again.
    w.update_doc_values(id("m4"), &[number("m4", "score", Some(-1))])
        .unwrap();
    w.commit().unwrap();
    assert_eq!(values_by_id(&dir, "score")["m4"].as_deref(), Some("-1"));
    assert_clean(&dir);
}

#[test]
fn doc_values_updated_during_a_merge_are_carried_onto_the_merged_segment() {
    updates_are_carried(false);
}

#[test]
fn updates_are_carried_from_and_onto_compound_segments() {
    updates_are_carried(true);
}

/// Every update of a long run reaches its document while merges run beside
/// it: the values are those of the last update, and the merges finish.
#[test]
fn steady_updates_do_not_stop_merges() {
    let tmp = TempDir::new("concurrent-merge-steady");
    let dir = FsDirectory::open(&tmp);
    let mut single = sorted_writer(&dir);
    single.set_merge_policy(Some(MergePolicyConfig {
        max_merge_at_once: 4,
        segments_per_tier: 2.0,
        floor_segment_size: 1 << 30,
        ..MergePolicyConfig::default()
    }));
    single.set_max_full_flush_merge_wait_millis(0);
    let w = ConcurrentIndexWriter::new(single, 1).unwrap();
    let stop = AtomicBool::new(false);
    let ids = 40u32;
    let merged = std::thread::scope(|s| {
        let merger = s.spawn(|| w.run_merges(&stop).unwrap());
        for i in 0..ids {
            w.add_document(ranked(&format!("d{i:02}"), 0, i64::from(i * 7 % 40)))
                .unwrap();
            w.flush().unwrap();
            for of in 0..=i {
                let of = format!("d{of:02}");
                w.update_doc_values(id(&of), &[number(&of, "score", Some(i64::from(i)))])
                    .unwrap();
            }
            w.flush().unwrap();
        }
        stop.store(true, Ordering::Release);
        // `run_merges` looks at `stop` when the index changes.
        w.add_document(ranked("last", 0, 0)).unwrap();
        w.flush().unwrap();
        merger.join().unwrap()
    });
    assert!(merged > 0);
    w.commit().unwrap();
    let scores = values_by_id(&dir, "score");
    for i in 0..ids {
        assert_eq!(
            scores[&format!("d{i:02}")].as_deref(),
            Some("39"),
            "d{i:02}"
        );
    }
    assert_clean(&dir);
}

/// `dropMergingUpdates`: a merge given up stops its sources buffering, and
/// what they buffered is not replayed by a later merge of them.
#[test]
fn an_aborted_merge_drops_what_its_sources_buffered() {
    let tmp = TempDir::new("concurrent-merge-carry-abort");
    let dir = FsDirectory::open(&tmp);
    let w = committed_segments(&dir, false);
    let names = || -> Vec<String> {
        lock(&w.core)
            .writer
            .live_infos()
            .segments
            .iter()
            .map(|s| s.segment_name.clone())
            .collect()
    };
    let sources = names();
    let plan = lock(&w.core).writer.begin_merge(&sources).unwrap();
    w.update_doc_values(id("m0"), &[number("m0", "score", Some(1))])
        .unwrap();
    w.flush().unwrap();
    assert_eq!(w.cfg().merging_segments_buffering(), plan.names.len());
    lock(&w.core).writer.abort_merge(plan).unwrap();
    assert_eq!(w.cfg().merging_segments_buffering(), 0);
    // Not merging: an update is written, not buffered.
    w.update_doc_values(id("m0"), &[number("m0", "score", Some(2))])
        .unwrap();
    w.flush().unwrap();
    assert_eq!(w.cfg().merging_segments_buffering(), 0);
    let sources = names();
    let plan = lock(&w.core).writer.begin_merge(&sources).unwrap();
    let outcome = w.cfg().run_merge(&dir, &plan).unwrap();
    assert!(lock(&w.core).writer.finish_merge(plan, outcome).unwrap());
    w.commit().unwrap();
    assert_eq!(values_by_id(&dir, "score")["m0"].as_deref(), Some("2"));
    assert_clean(&dir);
}

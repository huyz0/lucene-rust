//! A point read for an engine holding the document's keyed lock.
use super::*;

/// The live root document's version fields and optionally its stored source.
#[derive(Debug, PartialEq)]
pub struct LiveId {
    pub version: i64,
    pub seq_no: i64,
    pub primary_term: i64,
    pub source: Option<Vec<u8>>,
}

impl ConcurrentIndexWriter<'_> {
    /// Look up an encoded OpenSearch ID without opening a search view. The
    /// caller serializes writes to this ID, including delete tombstones.
    /// Slots can be visited separately: a flush moves a document only
    /// forward, from a slot to the flushing list and then to the reader.
    /// A slot or buffer whose ID filter rules the ID out is not read.
    /// The caller consults the current internal reader on a miss, and
    /// refreshes it first on [`Error::LiveIdUnresolved`].
    pub fn live_id(
        &self,
        uid: &[u8],
        source: bool,
        reader_version: Option<i64>,
    ) -> Result<Option<LiveId>> {
        let cfg = self.check_live()?;
        let Some(id) = cfg.field_by_name("_id") else {
            return Ok(None);
        };
        if let Some(hot) = self.hot.get().filter(|h| h.term_field() == Some("_id")) {
            if let Some(hit) = hot.with_row(uid, |op| {
                let root = op.docs.last()?;
                let dv = &root.fields.doc_values;
                if cfg
                    .soft_deletes_field()
                    .is_some_and(|s| dv.iter().any(|v| v.field_number == s.number))
                {
                    return None;
                }
                let [Some(version), Some(seq_no), Some(primary_term)] = version_fields(&cfg, dv)
                else {
                    return None;
                };
                let source = source
                    .then(|| {
                        let n = cfg.field_by_name("_source")?.number;
                        root.stored.iter().find_map(|v| match &v.value {
                            FieldValue::Binary(bytes) if v.field_number == n => Some(bytes.clone()),
                            _ => None,
                        })
                    })
                    .flatten();
                Some(LiveId {
                    version,
                    seq_no,
                    primary_term,
                    source,
                })
            }) {
                return Ok(hit);
            }
        }
        let mut docs = Vec::new();
        let mut find = |terms: Terms<'_>,
                        columns: &LiveColumns,
                        fields: &PackedFields,
                        published: Option<&super::published_stored::PublishedStored>,
                        slice: Option<usize>| {
            docs.clear();
            if terms
                .docs_of(id.number, uid, 0..i32::MAX, &mut docs)
                .is_err()
            {
                return Err(Error::LiveIdUnresolved);
            }
            if docs.is_empty() {
                return Ok(None);
            }
            // Apply only on a hit. The normal case is an empty tail.
            let tail = {
                let log = lock(&self.log);
                log.since_for_id(slice.unwrap_or(log.handed), uid)
            };
            let mut pending = Deletes::default();
            if !tail.is_empty() {
                // A pending update may take back one already applied.
                for at in docs.iter().filter_map(|&(d, _)| usize::try_from(d).ok()) {
                    if columns.deletes.soft.get(at) {
                        pending.soft.set(at, true);
                    }
                }
            }
            pending.apply(&tail, i32::MAX, terms, &cfg);
            if pending.by_query || columns.deletes.by_query {
                return Err(Error::LiveIdUnresolved);
            }
            for &(doc, _) in docs.iter().rev() {
                let at = usize::try_from(doc).expect("nonnegative posting");
                let applied = &columns.deletes;
                let soft = if tail.is_empty() { applied } else { &pending };
                if pending.hard.get(at)
                    || applied.hard.get(at)
                    || applied.added_soft.get(at)
                    || soft.soft.get(at)
                {
                    continue;
                }
                if let Some(hit) =
                    columns.root(&cfg, fields, doc, at, source.then_some(published))?
                {
                    return Ok(Some(hit));
                }
            }
            Ok(None)
        };
        let hash = super::id_filter::IdHash::of(uid);
        for (slot, filter) in self.slots.iter().zip(&self.id_filters) {
            // A slot is locked by its writer for each whole add: read it only
            // when its filter allows the ID (see `id_filter`).
            if !super::id_filter::read_lock(filter)
                .as_ref()
                .is_some_and(|f| f.may_hold(hash))
            {
                continue;
            }
            let d = read_slot(slot);
            if let Some(hit) = find(
                Terms::Buffer(&d.postings),
                &d.live,
                &d.explicit,
                None,
                Some(d.slice),
            )? {
                return Ok(Some(hit));
            }
        }
        let live = self.live_flushes();
        // Internal refresh retires the version map before external searches
        // release their older buffers. Read only what the internal reader lacks.
        // A forgotten commit has already advanced the release boundary.
        let from = reader_version
            .and_then(|v| live.commit(v).ok())
            .map_or(live.released, |c| c.held.max(live.released));
        for f in live
            .flushing
            .values()
            .rev()
            .chain(live.retained.range(from..).rev().map(|(_, f)| f))
        {
            if f.ids.as_ref().is_some_and(|ids| !ids.may_hold(hash)) {
                continue;
            }
            if let Some(hit) = find(
                f.terms(),
                &f.columns,
                &f.explicit,
                f.published_stored.as_deref(),
                None,
            )? {
                return Ok(Some(hit));
            }
        }
        Ok(None)
    }
}

impl LiveColumns {
    fn root(
        &self,
        cfg: &IndexingConfig,
        fields: &PackedFields,
        doc: i32,
        at: usize,
        // Read the source: from `Some` published segment, else the copy.
        source: Option<Option<&super::published_stored::PublishedStored>>,
    ) -> Result<Option<LiveId>> {
        let field = |name| cfg.field_by_name(name).map(|f| f.number);
        let names = ["_version", "_seq_no", "_primary_term"];
        let mut values = names.map(|name| self.doc_values.numeric(field(name)?, doc));
        // Published buffers and buffers without chunk columns retain packed fields.
        if values.iter().any(Option::is_none) {
            fields.for_each_range(at, at.saturating_add(1), |_, f| {
                values = version_fields(cfg, &f.doc_values);
                Ok(())
            })?;
        }
        // Nested children share the ID but have no primary term.
        let [Some(version), Some(seq_no), Some(primary_term)] = values else {
            return Ok(None);
        };
        let source = if let Some(published) = source {
            let n = field("_source");
            let stored = match published {
                Some(p) => Some(p.document(doc)?),
                None => self.stored.document(at),
            };
            stored.and_then(|stored| {
                stored.into_iter().find_map(|v| match v.value {
                    FieldValue::Binary(bytes) if Some(v.field_number) == n => Some(bytes),
                    _ => None,
                })
            })
        } else {
            None
        };
        Ok(Some(LiveId {
            version,
            seq_no,
            primary_term,
            source,
        }))
    }
}

fn version_fields(
    cfg: &IndexingConfig,
    dv: &[lucene_codecs::stored_fields::StoredField],
) -> [Option<i64>; 3] {
    ["_version", "_seq_no", "_primary_term"].map(|name| {
        let n = cfg.field_by_name(name)?.number;
        dv.iter().find_map(|v| match v.value {
            FieldValue::Long(x) if v.field_number == n => Some(x),
            _ => None,
        })
    })
}

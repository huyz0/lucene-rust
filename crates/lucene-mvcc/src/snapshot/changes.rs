//! What a snapshot's reader has to know of commits just after it.

use std::collections::HashMap;
use std::sync::Arc;

use lucene_search::index_searcher::IndexSearcher;
use lucene_search::multi_segment::OpenSegment;
use lucene_search::query::{BooleanQuery, Clause};
use lucene_util::fixed_bit_set::FixedBitSet;

use super::{matching, Bits, Part, Snapshot, Source};
use crate::chunks::Request;
use crate::sealed::Sealed;
use crate::versions::Mask;
use crate::{Result, Ts};

impl Snapshot {
    /// The newest commit after this snapshot and by `until` that changed the
    /// rows `filter` matches, or any row without one: that wrote a version
    /// it matches, or ended one. `None` when none did.
    ///
    /// For a database on several clocks. A commit up to the clocks' greatest
    /// difference after the snapshot may have been acknowledged before it was
    /// opened, so a reader that finds one starts again at a later timestamp.
    /// Of the commits by `until` those are considered whose
    /// [`crate::VersionedIndex::apply`] had returned when the snapshot was
    /// opened; later ones may be. A vector search or a best `k` depends on
    /// every row its filter matches, not only on its hits.
    ///
    /// # Errors
    /// As [`Self::search`] for `filter`, or what reading a segment fails
    /// with.
    pub fn changed_until(&self, until: Ts, filter: Option<&Clause>) -> Result<Option<Ts>> {
        let request = filter.map(|c| Request::new(&self.schema, c)).transpose()?;
        let mut newest = None;
        for part in &self.parts {
            let mut changed = part.changed(self.ts, until)?;
            // Only those that could raise it are worth a search.
            changed.retain(|_, ts| Some(*ts) > newest);
            if let (Some(clause), Some(request), false) = (filter, &request, changed.is_empty()) {
                let of = mask(&changed, part.mask.len);
                let matched = match &part.source {
                    Source::Buffer(b) => matching(&self.schema, b, &of, clause, request)?,
                    Source::Sealed(s) => matching_sealed(s, &of, clause, request)?,
                };
                changed.retain(|doc, _| {
                    let doc = usize::try_from(*doc).unwrap_or(usize::MAX);
                    doc < matched.len() && matched.get(doc)
                });
            }
            newest = newest.max(changed.into_values().max());
        }
        Ok(newest)
    }
}

impl Part {
    /// Its documents that began or ended after `from` and by `until`, and
    /// when, the later of the two.
    fn changed(&self, from: Ts, until: Ts) -> Result<HashMap<u32, Ts>> {
        match &self.source {
            Source::Buffer(b) => Ok(b.versions.changed(from, until, self.mask.len)),
            Source::Sealed(s) => {
                let mut changed = s.versions.changed(from, until, self.mask.len);
                for (doc, begin) in s.later(from)? {
                    if begin <= until {
                        changed.entry(doc).or_insert(begin);
                    }
                }
                Ok(changed)
            }
        }
    }
}

/// The documents `changed` names, of `len`.
fn mask(changed: &HashMap<u32, Ts>, len: usize) -> Mask {
    let mut bits = FixedBitSet::new(len);
    for doc in changed.keys().filter_map(|doc| usize::try_from(*doc).ok()) {
        if doc < len {
            // FBS: `doc < len`, the bits it was made with.
            bits.set(doc);
        }
    }
    Mask {
        visible: bits.cardinality(),
        bits: Arc::new(bits),
        len,
        totals: Vec::new(),
    }
}

/// The documents of `sealed` that `mask` shows and `clause` matches.
fn matching_sealed(
    sealed: &Sealed,
    mask: &Mask,
    clause: &Clause,
    request: &Request,
) -> Result<FixedBitSet> {
    let mut opened = sealed.reader.open_segments()?;
    if request.points.is_some() {
        opened.open_points()?;
    }
    let segments: Vec<OpenSegment<'_>> = opened
        .as_open_segments()
        .into_iter()
        .map(|segment| OpenSegment {
            live_docs: Some(&*mask.bits),
            ..segment
        })
        .collect();
    let mut query = BooleanQuery::new();
    query.filter.push(clause.clone());
    let mut bits = Bits(FixedBitSet::new(mask.len));
    let norms = vec![None; segments.len()];
    IndexSearcher::new(&segments, &norms)?.search_collector(&query, &mut bits)?;
    Ok(bits.0)
}

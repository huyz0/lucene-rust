//! A published buffer's terms and postings, read from the segment it was
//! flushed as.
//!
//! Once a buffer is published its segment holds the same terms over the same
//! document numbers, so live search reads the segment's dictionary and
//! postings, as a segment reader does, and the buffer's postings go. The
//! field statistics are the buffer's own, taken at the publish: a view
//! reports them for the documents it reads, which are all of them.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use lucene_codecs::blocktree::{self, BlockTreeFields, FieldTerms, SharedBytes};
use lucene_codecs::field_infos::IndexOptions;
use lucene_codecs::per_field_postings;
use lucene_codecs::postings::{self, DocInput, PayInput, PosInput};
use lucene_store::{Directory, Input};

use crate::compound_reader::CompoundReader;
use crate::index_writer::pending_postings::{LiveFieldStats, LiveTerm, PendingPostings};
use crate::index_writer::{postings_file_base, Error, Result};
use crate::segment_info;
use crate::segment_infos::SegmentCommitInfo;

/// The term dictionary and postings files of a published segment, opened
/// and validated once.
pub(in crate::concurrent_writer) struct PublishedTerms {
    fields: BlockTreeFields,
    /// Field names by number: the segment's numbers, which are the writer's.
    names: HashMap<i32, String>,
    doc: Option<Input>,
    pos: Option<Input>,
    pay: Option<Input>,
    /// The buffer's statistics by field number.
    stats: HashMap<i32, LiveFieldStats>,
}

impl PublishedTerms {
    /// Opens the postings of `sci`, the segment a buffer of `max_doc`
    /// documents was published as, in the buffer's order. `None` when they
    /// are written by more than one postings format, or by one of another
    /// project's: the buffer's postings are then kept. Fails when a field's
    /// term count, document frequencies or document count differ from the
    /// buffer's `postings`.
    pub(in crate::concurrent_writer) fn open(
        dir: &dyn Directory,
        sci: &SegmentCommitInfo,
        max_doc: i32,
        postings: &PendingPostings,
    ) -> Result<Option<Self>> {
        let name = sci.segment_name.as_str();
        let si = segment_info::parse_for_commit(&dir.open(&format!("{name}.si"))?, sci)?;
        if si.doc_count != max_doc {
            return Err(Error::LiveSearch(format!(
                "segment {name} holds {} documents, its buffer {max_doc}",
                si.doc_count
            )));
        }
        let compound = if si.is_compound_file {
            Some(CompoundReader::open(dir, name, &sci.segment_id)?)
        } else {
            None
        };
        let (seg_dir, files): (&dyn Directory, Vec<String>) = match &compound {
            Some(c) => (c, c.member_files()),
            None => (dir, si.files.clone()),
        };
        let stats = postings.live_stats_all();
        let own = crate::field_updates::read_current_field_infos(seg_dir, sci, &files)?;
        let names: HashMap<i32, String> = own
            .fields
            .iter()
            .filter(|f| f.index_options != IndexOptions::None)
            .map(|f| (f.number, f.name.clone()))
            .collect();
        let (fields, doc, pos, pay) = if per_field_postings::has_postings_files(&files) {
            let groups = per_field_postings::group_suffixes(&files, name);
            if groups.len() > 1
                || groups.iter().any(|s| {
                    per_field_postings::is_foreign_format(per_field_postings::format_of_suffix(s))
                })
            {
                return Ok(None);
            }
            let (seg, suffix) = postings_file_base(&files, name);
            let open = |ext: &str| seg_dir.open(&format!("{seg}.{ext}"));
            let present = |ext: &str| files.contains(&format!("{seg}.{ext}"));
            let field_infos = lucene_codecs::field_infos::FieldInfos {
                fields: own
                    .fields
                    .into_iter()
                    .filter(|f| f.index_options != IndexOptions::None)
                    .collect(),
            };
            let tim: SharedBytes = Arc::new(open("tim")?);
            let tip: SharedBytes = Arc::new(open("tip")?);
            let fields = blocktree::open_shared(
                tim,
                tip,
                &open("tmd")?,
                &field_infos,
                &sci.segment_id,
                &suffix,
                max_doc,
            )?;
            let doc = present("doc").then(|| open("doc")).transpose()?;
            let pos = present("pos").then(|| open("pos")).transpose()?;
            let pay = present("pay").then(|| open("pay")).transpose()?;
            if let Some(d) = &doc {
                DocInput::open(d, &sci.segment_id, &suffix)?;
            }
            if let Some(p) = &pos {
                PosInput::open(p, &sci.segment_id, &suffix)?;
            }
            if let Some(p) = &pay {
                PayInput::open(p, &sci.segment_id, &suffix)?;
            }
            (fields, doc, pos, pay)
        } else {
            (BlockTreeFields::empty(), None, None, None)
        };
        let terms = PublishedTerms {
            fields,
            names,
            doc,
            pos,
            pay,
            stats,
        };
        for (number, s) in &terms.stats {
            let same = terms.field(*number).is_some_and(|f| {
                f.num_terms == s.num_terms
                    && f.sum_doc_freq == s.sum_doc_freq
                    && f.doc_count == s.doc_count
            });
            if !same {
                return Err(Error::LiveSearch(format!(
                    "segment {name} disagrees with its buffer on field {number}'s terms"
                )));
            }
        }
        Ok(Some(terms))
    }

    /// Every field's statistics, by number.
    pub(in crate::concurrent_writer) fn stats_all(&self) -> HashMap<i32, LiveFieldStats> {
        self.stats.clone()
    }

    /// Whether some document gave field `number` a term.
    pub(in crate::concurrent_writer) fn has_field(&self, number: i32) -> bool {
        self.stats.contains_key(&number)
    }

    /// Whether field `number` is `_id`.
    pub(in crate::concurrent_writer) fn is_id(&self, number: i32) -> bool {
        self.names.get(&number).is_some_and(|n| n == "_id")
    }

    fn field(&self, number: i32) -> Option<&FieldTerms> {
        self.fields.field(self.names.get(&number)?)
    }

    fn doc_in(&self) -> Option<DocInput<'_>> {
        self.doc.as_deref().map(DocInput::validated)
    }

    /// `term`'s `(doc, freq)` pairs of the documents in `range`, doc
    /// ascending, onto `out`; frequency 1 for a field without them, as a
    /// buffer gives.
    pub(in crate::concurrent_writer) fn docs_of(
        &self,
        number: i32,
        term: &[u8],
        range: Range<i32>,
        out: &mut Vec<(i32, i32)>,
    ) -> Result<()> {
        let Some(field) = self.field(number) else {
            return Ok(());
        };
        let Some(found) = field.seek_term_state(term)? else {
            return Ok(());
        };
        let freqs = field.index_options() != IndexOptions::Docs;
        // Neither impacts nor, without them, frequencies: what a buffer reads.
        let flags = if freqs {
            postings::PostingsFlags::FreqsNoImpacts
        } else {
            postings::PostingsFlags::DocsOnly
        };
        let p = field.postings_for_with_flags(&found, self.doc_in().as_ref(), flags)?;
        let at = p.docs.partition_point(|&d| d < range.start);
        for (i, &doc) in p.docs.iter().enumerate().skip(at) {
            if doc >= range.end {
                break;
            }
            let freq = if freqs {
                p.freqs.get(i).copied().unwrap_or(1)
            } else {
                1
            };
            out.push((doc, freq));
        }
        Ok(())
    }

    /// The terms of field `number` that `matches` takes, ascending.
    pub(in crate::concurrent_writer) fn matching(
        &self,
        number: i32,
        matches: impl Fn(&[u8]) -> bool,
    ) -> Vec<Vec<u8>> {
        let Some(field) = self.field(number) else {
            return Vec::new();
        };
        let mut terms = field.iter();
        let mut out = Vec::new();
        while let Some((t, _)) = terms.next() {
            if matches(t) {
                out.push(t.to_vec());
            }
        }
        out
    }

    /// [`crate::index_writer::pending_postings::FieldRuns::live_term`] read
    /// from the segment: with `positions`, and a field that indexes them,
    /// every document before `docs.end` with its occurrences; else the
    /// documents in `docs`.
    pub(in crate::concurrent_writer) fn term(
        &self,
        number: i32,
        term: &[u8],
        positions: bool,
        docs: Range<i32>,
    ) -> Result<Option<LiveTerm>> {
        let Some(field) = self.field(number) else {
            return Ok(None);
        };
        let options = field.index_options();
        if !(positions && options.subsumes_positions()) {
            let Some(_) = field.seek_term_state(term)? else {
                return Ok(None);
            };
            let mut out = LiveTerm {
                term: term.to_vec(),
                ..LiveTerm::default()
            };
            self.docs_of(number, term, docs, &mut out.docs)?;
            return Ok(Some(out));
        }
        let Some(found) = field.seek_term_state(term)? else {
            return Ok(None);
        };
        let p = field.postings_for_with_flags(
            &found,
            self.doc_in().as_ref(),
            postings::PostingsFlags::FreqsNoImpacts,
        )?;
        let pos_bytes = self
            .pos
            .as_deref()
            .ok_or_else(|| Error::LiveSearch("a positions field without .pos".into()))?;
        let pay = self.pay.as_deref().map(PayInput::validated);
        let occurrences = postings::read_occurrences_flat(
            &PosInput::validated(pos_bytes),
            pay.as_ref(),
            found.meta,
            &p.freqs,
            found.stats.total_term_freq,
            options,
            field.has_payloads(),
        )?;
        let offsets = options.subsumes_offsets();
        let payloads = field.has_payloads();
        let mut out = LiveTerm {
            term: term.to_vec(),
            ..LiveTerm::default()
        };
        for (i, &doc) in p.docs.iter().enumerate() {
            if doc >= docs.end {
                break;
            }
            let o = occurrences
                .document(i)
                .ok_or_else(|| Error::LiveSearch("published occurrences out of step".into()))?;
            out.docs.push((doc, p.freqs.get(i).copied().unwrap_or(1)));
            out.positions.extend_from_slice(o.positions);
            if offsets {
                out.offsets.extend(
                    o.start_offsets
                        .iter()
                        .copied()
                        .zip(o.end_offsets.iter().copied()),
                );
            }
            if payloads {
                out.payload_lengths.extend_from_slice(o.payload_lengths);
                out.payload_bytes.extend_from_slice(o.payload_bytes);
            }
            out.ends
                .push(u32::try_from(out.positions.len()).unwrap_or(u32::MAX));
        }
        Ok(Some(out))
    }
}

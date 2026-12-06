use super::*;

/// `PerFieldPostingsFormat.FieldsReader` for a segment with more than one
/// postings format ([`per_field_postings::open_groups`]): every format's
/// dictionary as one, and every format's `.doc`/`.pos`/`.pay` concatenated
/// -- so the one `DocInput` every consumer of a segment holds serves every
/// field. The copy is paid only by multi-format segments.
pub(super) fn open_per_field_postings(
    dir: &dyn Directory,
    compound: Option<&CompoundArchive>,
    files: &[String],
    suffixes: &[String],
    field_infos: &FieldInfos,
    segment_id: &[u8; ID_LENGTH],
    doc_count: i32,
) -> Result<PostingsFiles> {
    let mut opened = Vec::with_capacity(suffixes.len());
    for suffix in suffixes {
        let open = |ext: &str| open_segment_file(dir, compound, files, &format!("_{suffix}{ext}"));
        let format = per_field_postings::format_of_suffix(suffix);
        let extensions = per_field_postings::dictionary_extensions(format);
        let mut dictionary = Vec::with_capacity(extensions.len());
        for ext in extensions {
            match open(&format!(".{ext}"))? {
                Some(bytes) => dictionary.push(bytes),
                None if !per_field_postings::dictionary_file_required(format, ext) => {
                    dictionary.push(std::sync::Arc::new(lucene_store::Input::Owned(Vec::new())));
                }
                None => {
                    return Err(Error::PartialBlockTreeFiles {
                        segment: format!("{suffix} of a per-field segment"),
                        found: dictionary.len(),
                    })
                }
            }
        }
        opened.push((
            suffix,
            dictionary,
            open(".doc")?,
            open(".pos")?,
            open(".pay")?,
        ));
    }
    let groups: Vec<per_field_postings::GroupFiles<'_>> = opened
        .iter()
        .map(
            |(suffix, dictionary, doc, pos, pay)| per_field_postings::GroupFiles {
                suffix,
                dictionary: dictionary.iter().map(|d| &***d).collect(),
                doc: doc.as_deref().map(|d| &**d),
                pos: pos.as_deref().map(|d| &**d),
                pay: pay.as_deref().map(|d| &**d),
            },
        )
        .collect();
    // Every group's `.tim`/`.tip` as opened (a mapping, or a compound
    // member's slice), so the combined dictionary navigates them in place.
    let shared: Vec<Option<[lucene_codecs::blocktree::SharedBytes; 2]>> = opened
        .iter()
        .map(|(_, dictionary, ..)| match &dictionary[..] {
            [tim, tip, ..] => Some([tim.clone() as _, tip.clone() as _]),
            _ => None,
        })
        .collect();
    let combined = per_field_postings::open_groups_shared(
        &groups,
        &shared,
        field_infos,
        segment_id,
        doc_count,
    )?;
    let owned = |bytes: Vec<u8>| (!bytes.is_empty()).then(|| Arc::new(Input::Owned(bytes)));
    let postings_files = opened
        .iter()
        .flat_map(|(suffix, dictionary, doc, pos, pay)| {
            // A footerless dictionary (`RAMOnly`'s token) has nothing to check.
            let checksummed = per_field_postings::dictionary_extensions(
                per_field_postings::format_of_suffix(suffix),
            )
            .iter()
            .all(|ext| {
                !per_field_postings::is_unchecksummed_dictionary_file(&format!("_{suffix}.{ext}"))
            });
            dictionary
                .iter()
                .filter(move |_| checksummed)
                .cloned()
                .chain(
                    [doc.clone(), pos.clone(), pay.clone()]
                        .into_iter()
                        .flatten(),
                )
        })
        .collect();
    Ok((
        Arc::new(combined.fields),
        suffixes[0].clone(),
        owned(combined.doc),
        owned(combined.pos),
        owned(combined.pay),
        postings_files,
    ))
}

// `DirectoryReader::open_segments`: a cold reader's first search fetches
// every segment's postings ends at once, then validates them.

impl DirectoryReader {
    /// Disables query-result caching for every segment core held by this
    /// reader. Sort columns, fielddata, and collapse caches still apply.
    ///
    /// Call at open for an index that opted out, before sharing its reader.
    /// Views and reopens sharing those segment cores inherit the opt-out.
    /// A new core must receive the policy when it is opened.
    pub fn disable_query_caching(&self) {
        for segment in &self.segments {
            segment.query_cache.disable_query_results();
        }
    }

    /// Opens the per-segment `DocInput`/`PosInput`/`PayInput` values needed
    /// to build `OpenSegment`s. It is a separate call from
    /// [`OpenedSegments::as_open_segments`] because the inputs it returns
    /// own the validated postings that the borrowed segments point into.
    pub fn open_segments(&self) -> Result<OpenedSegments<'_>> {
        let mut doc_ins = Vec::with_capacity(self.segments.len());
        let mut pos_ins = Vec::with_capacity(self.segments.len());
        let mut pay_ins = Vec::with_capacity(self.segments.len());
        self.prefetch_postings_ends();
        for seg in &self.segments {
            if let Some(core) = &seg.simpletext {
                core.search_doc_values(&seg.segment_id)?;
                let forms = core.search_postings(&seg.segment_id)?;
                doc_ins.push(forms.doc.as_deref().map(DocInput::validated));
                pos_ins.push(forms.pos.as_deref().map(PosInput::validated));
                pay_ins.push(forms.pay.as_deref().map(PayInput::validated));
                continue;
            }
            // Validated the first time; each search after touches neither end
            // of the files (six cache lines a segment a search, all misses on
            // a busy node).
            let (doc_in, pos_in, pay_in) = seg.postings_inputs()?;
            doc_ins.push(doc_in);
            pos_ins.push(pos_in);
            pay_ins.push(pay_in);
        }
        Ok(OpenedSegments {
            readers: &self.segments,
            doc_ins,
            pos_ins,
            pay_ins,
            points_ins: Vec::new(),
        })
    }

    /// The bytes [`SegmentReader::postings_inputs`] validates the first time
    /// (each postings file's header and footer), of every segment not yet
    /// validated, announced to [`lucene_store::prefetch`] at once: a first
    /// search over a cold shard read by range then fetches them in one round
    /// trip instead of one a segment. A prefetch that fails is ignored; the
    /// validation reads the bytes itself and reports any error.
    fn prefetch_postings_ends(&self) {
        use std::sync::atomic::Ordering;
        let mut ranges: Vec<&[u8]> = Vec::new();
        for seg in &self.segments {
            if seg.simpletext.is_some() || seg.postings_validated.load(Ordering::Acquire) {
                continue;
            }
            for buf in [&seg.doc_buf, &seg.pos_buf, &seg.pay_buf]
                .into_iter()
                .flatten()
            {
                let bytes: &[u8] = buf;
                if !lucene_store::is_prefetchable(bytes) {
                    continue;
                }
                let head = bytes.len().min(POSTINGS_HEADER_PREFETCH);
                ranges.push(&bytes[..head]);
                let tail = bytes
                    .len()
                    .saturating_sub(lucene_store::codec_util::FOOTER_LENGTH);
                ranges.push(&bytes[tail..]);
            }
        }
        if !ranges.is_empty() {
            let _ = lucene_store::prefetch(&ranges);
        }
    }
}

/// The leading bytes of a postings file [`DirectoryReader::open_segments`]
/// prefetches for its header check: past any header (magic, codec name,
/// version, segment id and suffix), a page fetch covers the rest.
const POSTINGS_HEADER_PREFETCH: usize = 128;

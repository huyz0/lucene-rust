//! Prefix-scoped parent IDs (OpenSearch #23229). A sorted dictionary
//! contains one contiguous range for a byte prefix. Translate only that
//! range and subtract its local start before indexing either side.
use crate::directory_reader::DirectoryReader;
use crate::global_ords::{keyword_column, store_err};
use crate::index_searcher::IndexSearcher;
use crate::ordinal_map::{OrdinalMap, TermCursor};
use crate::reader::exitable::QueryTimeout;
use crate::{Error, Result};
use lucene_codecs::terms_dict::TermsDict;
use std::sync::{Arc, Mutex};

#[derive(Debug)]
struct Entry {
    field: String,
    prefix: Vec<u8>,
    map: Arc<OrdinalMap>,
}

/// One hot scope per immutable reader. Never retain an unbounded set of request keys.
#[derive(Debug, Default)]
pub(crate) struct Cache(Mutex<Option<Entry>>);

struct Range<'a> {
    dict: Option<TermsDict<'a>>,
    next: i64,
    prefix: &'a [u8],
    timeout: Option<&'a dyn QueryTimeout>,
    cancelled: bool,
}

impl TermCursor for Range<'_> {
    fn next_term(&mut self) -> lucene_store::Result<Option<&[u8]>> {
        let Some(dict) = &mut self.dict else {
            return Ok(None);
        };
        if self.next >= dict.size() {
            return Ok(None);
        }
        if self.next % 256 == 0 && self.timeout.is_some_and(|t| t.should_exit()) {
            self.cancelled = true;
            return Err(lucene_store::Error::IllegalArgument(
                "join cancelled".into(),
            ));
        }
        let term = dict.lookup_ord(self.next)?;
        self.next = self.next.saturating_add(1);
        Ok(term.starts_with(self.prefix).then_some(term))
    }
}

fn cancelled() -> Error {
    Error::ExitingReader("scoped join cancelled".into())
}

pub(super) fn map(
    searcher: &IndexSearcher<'_, '_>,
    reader: Option<&DirectoryReader>,
    field: &str,
    prefix: &[u8],
) -> Result<Arc<OrdinalMap>> {
    if prefix.is_empty() {
        return Err(Error::IllegalArgument(
            "scope_prefix must be nonempty".into(),
        ));
    }
    let timeout = searcher.timeout().map(Arc::as_ref);
    let check = || {
        if timeout.is_some_and(|t| t.should_exit()) {
            Err(cancelled())
        } else {
            Ok(())
        }
    };
    check()?;
    let leaves = searcher.segments();
    if let Some(r) = reader {
        if !leaves.iter().map(|s| s.reader.map(std::ptr::from_ref)).eq(r
            .segment_readers()
            .iter()
            .map(|r| Some(std::ptr::from_ref(r))))
        {
            return Err(Error::IllegalArgument("scoped join reader mismatch".into()));
        }
        if let Some(hit) = r
            .ordinals
            .scoped
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .filter(|e| e.field == field && e.prefix == prefix)
        {
            return Ok(hit.map.clone());
        }
    }
    // No lock during dictionary I/O, and no publication on error.
    let mut ranges = Vec::with_capacity(leaves.len());
    let mut starts = Vec::with_capacity(leaves.len());
    for leaf in leaves {
        check()?;
        let r = leaf
            .reader
            .ok_or_else(|| Error::IllegalArgument("join requires a reader".into()))?;
        let mut next = 0;
        let dict = if let Some((_, data, entry)) = keyword_column(r, field)? {
            if entry.mask.is_some() {
                return Err(Error::IllegalArgument(
                    "scoped join requires an unmasked key".into(),
                ));
            }
            let mut d = TermsDict::open(data, entry).map_err(store_err)?;
            d.seek_ceil(prefix).map_err(store_err)?;
            next = d.ord();
            Some(d)
        } else {
            None
        };
        starts.push(
            usize::try_from(next).map_err(|_| Error::IllegalState("invalid scope start".into()))?,
        );
        ranges.push(Range {
            dict,
            next,
            prefix,
            timeout,
            cancelled: false,
        });
    }
    let mut refs: Vec<&mut dyn TermCursor> = ranges
        .iter_mut()
        .map(|r| r as &mut dyn TermCursor)
        .collect();
    let built = OrdinalMap::build_streaming(&mut refs);
    if ranges.iter().any(|r| r.cancelled) {
        return Err(cancelled());
    }
    let mut built = built.map_err(store_err)?;
    check()?;
    built.join_starts = Some(starts);
    let map = Arc::new(built);
    if let Some(r) = reader {
        // The payload is at most 20 bytes per input ordinal plus leaf metadata.
        let count: usize = (0..map.segment_count())
            .filter_map(|i| map.segment_ords(i))
            .map(<[i64]>::len)
            .sum();
        if count <= 400_000 && leaves.len() <= 4096 && prefix.len() <= 4096 && field.len() <= 4096 {
            *r.ordinals
                .scoped
                .0
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(Entry {
                field: field.into(),
                prefix: prefix.into(),
                map: map.clone(),
            });
        }
    }
    Ok(map)
}

//! Reading a global ordinal's term back for a result.

use super::*;
use lucene_codecs::terms_dict::TermsDict;

/// A global ordinal's term, read from the first segment holding it.
pub(super) struct TermLookup<'r> {
    readers: &'r [SegmentReader],
    /// Per field, each segment's dictionary once opened (`None` inside: the
    /// segment has none).
    dicts: FastMap<String, Vec<Option<Option<TermsDict<'r>>>>>,
}

impl<'r> TermLookup<'r> {
    pub(super) fn new(readers: &'r [SegmentReader]) -> Self {
        TermLookup {
            readers,
            dicts: FastMap::default(),
        }
    }

    pub(super) fn term(&mut self, global: &GlobalOrds, field: &str, g: i64) -> Result<Vec<u8>> {
        self.with_term(global, field, g, <[u8]>::to_vec)
    }

    /// `f` of global ordinal `g`'s term as the field shows it (`lookupOrd`: masked, when the
    /// field is), read in place. For everything that is emitted, hashed or compared the way
    /// Lucene compares looked-up values.
    pub(super) fn with_term<T>(
        &mut self,
        global: &GlobalOrds,
        field: &str,
        g: i64,
        f: impl FnOnce(&[u8]) -> T,
    ) -> Result<T> {
        self.read_term(global, field, g, false, f)
    }

    /// `f` of global ordinal `g`'s term as stored, whatever the mask: what `lookupTerm` and a
    /// `TermsEnum` compare by. Never for emitting.
    pub(super) fn with_raw_term<T>(
        &mut self,
        global: &GlobalOrds,
        field: &str,
        g: i64,
        f: impl FnOnce(&[u8]) -> T,
    ) -> Result<T> {
        self.read_term(global, field, g, true, f)
    }

    pub(super) fn read_term<T>(
        &mut self,
        global: &GlobalOrds,
        field: &str,
        g: i64,
        raw: bool,
        f: impl FnOnce(&[u8]) -> T,
    ) -> Result<T> {
        let (Some(seg), Some(ord)) = (global.first_segment(g), global.first_segment_ord(g)) else {
            return Err(lucene_search::Error::TermsAggType(format!(
                "{field}: global ordinal {g} has no segment"
            )));
        };
        let readers = self.readers;
        if !self.dicts.contains_key(field) {
            self.dicts.insert(field.to_string(), Vec::new());
        }
        let per_segment = self.dicts.get_mut(field).expect("just inserted");
        if per_segment.len() <= seg {
            per_segment.resize_with(seg + 1, || None);
        }
        let slot = &mut per_segment[seg];
        if slot.is_none() {
            *slot = Some(match readers.get(seg) {
                Some(r) => lucene_search::global_ords::open_ords(r, field)?.1,
                None => None,
            });
        }
        let Some(Some(dict)) = slot.as_mut() else {
            return Err(lucene_search::Error::TermsAggType(format!(
                "{field}: segment {seg} has no dictionary"
            )));
        };
        let to_error = |e| lucene_search::Error::from(lucene_codecs::doc_values::Error::from(e));
        Ok(f(if raw {
            dict.raw_term_at(ord).map_err(to_error)?
        } else {
            dict.lookup_ord(ord).map_err(to_error)?
        }))
    }
}

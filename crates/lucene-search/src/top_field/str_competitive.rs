//! Which documents can still compete under a keyword key
//! (`TermOrdValComparator`'s `CompetitiveState`).

use super::*;

impl StrCompetitive<'_> {
    /// No further document competes.
    fn settle(&mut self) {
        self.iter = Iter::Docs {
            docs: Vec::new(),
            next: 0,
            doc: -1,
        };
    }
}

impl<'a> LeafStr<'a> {
    /// `updateCompetitiveIterator`: the ordinals that can still compete,
    /// from the top (search after) to the bottom, or nothing while missing
    /// values still compete.
    pub(super) fn update_competitive(&mut self, c: &Comparator) -> Result<()> {
        let Some(st) = c.strs.as_deref() else {
            return Ok(());
        };
        let Some(comp) = self.competitive.as_ref() else {
            return Ok(());
        };
        if !c.hits_threshold_reached || st.bottom_slot.is_none() {
            return Ok(());
        }
        let dense = comp.dense;
        let missing_last = self.missing_ord == i32::MAX;
        let value_count = self.value_count();
        let single = c.single_sort;
        let top_set = st.top.is_some();
        let (min_ord, max_ord): (i64, i64) = if !c.field.reverse {
            let min_ord = if top_set {
                if self.top_same_reader {
                    i64::from(self.top_ord)
                } else {
                    i64::from(self.top_ord) + 1
                }
            } else if missing_last || dense {
                0
            } else {
                -1
            };
            let max_ord = if self.bottom_ord == self.missing_ord {
                if single {
                    value_count - 1
                } else {
                    i64::from(i32::MAX)
                }
            } else if self.bottom_same_reader && single {
                i64::from(self.bottom_ord) - 1
            } else {
                i64::from(self.bottom_ord)
            };
            (min_ord, max_ord)
        } else {
            let min_ord = if self.bottom_ord == self.missing_ord {
                if single {
                    0
                } else {
                    -1
                }
            } else if self.bottom_same_reader {
                i64::from(self.bottom_ord) + i64::from(single)
            } else {
                i64::from(self.bottom_ord) + 1
            };
            let max_ord = if top_set {
                i64::from(self.top_ord)
            } else if !missing_last || dense {
                value_count - 1
            } else {
                i64::from(i32::MAX)
            };
            (min_ord, max_ord)
        };
        // Beyond `TermOrdValComparator`, which skips nothing here: a full
        // queue of documents without a value, when those sort first, is
        // beaten by no later document.
        let missing_first = c.field.reverse == missing_last;
        if single
            && !top_set
            && missing_first
            && self.bottom_same_reader
            && self.bottom_ord == self.missing_ord
        {
            if let Some(comp) = self.competitive.as_mut() {
                comp.settle();
            }
            return Ok(());
        }
        if min_ord == -1 || max_ord == i64::from(i32::MAX) {
            // Missing values still compete: nothing can be skipped yet.
            return Ok(());
        }
        self.update_state(min_ord, max_ord)
    }

    /// `getValueCount`.
    fn value_count(&self) -> i64 {
        self.dict.as_ref().map_or(0, Dict::size)
    }

    /// `CompetitiveState.update(minOrd, maxOrd)`.
    fn update_state(&mut self, min_ord: i64, max_ord: i64) -> Result<()> {
        let Some(comp) = self.competitive.as_mut() else {
            return Ok(());
        };
        if let Some(sk) = comp.skipper.as_mut() {
            // `SkipperBasedCompetitiveState.update`.
            if let Iter::Adaptive(a) = &comp.iter {
                sk.state = a.state;
            }
            if sk.state == SkipState::Disabled || (min_ord, max_ord) == sk.prev {
                return Ok(());
            }
            sk.prev = (min_ord, max_ord);
            comp.iter = Iter::Adaptive(Box::new(AdaptiveSkip {
                inner: SkipIter {
                    skipper: lucene_codecs::doc_values::DocValuesSkipper::new(sk.index),
                    min: min_ord,
                    max: max_ord,
                    doc: -1,
                },
                state: sk.state,
                block_end_doc: -1,
                boundary_crossings: 0,
                max_doc: comp.max_doc,
                doc: -1,
            }));
            return Ok(());
        }
        let Some((terms, doc_in)) = comp.postings else {
            // `EmptyCompetitiveState`.
            comp.settle();
            return Ok(());
        };
        let size = (max_ord - min_ord + 1).max(0);
        if size > MAX_COMPETITIVE_TERMS {
            if !comp.dense && !comp.docs_with_field_set {
                comp.docs_with_field_set = true;
                comp.iter = comp.with_value.iter(comp.max_doc)?;
            }
            return Ok(());
        }
        if !comp.initialized {
            comp.initialized = true;
            let mut legs = Vec::with_capacity(size as usize);
            let mut doc_freqs = Vec::with_capacity(size as usize);
            if size > 0 {
                // `init`: the doc-values term of `minOrd`, found in the terms
                // index, and the next `size - 1` terms after it.
                let dict = self.dict.as_mut().ok_or(SortError::Ordinal(min_ord))?;
                let min_term = dict.lookup_ord(min_ord)?;
                let mut te = terms.iter();
                let pe = |e| crate::Error::from(e);
                if te.try_seek_ceil(&min_term).map_err(pe)? != crate::blocktree::SeekStatus::Found {
                    return Err(SortError::TermsIndex(min_term).into());
                }
                let mut ord = min_ord;
                loop {
                    let seeked = te
                        .try_seeked_term()
                        .map_err(pe)?
                        .ok_or_else(|| SortError::TermsIndex(min_term.clone()))?;
                    let cursor = terms
                        .lazy_postings_for(&seeked, doc_in, PostingsFlags::DocsOnly)
                        .map_err(pe)?;
                    legs.push((cursor, ord as i32));
                    doc_freqs.push(i64::from(seeked.stats.doc_freq));
                    if ord == max_ord {
                        break;
                    }
                    ord += 1;
                    if te.try_next_term().map_err(pe)?.is_none() {
                        return Err(SortError::TermsIndex(min_term).into());
                    }
                }
            }
            let hi = legs.len();
            let mut u = Union {
                legs,
                doc_freqs,
                cost: 0,
                lo: 0,
                hi,
                heap: Vec::with_capacity(hi),
                doc: -1,
            };
            u.rebuild();
            comp.iter = Iter::Union(Box::new(u));
            return Ok(());
        }
        if let Iter::Union(u) = &mut comp.iter {
            if (size as usize) < u.hi - u.lo {
                // One or more ordinals left the range.
                while u.lo < u.hi && i64::from(u.legs[u.lo].1) < min_ord {
                    u.lo += 1;
                }
                while u.lo < u.hi && i64::from(u.legs[u.hi - 1].1) > max_ord {
                    u.hi -= 1;
                }
                u.rebuild();
            }
        }
        Ok(())
    }
}

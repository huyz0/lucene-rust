//! One field's norms as a writer buffers them: the values it holds, a byte
//! each while every one fits, and the documents that have one only when some
//! document does not -- `NormValuesWriter`'s packed values and
//! `DocsWithFieldSet`. A schema of many fields that few documents carry
//! costs what its documents hold, not `fields * documents`.

/// See the module doc. Filled by [`NormsColumn::push`] in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormsColumn {
    /// The documents with a norm, ascending; `None` while they are
    /// `0..len`.
    docs: Option<Vec<i32>>,
    values: Values,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Values {
    Bytes(Vec<i8>),
    Longs(Vec<i64>),
}

impl Default for NormsColumn {
    fn default() -> Self {
        Self {
            docs: None,
            values: Values::Bytes(Vec::new()),
        }
    }
}

impl NormsColumn {
    /// An empty column with room for `docs` documents.
    pub fn with_capacity(docs: usize) -> Self {
        Self {
            docs: None,
            values: Values::Bytes(Vec::with_capacity(docs)),
        }
    }

    /// Adds document `doc`'s norm. Documents arrive in ascending order; the
    /// newest one again replaces its norm.
    pub fn push(&mut self, doc: i32, norm: i64) {
        let len = self.len();
        let next = i32::try_from(len).unwrap_or(i32::MAX);
        let newest = match &self.docs {
            Some(docs) => docs.last().copied(),
            None => next.checked_sub(1).filter(|&d| d >= 0),
        };
        debug_assert!(newest.is_none_or(|d| d <= doc), "norms out of order");
        if newest == Some(doc) {
            self.pop_value();
        } else if let Some(docs) = &mut self.docs {
            docs.push(doc);
        } else if doc != next {
            let mut docs: Vec<i32> = (0..next).collect();
            docs.push(doc);
            self.docs = Some(docs);
        }
        self.push_value(norm);
    }

    fn pop_value(&mut self) {
        match &mut self.values {
            Values::Bytes(v) => {
                v.pop();
            }
            Values::Longs(v) => {
                v.pop();
            }
        }
    }

    fn push_value(&mut self, norm: i64) {
        if let Values::Bytes(v) = &mut self.values {
            if let Ok(b) = i8::try_from(norm) {
                v.push(b);
                return;
            }
            self.values = Values::Longs(v.iter().map(|&b| i64::from(b)).collect());
        }
        if let Values::Longs(v) = &mut self.values {
            v.push(norm);
        }
    }

    /// The column of one optional norm per document.
    pub fn from_options(norms: impl IntoIterator<Item = Option<i64>>) -> Self {
        let mut column = Self::default();
        for (doc, norm) in (0i32..).zip(norms) {
            if let Some(norm) = norm {
                column.push(doc, norm);
            }
        }
        column
    }

    /// How many documents have a norm.
    pub fn len(&self) -> usize {
        match &self.values {
            Values::Bytes(v) => v.len(),
            Values::Longs(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The documents with a norm, or `None` for `0..len`.
    pub(super) fn docs(&self) -> Option<&[i32]> {
        self.docs.as_deref()
    }

    /// The `at`-th value.
    #[inline]
    fn value(&self, at: usize) -> Option<i64> {
        match &self.values {
            Values::Bytes(v) => v.get(at).map(|&b| i64::from(b)),
            Values::Longs(v) => v.get(at).copied(),
        }
    }

    /// Every value, in document order.
    pub fn values(&self) -> impl Iterator<Item = i64> + Clone + '_ {
        let (bytes, longs): (&[i8], &[i64]) = match &self.values {
            Values::Bytes(v) => (v, &[]),
            Values::Longs(v) => (&[], v),
        };
        bytes
            .iter()
            .map(|&b| i64::from(b))
            .chain(longs.iter().copied())
    }

    /// `(document, norm)` in document order.
    pub fn pairs(&self) -> impl Iterator<Item = (i32, i64)> + '_ {
        let docs = self.docs.as_deref();
        (0i32..).zip(self.values()).map(move |(at, v)| {
            match docs.and_then(|d| d.get(at as usize)) {
                Some(&doc) => (doc, v),
                None => (at, v),
            }
        })
    }
}

/// One field's norms by document, as a postings writer reads them for its
/// impacts: `NumericDocValues.advanceExact` and `longValue`.
#[derive(Debug, Clone, Copy)]
pub enum DocNorms<'a> {
    /// Document `d`'s norm at index `d`.
    Dense(&'a [i64]),
    Column(&'a NormsColumn),
}

impl<'a> From<&'a [i64]> for DocNorms<'a> {
    fn from(norms: &'a [i64]) -> Self {
        Self::Dense(norms)
    }
}

impl<'a, const N: usize> From<&'a [i64; N]> for DocNorms<'a> {
    fn from(norms: &'a [i64; N]) -> Self {
        Self::Dense(norms)
    }
}

impl<'a> From<&'a Vec<i64>> for DocNorms<'a> {
    fn from(norms: &'a Vec<i64>) -> Self {
        Self::Dense(norms)
    }
}

impl<'a> From<&'a NormsColumn> for DocNorms<'a> {
    fn from(norms: &'a NormsColumn) -> Self {
        Self::Column(norms)
    }
}

impl DocNorms<'_> {
    /// Calls `each` with every `(document, freq)` of `postings` (ascending)
    /// and the document's norm. A document without one reads as `1`, Java's
    /// `advanceExact == false` branch ("this can happen if indexing hits a
    /// problem after adding a doc to the postings but before buffering the
    /// norm").
    pub fn for_each(self, postings: &[(i32, i32)], mut each: impl FnMut(i32, i32, i64)) {
        let at = |doc: i32| usize::try_from(doc).ok();
        match self {
            Self::Dense(norms) => {
                for &(doc, freq) in postings {
                    let norm = at(doc).and_then(|d| norms.get(d)).copied();
                    each(doc, freq, norm.unwrap_or(1));
                }
            }
            Self::Column(column) => match column.docs() {
                None => {
                    for &(doc, freq) in postings {
                        let norm = at(doc).and_then(|d| column.value(d));
                        each(doc, freq, norm.unwrap_or(1));
                    }
                }
                Some(docs) => {
                    let mut rank = 0usize;
                    for &(doc, freq) in postings {
                        rank = advance(docs, rank, doc);
                        let norm = docs
                            .get(rank)
                            .filter(|&&d| d == doc)
                            .and_then(|_| column.value(rank));
                        each(doc, freq, norm.unwrap_or(1));
                    }
                }
            },
        }
    }

    /// Document `doc`'s norm, `1` when it has none.
    pub fn get(self, doc: i32) -> i64 {
        let mut norm = 1;
        self.for_each(&[(doc, 1)], |_, _, n| norm = n);
        norm
    }
}

/// The first rank from `from` on whose document is at or past `target`:
/// doubling steps, then a binary search between the last two.
fn advance(docs: &[i32], from: usize, target: i32) -> usize {
    let rest = docs.get(from..).unwrap_or_default();
    let mut step = 1usize;
    while rest
        .get(step.saturating_sub(1))
        .is_some_and(|&d| d < target)
    {
        step = step.saturating_mul(2);
    }
    let low = step / 2;
    let high = step.min(rest.len());
    let within = rest.get(low..high).unwrap_or_default();
    from.saturating_add(low)
        .saturating_add(within.partition_point(|&d| d < target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_keeps_documents_only_once_one_is_missing() {
        let mut c = NormsColumn::with_capacity(4);
        assert!(c.is_empty());
        c.push(0, 5);
        c.push(1, 6);
        c.push(1, 7);
        assert_eq!(c.docs(), None);
        assert_eq!(c.values().collect::<Vec<_>>(), [5, 7]);
        c.push(4, -3);
        c.push(4, 300);
        assert_eq!(c.docs(), Some(&[0, 1, 4][..]));
        assert_eq!(c.pairs().collect::<Vec<_>>(), [(0, 5), (1, 7), (4, 300)]);
        assert_eq!(c.len(), 3);
        c.push(5, 1 << 40);
        c.push(5, 2);
        assert_eq!(c.values().collect::<Vec<_>>(), [5, 7, 300, 2]);
    }

    #[test]
    fn norms_are_found_by_document_in_every_shape() {
        let some: Vec<Option<i64>> = (0..5_000)
            .map(|d| (d % 7 == 3 || d > 4_000).then_some(d % 120 + 1))
            .collect();
        let sparse = NormsColumn::from_options(some.iter().copied());
        let dense: Vec<i64> = some.iter().map(|n| n.unwrap_or(1)).collect();
        let full = NormsColumn::from_options(dense.iter().map(|&n| Some(n)));
        assert!(full.docs().is_none());
        for step in [1, 3, 50, 1_111] {
            let postings: Vec<(i32, i32)> = (0..5_100).step_by(step).map(|d| (d, 2)).collect();
            for norms in [
                DocNorms::from(&dense),
                DocNorms::from(&dense[..]),
                DocNorms::from(dense.first_chunk::<5_000>().unwrap()),
                DocNorms::from(&full),
                DocNorms::from(&sparse),
            ] {
                let mut seen = Vec::new();
                norms.for_each(&postings, |doc, freq, norm| {
                    assert_eq!(freq, 2);
                    seen.push((doc, norm));
                });
                let want: Vec<(i32, i64)> = postings
                    .iter()
                    .map(|&(d, _)| (d, dense.get(d as usize).copied().unwrap_or(1)))
                    .collect();
                assert_eq!(seen, want);
            }
        }
        assert_eq!(DocNorms::from(&sparse).get(-1), 1);
        assert_eq!(DocNorms::from(&dense).get(-1), 1);
        assert_eq!(DocNorms::from(&sparse).get(3), 4);
    }
}

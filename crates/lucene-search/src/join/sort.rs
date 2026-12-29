//! Sorting parents by their children's doc values: `ToParentBlockJoinSortField`,
//! `BlockJoinSelector` and `ToParentDocValues` (Lucene 10.5.0).
//!
//! A [`ToParentBlockJoinSortField`] is a custom sort key
//! ([`crate::top_field::SortField::with_source`]) whose comparator reads, for
//! each parent, the minimum (`MIN`, ascending children) or maximum (`MAX`,
//! `reverseChildren`) of its children's values: `DocValues.getSortedNumeric`
//! or `getSortedSet` of the field, each child's own value picked by the same
//! selector (`SortedNumericSelector`/`SortedSetSelector`), over the children
//! the child filter names. A parent without such a child has no value (the
//! parent missing value); one with a child that has none -- any document
//! between the previous parent and it, in the child filter or not -- takes
//! the child missing value into the selection when one is set
//! (`ToParentDocValues.hasChildWithMissingValue`).
//!
//! # Values
//!
//! A key's [`SortValue`] is the comparable long Lucene's comparator compares:
//! the value for `LONG`/`INT`, `NumericUtils.floatToSortableInt` for `FLOAT`
//! and `doubleToSortableLong` for `DOUBLE` -- what the field stores, as
//! `ToParentBlockJoinSortField` requires -- and the term for `STRING`.
//!
//! # Lucene 10.6.0 and earlier
//!
//! When the node's Lucene is older than 10.6.1 (`Version::host`), two things
//! differ from the above, as in those releases. Every document between the
//! previous parent and this one that has no value counts as a child with a
//! missing value, siblings the child filter excludes included. And for
//! `STRING`, a parent with a child missing a value takes the child missing
//! *ordinal* -- `-1`, or `Integer.MAX_VALUE` for `STRING_LAST` -- into its
//! selection. `-1` reads as no value; `Integer.MAX_VALUE` is not an ordinal,
//! and `TermOrdValComparator.copy` throws `IndexOutOfBoundsException` looking
//! it up: this comparator reports [`Error::IllegalState`] at the same point
//! (a competitive document's value being read), and compares such a parent
//! after every term as `compareBottom` does.
//!
//! From 10.6.1 only the children the filter names count, and a `STRING`
//! parent whose missing child wins the selection has no value, so the parent
//! missing value places it.

use std::cmp::Ordering;
use std::sync::Arc;

use lucene_codecs::doc_values::{self, SortedSetKind};
use lucene_codecs::terms_dict::TermsDict;
use lucene_util::fixed_bit_set::FixedBitSet;
use lucene_util::version::Version;

use super::BitSetProducer;
use crate::directory_reader::SegmentReader;
use crate::top_field::{
    FieldComparator, FieldComparatorSource, LeafCtx, LeafFieldComparator, SortField, SortValue,
};
use crate::{Error, Result};

/// `BlockJoinSelector.Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockJoinSelector {
    Min,
    Max,
}

impl BlockJoinSelector {
    /// Where the choice stands among a child's `n` ascending values.
    fn index(self, n: i64) -> i64 {
        match self {
            BlockJoinSelector::Min => 0,
            BlockJoinSelector::Max => n - 1,
        }
    }

    fn pick(self, a: i64, b: i64) -> i64 {
        match self {
            BlockJoinSelector::Min => a.min(b),
            BlockJoinSelector::Max => a.max(b),
        }
    }
}

/// `SortField.Type` of a [`ToParentBlockJoinSortField`]: the five it supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinSortType {
    Long,
    Int,
    Float,
    Double,
    String,
}

/// A missing value of a [`ToParentBlockJoinSortField`], typed as its sort
/// type requires (`validateMissingValue`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JoinMissing {
    Long(i64),
    Int(i32),
    Float(f32),
    Double(f64),
    /// `SortField.STRING_FIRST`.
    StringFirst,
    /// `SortField.STRING_LAST`.
    StringLast,
}

impl JoinMissing {
    /// The missing value as the comparable long the comparator reads.
    fn comparable(self) -> Option<i64> {
        match self {
            JoinMissing::Long(v) => Some(v),
            JoinMissing::Int(v) => Some(i64::from(v)),
            JoinMissing::Float(v) => {
                Some(i64::from(lucene_index::document::float_to_sortable_int(v)))
            }
            JoinMissing::Double(v) => Some(lucene_index::document::double_to_sortable_long(v)),
            JoinMissing::StringFirst | JoinMissing::StringLast => None,
        }
    }

    fn fits(self, ty: JoinSortType) -> bool {
        matches!(
            (self, ty),
            (JoinMissing::Long(_), JoinSortType::Long)
                | (JoinMissing::Int(_), JoinSortType::Int)
                | (JoinMissing::Float(_), JoinSortType::Float)
                | (JoinMissing::Double(_), JoinSortType::Double)
                | (
                    JoinMissing::StringFirst | JoinMissing::StringLast,
                    JoinSortType::String
                )
        )
    }
}

/// `ToParentBlockJoinSortField`: a parent sorted by its children's values of
/// `field` -- see the module doc.
#[derive(Clone)]
pub struct ToParentBlockJoinSortField {
    pub field: String,
    pub ty: JoinSortType,
    /// `reverse` of the sort (the parents).
    pub reverse: bool,
    /// Picks the maximum child value when set, the minimum otherwise.
    pub reverse_children: bool,
    pub parent_missing: Option<JoinMissing>,
    pub child_missing: Option<JoinMissing>,
    pub parents: Arc<dyn BitSetProducer>,
    pub children: Arc<dyn BitSetProducer>,
}

impl std::fmt::Debug for ToParentBlockJoinSortField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ToParentBlockJoinSortField({}, {:?}, {}, {}, {:?}, {:?}, {}, {})",
            self.field,
            self.ty,
            self.reverse,
            self.reverse_children,
            self.parent_missing,
            self.child_missing,
            self.parents.key(),
            self.children.key()
        )
    }
}

impl ToParentBlockJoinSortField {
    /// `new ToParentBlockJoinSortField(field, type, reverseParents,
    /// reverseChildren, parentMissingValue, childMissingValue, parentFilter,
    /// childFilter)`.
    ///
    /// # Errors
    /// [`Error::IllegalArgument`] for a missing value of the wrong type
    /// (`validateMissingValue`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        field: impl Into<String>,
        ty: JoinSortType,
        reverse: bool,
        reverse_children: bool,
        parent_missing: Option<JoinMissing>,
        child_missing: Option<JoinMissing>,
        parents: Arc<dyn BitSetProducer>,
        children: Arc<dyn BitSetProducer>,
    ) -> Result<Self> {
        for m in [parent_missing, child_missing].into_iter().flatten() {
            if !m.fits(ty) {
                return Err(Error::IllegalArgument(format!(
                    "missing value {m:?} does not fit sort type {ty:?}"
                )));
            }
        }
        Ok(Self {
            field: field.into(),
            ty,
            reverse,
            reverse_children,
            parent_missing,
            child_missing,
            parents,
            children,
        })
    }

    /// The sort key (`SortField`) this field sorts by.
    pub fn sort_field(&self) -> SortField {
        SortField::with_source(&self.field, Arc::new(self.clone()), self.reverse)
    }

    fn selector(&self) -> BlockJoinSelector {
        if self.reverse_children {
            BlockJoinSelector::Max
        } else {
            BlockJoinSelector::Min
        }
    }
}

impl FieldComparatorSource for ToParentBlockJoinSortField {
    fn prepare(&self, segments: &[crate::multi_segment::OpenSegment<'_>]) -> Result<()> {
        self.parents.prepare(segments)?;
        self.children.prepare(segments)
    }

    /// `equals`: the filters by their queries, everything else by value.
    fn same_as(&self, other: &dyn FieldComparatorSource) -> bool {
        other.as_join_sort().is_some_and(|o| {
            self.field == o.field
                && self.ty == o.ty
                && self.reverse == o.reverse
                && self.reverse_children == o.reverse_children
                && self.parent_missing == o.parent_missing
                && self.child_missing == o.child_missing
                && super::same(&self.parents, &o.parents)
                && super::same(&self.children, &o.children)
        })
    }

    fn as_join_sort(&self) -> Option<&ToParentBlockJoinSortField> {
        Some(self)
    }

    fn new_comparator(
        &self,
        _field: &str,
        _num_hits: usize,
        _reverse: bool,
    ) -> Box<dyn FieldComparator> {
        Box::new(Comparator { sort: self.clone() })
    }
}

struct Comparator {
    sort: ToParentBlockJoinSortField,
}

impl FieldComparator for Comparator {
    fn leaf<'a>(&self, ctx: LeafCtx<'a>) -> Result<Box<dyn LeafFieldComparator + 'a>> {
        let s = &self.sort;
        let (parents, children) = ctx.reader.with_open_segment(ctx.doc_base, |seg| {
            Ok((s.parents.bit_set(seg)?, s.children.bit_set(seg)?))
        })?;
        let selector = s.selector();
        let fixed = Version::host().on_or_after(Version::LUCENE_10_6_1);
        let column = match s.ty {
            JoinSortType::String => {
                let missing = string_child_missing(fixed, selector, s.child_missing);
                Column::Ords(Box::new(OrdColumn::open(ctx.reader, &s.field)?), missing)
            }
            _ => Column::Longs(
                Box::new(numeric_column(ctx.reader, &s.field)?),
                s.child_missing
                    .and_then(JoinMissing::comparable)
                    .map_or(ChildMissing::Skip, ChildMissing::Value),
            ),
        };
        let parent_missing = s
            .parent_missing
            .and_then(JoinMissing::comparable)
            .unwrap_or(0);
        Ok(Box::new(Leaf {
            blocks: Blocks {
                parents,
                children,
                selector,
                filtered_missing: fixed,
            },
            column,
            last: None,
            term: None,
            bottom: None,
            parent_missing,
            missing_last: s.parent_missing == Some(JoinMissing::StringLast),
        }))
    }

    fn compare_values(&self, a: &SortValue, b: &SortValue) -> Ordering {
        match (a, b) {
            (SortValue::Long(a), SortValue::Long(b)) => a.cmp(b),
            (SortValue::Bytes(a), SortValue::Bytes(b)) => {
                // `TermOrdValComparator.compareValues`.
                let missing_last = self.sort.parent_missing == Some(JoinMissing::StringLast);
                match (a, b) {
                    (None, None) => Ordering::Equal,
                    (None, Some(_)) => {
                        if missing_last {
                            Ordering::Greater
                        } else {
                            Ordering::Less
                        }
                    }
                    (Some(_), None) => {
                        if missing_last {
                            Ordering::Less
                        } else {
                            Ordering::Greater
                        }
                    }
                    (Some(a), Some(b)) => a.cmp(b),
                }
            }
            _ => Ordering::Equal,
        }
    }

    fn values_are_bytes(&self) -> bool {
        self.sort.ty == JoinSortType::String
    }
}

/// A segment's parents and children, and the selection over a block.
struct Blocks {
    parents: Option<Arc<FixedBitSet>>,
    children: Option<Arc<FixedBitSet>>,
    selector: BlockJoinSelector,
    /// Lucene 10.6.1: a child lacking a value is one the child filter names.
    filtered_missing: bool,
}

/// What a child lacking a value does to a `STRING` selection.
///
/// From 10.6.1 (`fixed`) there is no ordinal for a missing value: when a
/// missing child would win the selection the parent has no value. A null
/// child missing value never wins (last for `MIN`, first for `MAX`). Before,
/// the child missing ordinal (`-1`, or `Integer.MAX_VALUE` for
/// `STRING_LAST`) joined the selection.
fn string_child_missing(
    fixed: bool,
    selector: BlockJoinSelector,
    child_missing: Option<JoinMissing>,
) -> ChildMissing {
    let last = child_missing == Some(JoinMissing::StringLast);
    if !fixed {
        return ChildMissing::Value(if last { i64::from(i32::MAX) } else { -1 });
    }
    let missing_last = child_missing.map_or(selector == BlockJoinSelector::Min, |_| last);
    let wins = if selector == BlockJoinSelector::Max {
        missing_last
    } else {
        !missing_last
    };
    if wins {
        ChildMissing::Absent
    } else {
        ChildMissing::Skip
    }
}

/// What a block with a child lacking a value does to the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChildMissing {
    /// No child missing value: children without a value are skipped.
    Skip,
    /// The child missing value (a comparable long, or for `STRING` an
    /// ordinal) joins the selection.
    Value(i64),
    /// A missing child wins the selection, so the parent has no value and
    /// the parent missing value decides where it sorts.
    Absent,
}

impl Blocks {
    /// `ToParentDocValues.advanceExact(parent)` and the selector's value, for
    /// a value per child: the selection over the parent's children that have
    /// a value, the child missing value taken into it when some child has
    /// none, and `None` when no child has one -- or when `doc` is not a
    /// parent (`advanceExact` returns `false`). A missing child or parent
    /// filter is `DocValues.emptyNumeric()`: no value.
    ///
    /// Which documents count as a child lacking a value is the one change of
    /// 10.6.1 (#17096): the children the child filter names, where earlier
    /// releases counted every document between the previous parent and this
    /// one, siblings the filter excludes included.
    fn fold(
        &self,
        doc: i32,
        mut child_value: impl FnMut(i32) -> Result<Option<i64>>,
        child_missing: ChildMissing,
    ) -> Result<Option<i64>> {
        let (Some(parents), Some(children)) = (self.parents.as_deref(), self.children.as_deref())
        else {
            return Ok(None);
        };
        let Ok(p) = usize::try_from(doc) else {
            return Ok(None);
        };
        // FBS: `p` checked against the parent set's own length.
        if p >= parents.len() || !parents.get(p) {
            return Ok(None);
        }
        let start = p
            .checked_sub(1)
            .and_then(|q| parents.prev_set_bit(q))
            .map_or(0, |q| q.saturating_add(1));
        let mut acc: Option<i64> = None;
        let mut with_values = 0usize;
        let mut filtered = 0usize;
        let mut next = start;
        // FBS: `next <= p`, checked against the child set's own length.
        while next < p.min(children.len()) {
            let Some(child) = children.next_set_bit(next).filter(|&child| child < p) else {
                break;
            };
            next = child.saturating_add(1);
            filtered = filtered.saturating_add(1);
            let Some(v) = child_value(i32::try_from(child).unwrap_or(i32::MAX))? else {
                continue;
            };
            acc = Some(match acc {
                None => v,
                Some(a) => self.selector.pick(a, v),
            });
            with_values += 1;
        }
        let total = if self.filtered_missing {
            filtered
        } else {
            p - start
        };
        let has_missing = with_values < total;
        Ok(match (acc, child_missing) {
            (Some(_), ChildMissing::Absent) if has_missing => None,
            (Some(v), ChildMissing::Value(m)) if has_missing => Some(self.selector.pick(v, m)),
            (acc, _) => acc,
        })
    }
}

/// The column a segment's parents are sorted by.
enum Column<'a> {
    /// `getSortedNumeric`, with the comparable child missing value.
    Longs(Box<NumericColumn<'a>>, ChildMissing),
    /// `getSortedSet`, with what a child lacking a value does: before
    /// 10.6.1 the child missing ordinal (`-1`, or `Integer.MAX_VALUE` for
    /// `STRING_LAST`) joins the selection.
    Ords(Box<OrdColumn<'a>>, ChildMissing),
}

struct Leaf<'a> {
    blocks: Blocks,
    column: Column<'a>,
    /// The last document folded and its value: a competitive document is
    /// read twice (`compareBottom`, then `copy`).
    last: Option<(i32, Option<i64>)>,
    /// The last term looked up, by ordinal.
    term: Option<(i64, Vec<u8>)>,
    /// The bottom term last compared with and where this segment's
    /// dictionary has it (`lookupTerm`): `bottomOrd` and `bottomSameReader`.
    bottom: Option<(Vec<u8>, i64)>,
    parent_missing: i64,
    missing_last: bool,
}

/// Where a `STRING` value sits among a segment's ordinals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Position {
    First,
    Term,
    Last,
}

impl Leaf<'_> {
    /// The parent's selected value -- for `STRING` its ordinal.
    fn selected(&mut self, doc: i32) -> Result<Option<i64>> {
        if let Some((d, v)) = self.last {
            if d == doc {
                return Ok(v);
            }
        }
        let selector = self.blocks.selector;
        let v = match &mut self.column {
            Column::Longs(column, missing) => {
                self.blocks
                    .fold(doc, |child| child_long(column, child, selector), *missing)?
            }
            Column::Ords(column, missing) => {
                self.blocks
                    .fold(doc, |child| column.ord(child, selector), *missing)?
            }
        };
        self.last = Some((doc, v));
        Ok(v)
    }

    /// The parent's selected ordinal.
    // SENTINEL: `-1` = "no value" (`getOrdForDoc`'s missing ordinal),
    // outside the ordinals; callers test it (`value`) or map it through
    // `position` (`compare_bottom`).
    fn ord(&mut self, doc: i32) -> Result<i64> {
        Ok(self.selected(doc)?.unwrap_or(-1))
    }

    /// `lookupOrd(ord)`, Lucene's `IndexOutOfBoundsException` for an
    /// ordinal past the terms (the child missing ordinal of `STRING_LAST`).
    fn term(&mut self, ord: i64) -> Result<&[u8]> {
        let Column::Ords(column, _) = &mut self.column else {
            return Ok(&[]);
        };
        if self.term.as_ref().is_none_or(|(o, _)| *o != ord) {
            let size = column.size();
            if ord < 0 || ord >= size {
                return Err(Error::IllegalState(format!(
                    "Index {ord} out of bounds for length {size}"
                )));
            }
            let t = column.lookup(ord)?.to_vec();
            self.term = Some((ord, t));
        }
        Ok(self.term.as_ref().map_or(&[][..], |(_, t)| t.as_slice()))
    }

    /// `lookupTerm(bottom)`, read once per bottom; `None` when the terms are
    /// shown in another order than their ordinals'.
    fn bottom_at(&mut self, bottom: &[u8]) -> Result<Option<i64>> {
        if let Some((term, at)) = &self.bottom {
            if term == bottom {
                return Ok(Some(*at));
            }
        }
        let Column::Ords(column, _) = &mut self.column else {
            return Ok(None);
        };
        let at = column.lookup_term(bottom)?;
        if let Some(at) = at {
            let term = self.bottom.get_or_insert_default();
            term.0.clear();
            term.0.extend_from_slice(bottom);
            term.1 = at;
        }
        Ok(at)
    }

    /// `getOrdForDoc` with `missingOrd` substituted, as `compareBottom` reads it.
    fn position(&self, ord: i64) -> Position {
        if ord == -1 {
            if self.missing_last {
                Position::Last
            } else {
                Position::First
            }
        } else if ord >= i64::from(i32::MAX) {
            Position::Last
        } else {
            Position::Term
        }
    }
}

impl LeafFieldComparator for Leaf<'_> {
    fn value(&mut self, doc: i32, _score: f32) -> Result<SortValue> {
        if matches!(self.column, Column::Longs(..)) {
            return Ok(SortValue::Long(
                self.selected(doc)?.unwrap_or(self.parent_missing),
            ));
        }
        let ord = self.ord(doc)?;
        if ord == -1 {
            return Ok(SortValue::Bytes(None));
        }
        Ok(SortValue::Bytes(Some(self.term(ord)?.to_vec())))
    }

    /// `TermOrdValComparator.compareBottom` for `STRING`: by position among
    /// the ordinals, then by term -- without reading the term of the child
    /// missing ordinal, which only a copy does.
    fn compare_bottom(
        &mut self,
        bottom: &SortValue,
        doc: i32,
        _score: f32,
    ) -> Result<Option<Ordering>> {
        if !matches!(self.column, Column::Ords(..)) {
            return Ok(None);
        }
        let SortValue::Bytes(bottom) = bottom else {
            return Ok(None);
        };
        // SENTINEL-OK: `position` maps `-1` to the missing position.
        let ord = self.ord(doc)?;
        let doc_pos = self.position(ord);
        let bottom_pos = match bottom {
            None => self.position(-1),
            Some(_) => Position::Term,
        };
        if doc_pos != bottom_pos || doc_pos != Position::Term {
            return Ok(Some(bottom_pos.cmp(&doc_pos)));
        }
        let Some(b) = bottom.as_deref() else {
            return Ok(Some(Ordering::Equal));
        };
        match self.bottom_at(b)? {
            Some(at) if at >= 0 => Ok(Some(at.cmp(&ord))),
            // Absent: `-at - 1` is the first term past it.
            Some(at) if ord >= -at - 1 => Ok(Some(Ordering::Less)),
            Some(_) => Ok(Some(Ordering::Greater)),
            None => Ok(Some(b.cmp(self.term(ord)?))),
        }
    }
}

/// A segment's column of `field` as `DocValues.getSortedNumeric` reads it:
/// each document's values, ascending.
enum NumericColumn<'a> {
    Absent,
    Single(doc_values::NumericReader<'a>),
    Multi(doc_values::SortedNumericReader<'a>),
}

fn numeric_column<'a>(reader: &'a SegmentReader, field: &str) -> Result<NumericColumn<'a>> {
    let Some(info) = reader.field_infos().field_by_name(field) else {
        return Ok(NumericColumn::Absent);
    };
    if let Some((meta, data)) = reader.doc_values_for_field(info.number) {
        if let Some(e) = meta.sorted_numeric_entry(info.number) {
            return Ok(NumericColumn::Multi(doc_values::SortedNumericReader::new(
                data, e,
            )));
        }
        if let Some(e) = meta.numeric_entry(info.number) {
            return Ok(NumericColumn::Single(doc_values::NumericReader::new(
                data, e,
            )));
        }
    }
    Err(Error::IllegalState(format!(
        "unexpected docvalues type {:?} for field '{field}' (expected one of [SORTED_NUMERIC, \
         NUMERIC]). Re-index with correct docvalues type.",
        info.doc_values_type
    )))
}

/// Each child's value picked by `selector`, `None` without one.
fn child_long(
    column: &mut NumericColumn<'_>,
    doc: i32,
    selector: BlockJoinSelector,
) -> Result<Option<i64>> {
    Ok(match column {
        NumericColumn::Absent => None,
        NumericColumn::Single(r) => r.value(doc)?,
        NumericColumn::Multi(r) => r.picked_value(doc, |n| selector.index(n))?,
    })
}

/// A segment's column of `field` as `DocValues.getSortedSet` reads it, with
/// `SortedSetSelector`'s pick and the terms dictionary for `lookupOrd`.
enum OrdColumn<'a> {
    Absent,
    Single(doc_values::NumericReader<'a>, TermsDict<'a>),
    Multi(doc_values::SortedNumericReader<'a>, TermsDict<'a>),
}

impl<'a> OrdColumn<'a> {
    fn open(reader: &'a SegmentReader, field: &str) -> Result<Self> {
        let Some(info) = reader.field_infos().field_by_name(field) else {
            return Ok(OrdColumn::Absent);
        };
        if let Some((meta, data)) = reader.doc_values_for_field(info.number) {
            let store = |e| Error::from(lucene_codecs::blocktree::Error::Store(e));
            let dict = |entry| TermsDict::open(data, entry).map_err(store);
            if let Some(e) = meta.sorted_set_entry(info.number) {
                return Ok(match &e.kind {
                    SortedSetKind::Single(s) => OrdColumn::Single(
                        doc_values::NumericReader::new(data, &s.ords),
                        dict(&s.terms)?,
                    ),
                    SortedSetKind::Multi { ords, terms } => OrdColumn::Multi(
                        doc_values::SortedNumericReader::new(data, ords),
                        dict(terms)?,
                    ),
                });
            }
            if let Some(s) = meta.sorted_entry(info.number) {
                return Ok(OrdColumn::Single(
                    doc_values::NumericReader::new(data, &s.ords),
                    dict(&s.terms)?,
                ));
            }
        }
        Err(Error::IllegalState(format!(
            "unexpected docvalues type {:?} for field '{field}' (expected one of [SORTED, \
             SORTED_SET]). Re-index with correct docvalues type.",
            info.doc_values_type
        )))
    }

    /// The child's ordinal picked by `selector`, `None` without one.
    fn ord(&mut self, doc: i32, selector: BlockJoinSelector) -> Result<Option<i64>> {
        Ok(match self {
            OrdColumn::Absent => None,
            OrdColumn::Single(r, _) => r.value(doc)?,
            OrdColumn::Multi(r, _) => r.picked_value(doc, |n| selector.index(n))?,
        })
    }

    /// `getValueCount()`.
    fn size(&self) -> i64 {
        match self {
            OrdColumn::Absent => 0,
            OrdColumn::Single(_, d) | OrdColumn::Multi(_, d) => d.size(),
        }
    }

    /// `lookupTerm(term)`, `None` for a dictionary shown through a mask.
    fn lookup_term(&mut self, term: &[u8]) -> Result<Option<i64>> {
        let store = |e| Error::from(lucene_codecs::blocktree::Error::Store(e));
        match self {
            OrdColumn::Single(_, d) | OrdColumn::Multi(_, d) if !d.is_masked() => {
                d.lookup_term(term).map(Some).map_err(store)
            }
            _ => Ok(None),
        }
    }

    /// `lookupOrd(ord)` for `0 <= ord < size()`.
    fn lookup(&mut self, ord: i64) -> Result<&[u8]> {
        let store = |e| Error::from(lucene_codecs::blocktree::Error::Store(e));
        match self {
            OrdColumn::Absent => Ok(&[]),
            OrdColumn::Single(_, d) | OrdColumn::Multi(_, d) => d.lookup_ord(ord).map_err(store),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits(len: usize, set: &[usize]) -> Arc<FixedBitSet> {
        let mut b = FixedBitSet::new(len);
        for &i in set {
            b.set(i);
        }
        Arc::new(b)
    }

    /// Blocks {0, 1 | 2}, {3 | 4} (3 not a child), {| 5}: parents 2, 4, 5.
    fn blocks(selector: BlockJoinSelector) -> Blocks {
        Blocks {
            parents: Some(bits(6, &[2, 4, 5])),
            children: Some(bits(6, &[0, 1])),
            selector,
            filtered_missing: false,
        }
    }

    #[test]
    fn a_block_folds_like_to_parent_doc_values() {
        let value = |doc: i32| Ok(Some(i64::from(10 - doc)));
        let min = blocks(BlockJoinSelector::Min);
        let max = blocks(BlockJoinSelector::Max);
        assert_eq!(min.fold(2, value, ChildMissing::Skip).unwrap(), Some(9));
        assert_eq!(max.fold(2, value, ChildMissing::Skip).unwrap(), Some(10));
        // A child missing value joins the selection only when some document
        // of the block has no value -- doc 3 is not even a child.
        assert_eq!(
            min.fold(2, value, ChildMissing::Value(-1)).unwrap(),
            Some(9)
        );
        assert_eq!(min.fold(4, value, ChildMissing::Value(-1)).unwrap(), None);
        let some = |doc: i32| Ok((doc == 1).then_some(7));
        assert_eq!(min.fold(2, some, ChildMissing::Value(3)).unwrap(), Some(3));
        assert_eq!(max.fold(2, some, ChildMissing::Value(3)).unwrap(), Some(7));
        // No children, not a parent, outside the set: no value.
        for doc in [5, 1, -1, 6, 99] {
            assert_eq!(
                min.fold(doc, value, ChildMissing::Value(0)).unwrap(),
                None,
                "{doc}"
            );
        }
        // Either filter missing is `emptyNumeric()`.
        let none = Blocks {
            parents: None,
            children: Some(bits(6, &[0])),
            selector: BlockJoinSelector::Min,
            filtered_missing: false,
        };
        assert_eq!(none.fold(2, value, ChildMissing::Skip).unwrap(), None);
        // A child set shorter than the block reads as no child there.
        let short = Blocks {
            parents: Some(bits(6, &[2])),
            children: Some(bits(1, &[0])),
            selector: BlockJoinSelector::Max,
            filtered_missing: false,
        };
        assert_eq!(short.fold(2, value, ChildMissing::Skip).unwrap(), Some(10));
        // A failing read is the sort's error.
        let broken = |_: i32| Err(Error::IllegalState("read".into()));
        assert!(min.fold(2, broken, ChildMissing::Skip).is_err());
    }

    #[test]
    fn only_filtered_children_count_as_missing_from_10_6_1() {
        // Doc 3 is a sibling the child filter excludes, and has no value.
        let block = |filtered_missing| Blocks {
            parents: Some(bits(5, &[3])),
            children: Some(bits(5, &[0, 1])),
            selector: BlockJoinSelector::Min,
            filtered_missing,
        };
        let value = |doc: i32| Ok(Some(i64::from(10 - doc)));
        let m = ChildMissing::Value(-5);
        // Parent 3 has children 0, 1 with values and one more doc (2) the
        // filter excludes: earlier releases count 2 as a missing child.
        assert_eq!(block(false).fold(3, value, m).unwrap(), Some(-5));
        assert_eq!(block(true).fold(3, value, m).unwrap(), Some(9));
        // A child that is named and lacks a value counts in both.
        let some = |doc: i32| Ok((doc == 0).then_some(4));
        assert_eq!(block(true).fold(3, some, m).unwrap(), Some(-5));
        // A missing child that wins the selection leaves the parent without
        // a value; one with a value only is untouched.
        assert_eq!(
            block(true).fold(3, some, ChildMissing::Absent).unwrap(),
            None
        );
        assert_eq!(
            block(true).fold(3, value, ChildMissing::Absent).unwrap(),
            Some(9)
        );
    }

    #[test]
    fn string_child_missing_follows_the_release() {
        use BlockJoinSelector::{Max, Min};
        let first = Some(JoinMissing::StringFirst);
        let last = Some(JoinMissing::StringLast);
        // Before 10.6.1 the child missing ordinal joins the selection.
        assert_eq!(
            string_child_missing(false, Min, None),
            ChildMissing::Value(-1)
        );
        assert_eq!(
            string_child_missing(false, Min, first),
            ChildMissing::Value(-1)
        );
        assert_eq!(
            string_child_missing(false, Max, last),
            ChildMissing::Value(i64::from(i32::MAX))
        );
        // From 10.6.1 a missing child wins when it sorts where the selection
        // looks first: first for `MIN`, last for `MAX`.
        assert_eq!(string_child_missing(true, Min, first), ChildMissing::Absent);
        assert_eq!(string_child_missing(true, Min, last), ChildMissing::Skip);
        assert_eq!(string_child_missing(true, Max, last), ChildMissing::Absent);
        assert_eq!(string_child_missing(true, Max, first), ChildMissing::Skip);
        // No child missing value never wins.
        assert_eq!(string_child_missing(true, Min, None), ChildMissing::Skip);
        assert_eq!(string_child_missing(true, Max, None), ChildMissing::Skip);
    }

    fn leaf(column: Column<'static>) -> Leaf<'static> {
        Leaf {
            blocks: blocks(BlockJoinSelector::Min),
            column,
            last: None,
            term: None,
            bottom: None,
            parent_missing: 42,
            missing_last: false,
        }
    }

    #[test]
    fn a_field_without_values_sorts_every_parent_as_missing() {
        let mut longs = leaf(Column::Longs(
            Box::new(NumericColumn::Absent),
            ChildMissing::Value(1),
        ));
        assert_eq!(longs.value(2, 0.0).unwrap(), SortValue::Long(42));
        // Read twice: the second answer comes from the memo.
        assert_eq!(longs.value(2, 0.0).unwrap(), SortValue::Long(42));
        assert_eq!(
            longs.compare_bottom(&SortValue::Long(0), 2, 0.0).unwrap(),
            None
        );
        assert_eq!(longs.term(0).unwrap(), b"");

        let mut ords = leaf(Column::Ords(
            Box::new(OrdColumn::Absent),
            ChildMissing::Value(-1),
        ));
        assert_eq!(ords.value(2, 0.0).unwrap(), SortValue::Bytes(None));
        assert_eq!(
            ords.compare_bottom(&SortValue::Long(0), 2, 0.0).unwrap(),
            None
        );
        // Missing sorts first (no `STRING_LAST`): against a term bottom the
        // document wins, against a missing bottom it ties.
        assert_eq!(
            ords.compare_bottom(&SortValue::Bytes(Some(b"a".to_vec())), 2, 0.0)
                .unwrap(),
            Some(Ordering::Greater)
        );
        assert_eq!(
            ords.compare_bottom(&SortValue::Bytes(None), 4, 0.0)
                .unwrap(),
            Some(Ordering::Equal)
        );
        // No child has a value, so the child missing ordinal never joins a
        // selection (`advanceExact` is `false`); looked up, `STRING_LAST`'s
        // is past every term.
        let mut last = leaf(Column::Ords(
            Box::new(OrdColumn::Absent),
            ChildMissing::Value(i64::from(i32::MAX)),
        ));
        assert_eq!(last.value(2, 0.0).unwrap(), SortValue::Bytes(None));
        let e = last.term(i64::from(i32::MAX)).unwrap_err();
        assert!(e.to_string().contains("out of bounds for length 0"), "{e}");
        assert!(last.term(-1).is_err());
        let mut absent = OrdColumn::Absent;
        assert_eq!(absent.size(), 0);
        assert_eq!(absent.lookup(0).unwrap(), b"");
        assert_eq!(absent.ord(0, BlockJoinSelector::Min).unwrap(), None);
    }
}

//! A hit's sort values.

/// A hit's sort values: one or two keys stay inline, so a typical hit
/// allocates nothing for them.
pub type SortKeys = smallvec::SmallVec<[i64; 2]>;

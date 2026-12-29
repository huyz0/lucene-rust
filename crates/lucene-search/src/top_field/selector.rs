//! Which of a document's values a key sorts by.

use super::*;

impl Selector {
    /// `SortedSetSelector`'s choice among a document's ascending ordinals
    /// (`MIN`, `MAX`, `MIDDLE_MIN`, `MIDDLE_MAX`); the numeric modes pick
    /// the least, as a keyword key sorts only by those four.
    pub fn pick_ord(self, ords: &[i64]) -> Option<i64> {
        ords.get(self.index(ords.len() as i64) as usize).copied()
    }

    /// Where the choice of [`Self::pick_ord`] stands among `n >= 1` values.
    pub(super) fn index(self, n: i64) -> i64 {
        match self {
            Selector::Max => n - 1,
            Selector::MiddleMin => (n - 1) / 2,
            Selector::MiddleMax => n / 2,
            _ => 0,
        }
    }
}

impl Selector {
    /// The value this selector sorts a document with `values` (ascending,
    /// at least one) by, in the key's comparable encoding: `MultiValueMode`'s
    /// `pick` over longs for a `Long`/`Int` key (an `Int` key's cast to `int`
    /// follows, as `IntValuesComparatorSource` casts), over doubles for a
    /// `Double`/`Float` one (a `Float` key's result cast to `float`).
    pub fn pick(self, ty: SortType, values: &[i64]) -> Option<i64> {
        let (first, last) = (*values.first()?, *values.last()?);
        let n = values.len();
        let mid = (n - 1) / 2;
        Some(match (self, ty) {
            (Selector::Min, _) => first,
            (Selector::Max, _) => last,
            (Selector::MiddleMin, _) => values[mid],
            (Selector::MiddleMax, _) => values[n / 2],
            (_, SortType::Double | SortType::Float) => {
                let float = ty == SortType::Float;
                let d = |v: i64| {
                    if float {
                        f64::from(sortable_int_to_float(v))
                    } else {
                        sortable_long_to_double(v)
                    }
                };
                let sum = || values.iter().fold(0.0f64, |s, &v| s + d(v));
                let r = match self {
                    Selector::Sum => sum(),
                    Selector::Avg => sum() / n as f64,
                    _ if n.is_multiple_of(2) => (d(values[mid]) + d(values[mid + 1])) / 2.0,
                    _ => d(values[mid]),
                };
                if float {
                    i64::from(float_to_sortable_int(r as f32))
                } else {
                    double_to_sortable_long(r)
                }
            }
            (Selector::Sum, _) => values.iter().fold(0i64, |s, &v| s.wrapping_add(v)),
            (Selector::Avg, _) => {
                let total = values.iter().fold(0i64, |s, &v| s.wrapping_add(v));
                if n > 1 {
                    java_round(total as f64 / n as f64)
                } else {
                    total
                }
            }
            (Selector::Median, _) if n.is_multiple_of(2) => {
                java_round((values[mid] as f64 + values[mid + 1] as f64) / 2.0)
            }
            (Selector::Median, _) => values[mid],
        })
    }
}

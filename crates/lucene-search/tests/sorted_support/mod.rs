//! Total-hit contracts for sorted-search fixtures.
use lucene_search::collector::{
    TotalHits,
    TotalHitsRelation::{EqualTo, GreaterThanOrEqualTo},
};

pub fn expected(value: u64, relation: &str) -> TotalHits {
    TotalHits {
        value,
        relation: match relation {
            "eq" => EqualTo,
            "gte" => GreaterThanOrEqualTo,
            other => panic!("unknown total-hit relation {other:?}"),
        },
    }
}

/// With the same threshold, collection may skip different blocks after crossing it.
pub fn same_threshold(got: TotalHits, java: TotalHits, threshold: u64) -> bool {
    match java.relation {
        EqualTo => got == java,
        GreaterThanOrEqualTo => {
            java.value > threshold && got.relation == GreaterThanOrEqualTo && got.value > threshold
        }
    }
}

/// Sorting and paging never change the number of matches. Every manifest
/// query has a companion row with an exact Java count.
pub fn exact_totals<'a>(
    runs: usize,
    get: impl Fn(&str) -> &'a str,
) -> std::collections::HashMap<&'a str, u64> {
    let mut totals = std::collections::HashMap::new();
    for r in 0..runs {
        if get(&format!("run.{r}.relation")) == "eq" {
            let query = get(&format!("run.{r}.query"));
            let total = get(&format!("run.{r}.total")).parse().unwrap();
            assert_eq!(
                *totals.entry(query).or_insert(total),
                total,
                "inconsistent Java count for {query}"
            );
        }
    }
    totals
}

/// Slices can count exactly even when the single collector skipped hits.
pub fn merged(got: TotalHits, java: TotalHits, exact: u64, threshold: u64) -> bool {
    (java.relation == GreaterThanOrEqualTo || got == java) && valid_count(got, exact, threshold)
}

fn valid_count(got: TotalHits, exact: u64, threshold: u64) -> bool {
    match got.relation {
        EqualTo => got.value == exact,
        GreaterThanOrEqualTo => threshold < got.value && got.value <= exact,
    }
}

/// A single searcher cuts over to a lower bound past its own threshold.
pub fn searcher(got: TotalHits, exact: u64, threshold: u64) -> bool {
    valid_count(got, exact, threshold) && (got.relation == EqualTo) == (exact <= threshold)
}

#[test]
fn exact_totals_include_zero() {
    let rows = [
        ("run.0.query", "x"),
        ("run.0.relation", "eq"),
        ("run.0.total", "0"),
    ];
    let totals = exact_totals(1, |key| rows.iter().find(|(k, _)| *k == key).unwrap().1);
    assert_eq!(totals["x"], 0);
}

#[test]
fn bounds_respect_exact_counts_and_thresholds() {
    let exact = |n| expected(n, "eq");
    let bound = |n| expected(n, "gte");
    assert!(same_threshold(exact(0), exact(0), 0));
    assert!(!same_threshold(bound(0), bound(1), 0));
    assert!(!same_threshold(bound(1), bound(0), 0));
    assert!(!same_threshold(exact(2), bound(1), 0));
    assert!(merged(exact(2), bound(1), 2, 0));
    assert!(!merged(exact(1), bound(1), 2, 0));
    assert!(merged(bound(1), bound(2), 2, 0));
    assert!(!merged(bound(1), exact(2), 2, 0));
    assert!(searcher(exact(10), 10, 10));
    assert!(!searcher(exact(4949), 58620, 1000));
    assert!(!searcher(exact(11), 11, 10));
    assert!(!searcher(bound(10), 11, 10));
    assert!(searcher(bound(11), 12, 10));
    assert!(!searcher(bound(12), 11, 10));
    assert!(searcher(bound(11), 11, 10));
}

#[test]
#[should_panic(expected = "unknown total-hit relation")]
fn unknown_relation_is_not_a_lower_bound() {
    expected(1, "gt");
}

#[derive(Default)]
pub struct Failures {
    count: usize,
    examples: Vec<String>,
}

impl Failures {
    pub fn check(&mut self, ok: bool, message: std::fmt::Arguments<'_>) {
        if !ok {
            self.count = self.count.saturating_add(1);
            if self.examples.len() < 20 {
                self.examples.push(message.to_string());
            }
        }
    }

    #[track_caller]
    pub fn finish(self) {
        assert_eq!(
            self.count,
            0,
            "{} checks failed\n{}",
            self.count,
            self.examples.join("\n")
        );
    }
}

#[test]
fn diagnostic_limit_does_not_cap_failure_count() {
    let mut failures = Failures::default();
    for n in 0..=21 {
        failures.check(n == 0, format_args!("row {n}"));
    }
    assert_eq!(failures.count, 21);
    assert_eq!(failures.examples.len(), 20);
    assert_eq!(failures.examples[0], "row 1");
    assert_eq!(failures.examples[19], "row 20");
}

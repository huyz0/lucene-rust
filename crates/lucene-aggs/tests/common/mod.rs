/// Fixtures may compare several results per row. Count each disagreement,
/// but only format and retain the first few examples, even on a large corpus.
pub struct Mismatches {
    limit: usize,
    count: usize,
    examples: Vec<String>,
}

impl Mismatches {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            count: 0,
            examples: Vec::new(),
        }
    }

    pub fn check(&mut self, matches: bool, detail: std::fmt::Arguments<'_>) {
        if !matches {
            self.count = self.count.saturating_add(1);
            if self.examples.len() < self.limit {
                self.examples.push(detail.to_string());
            }
        }
    }

    #[track_caller]
    pub fn assert_empty(&self, rows: usize) {
        assert!(
            self.count == 0,
            "Found {} mismatches in the fixture (rows checked = {rows})\n{}",
            self.count,
            self.examples.join("\n"),
        );
    }
}

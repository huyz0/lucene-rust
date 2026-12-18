//! Count failed comparisons independently of the number of fixture rows.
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

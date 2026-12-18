//! Unit tests.
#![allow(clippy::arithmetic_side_effects)]

use super::*;
use crate::test_index::basic_index;

/// A writer that fails once `left` bytes were written.
struct FailAfter {
    left: usize,
}

impl Write for FailAfter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.left == 0 && !buf.is_empty() {
            return Err(std::io::Error::other("full"));
        }
        let n = self.left.min(buf.len());
        self.left -= n;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_failing_writer_fails_at_every_point() {
    let idx = basic_index();
    idx.with(|_, _, taxo| {
        let mut full = Vec::new();
        print_stats(taxo, &mut full, true).unwrap();
        // Every prefix of the output: the write that does not fit is the
        // error, wherever in the tree it falls.
        for left in 0..full.len() {
            let mut writer = FailAfter { left };
            let e = print_stats(taxo, &mut writer, true).unwrap_err();
            assert_eq!(writer.left, 0);
            assert!(
                matches!(e, Error::Store(lucene_store::Error::Io(_))),
                "{left}"
            );
        }
        print_stats(taxo, &mut FailAfter { left: full.len() }, true).unwrap();
    });
    // The usage line too.
    let e = run(&[], &mut FailAfter { left: 0 }).unwrap_err();
    assert!(matches!(e, Error::Store(_)));
}

#[test]
fn buffered_stats_leave_the_final_write_to_the_caller() {
    basic_index().with(|_, _, taxo| {
        let mut bytes = Vec::new();
        print_stats(taxo, &mut bytes, false).unwrap();
        // The caller can share the stream with subsequent reports. A full
        // destination becomes visible only when that caller flushes.
        for left in [bytes.len() - 1, bytes.len()] {
            let mut buffered =
                std::io::BufWriter::with_capacity(bytes.len() + 1, FailAfter { left });
            print_stats(taxo, &mut buffered, false).unwrap();
            assert_eq!(buffered.buffer(), bytes);
            assert_eq!(buffered.get_ref().left, left);
            if left == bytes.len() {
                buffered.flush().unwrap();
                assert!(buffered.buffer().is_empty());
            } else {
                assert_eq!(buffered.flush().unwrap_err().to_string(), "full");
                assert_eq!(buffered.buffer(), &bytes[left..]);
            }
        }
    });
}

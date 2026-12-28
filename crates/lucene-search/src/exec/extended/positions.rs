//! Lining up the slots of one document's phrase: steps over ascending lists of
//! positions.

/// Calls `on_match` with the index of each of the first slot's positions that
/// every other slot lines up with, `positions[k]` being slot `k`'s, sorted.
pub(super) fn first_slot_matches<P: AsRef<[i32]>>(
    positions: &[P],
    offsets: &[i32],
    mut on_match: impl FnMut(usize),
) {
    let Some((first, rest)) = positions.split_first() else {
        return;
    };
    for (i, &p) in first.as_ref().iter().enumerate() {
        let start = p.wrapping_sub(offsets[0]);
        let mut others = rest.iter().zip(&offsets[1..]);
        if others.all(|(o, &at)| o.as_ref().binary_search(&start.wrapping_add(at)).is_ok()) {
            on_match(i);
        }
    }
}

/// The start positions in `starts` (ascending) that a slot with the sorted
/// `positions` and `offset` still lines up with.
pub(super) fn keep_starts(starts: &mut Vec<i32>, positions: &[i32], offset: i32) {
    let mut at = 0;
    starts.retain(|&s| {
        let want = s.wrapping_add(offset);
        while at < positions.len() && positions[at] < want {
            at += 1;
        }
        at < positions.len() && positions[at] == want
    });
}

/// `buf[..split]` and `buf[split..]`, each ascending, merged into one
/// ascending run, duplicates kept (`scratch` is reused across calls).
pub(super) fn merge_runs(buf: &mut Vec<i32>, split: usize, scratch: &mut Vec<i32>) {
    let (a, b) = buf.split_at(split);
    if a.is_empty() || b.is_empty() || a[a.len() - 1] <= b[0] {
        return;
    }
    scratch.clear();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if b[j] < a[i] {
            scratch.push(b[j]);
            j += 1;
        } else {
            scratch.push(a[i]);
            i += 1;
        }
    }
    scratch.extend_from_slice(&a[i..]);
    scratch.extend_from_slice(&b[j..]);
    std::mem::swap(buf, scratch);
}

//! Orders commits against snapshots, so a snapshot sees whole commits and
//! no commit appears under one already opened.

use std::sync::{Condvar, Mutex, MutexGuard};

use crate::{Error, Result, Ts};

#[derive(Debug, Default)]
struct State {
    /// The commit being applied.
    in_flight: Option<Ts>,
    /// The newest timestamp a snapshot was opened at.
    max_snapshot: Ts,
    /// A commit stopped halfway.
    poisoned: bool,
}

/// See the module documentation.
#[derive(Debug, Default)]
pub(crate) struct Gate {
    state: Mutex<State>,
    done: Condvar,
}

impl Gate {
    /// The state stays consistent at every point a holder could panic (each
    /// writes one field), so a poisoned mutex is recovered.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Announces a commit at `ts`. Until the guard is finished, snapshots at
    /// `ts` or later wait. One commit at a time: the caller holds the
    /// index's writer lock.
    pub(crate) fn commit(&self, ts: Ts) -> Result<Commit<'_>> {
        let mut s = self.lock();
        if s.poisoned {
            return Err(Error::Poisoned);
        }
        if ts <= s.max_snapshot {
            return Err(Error::LateCommit {
                ts,
                snapshot: s.max_snapshot,
            });
        }
        s.in_flight = Some(ts);
        Ok(Commit {
            gate: self,
            mutating: false,
        })
    }

    /// Waits for a commit at or below `ts` that is being applied, then
    /// refuses any later one there.
    pub(crate) fn snapshot(&self, ts: Ts) -> Result<()> {
        let mut s = self.lock();
        // Raised before the wait, or commits below `ts` could follow each
        // other and hold this snapshot up for ever.
        s.max_snapshot = s.max_snapshot.max(ts);
        while !s.poisoned && s.in_flight.is_some_and(|t| t <= ts) {
            s = self.done.wait(s).unwrap_or_else(|e| e.into_inner());
        }
        if s.poisoned {
            return Err(Error::Poisoned);
        }
        Ok(())
    }
}

/// A commit being applied. Dropped after [`Commit::mutate`] and before
/// [`Commit::finish`], it poisons the gate: the index holds half of it.
pub(crate) struct Commit<'a> {
    gate: &'a Gate,
    mutating: bool,
}

impl Commit<'_> {
    /// From here on the index changes.
    pub(crate) fn mutate(&mut self) {
        self.mutating = true;
    }

    /// The commit is applied whole.
    pub(crate) fn finish(mut self) {
        self.mutating = false;
    }
}

impl Drop for Commit<'_> {
    fn drop(&mut self) {
        let mut s = self.gate.lock();
        s.in_flight = None;
        s.poisoned |= self.mutating;
        drop(s);
        self.gate.done.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_snapshot_waits_for_a_commit_below_it_only() {
        let gate = Gate::default();
        let c = gate.commit(10).unwrap();
        gate.snapshot(9).unwrap();
        std::thread::scope(|s| {
            let (tx, rx) = std::sync::mpsc::channel();
            let g = &gate;
            s.spawn(move || {
                g.snapshot(10).unwrap();
                tx.send(()).unwrap();
            });
            assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
            c.finish();
            rx.recv().unwrap();
        });
        assert!(matches!(
            gate.commit(10),
            Err(Error::LateCommit {
                ts: 10,
                snapshot: 10
            })
        ));
        gate.commit(11).unwrap().finish();
    }

    #[test]
    fn a_commit_dropped_before_it_changes_anything_leaves_the_gate_open() {
        let gate = Gate::default();
        drop(gate.commit(5).unwrap());
        gate.snapshot(5).unwrap();
    }

    #[test]
    fn a_commit_dropped_halfway_poisons_the_gate() {
        let gate = Gate::default();
        let mut c = gate.commit(5).unwrap();
        c.mutate();
        drop(c);
        assert!(matches!(gate.snapshot(5), Err(Error::Poisoned)));
        assert!(matches!(gate.commit(6), Err(Error::Poisoned)));
    }
}

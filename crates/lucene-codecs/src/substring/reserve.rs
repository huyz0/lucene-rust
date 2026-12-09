//! A caller's memory budget for the substring format: [`Reserve`] asks for
//! bytes and answers a [`Permit`] that gives them back when dropped.
//!
//! A query carries one ([`Reserve`] in the search crate) for the blocks it
//! decompresses; a flush or merge runs inside [`with_write_reserve`] for the
//! gram map [`super::write_footprint`] bounds. Without one nothing is asked.

use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

/// Held while the reserved bytes are in use; dropping it returns them.
pub type Permit = Box<dyn Send>;

/// Asks for `bytes`; `None` refuses them.
#[derive(Clone)]
pub struct Reserve(Arc<dyn Fn(u64) -> Option<Permit> + Send + Sync>);

impl Reserve {
    /// A reserve answering through `f`.
    pub fn new(f: impl Fn(u64) -> Option<Permit> + Send + Sync + 'static) -> Self {
        Reserve(Arc::new(f))
    }

    /// Asks for `bytes`.
    #[must_use]
    pub fn acquire(&self, bytes: u64) -> Option<Permit> {
        (self.0)(bytes)
    }
}

impl fmt::Debug for Reserve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Reserve")
    }
}

thread_local! {
    static WRITE: RefCell<Option<Reserve>> = const { RefCell::new(None) };
}

/// Restores the previous write reserve, also when `f` panics.
struct Restore(Option<Reserve>);

impl Drop for Restore {
    fn drop(&mut self) {
        let previous = self.0.take();
        WRITE.with(|w| *w.borrow_mut() = previous);
    }
}

/// Runs `f` with `reserve` guarding every substring field it writes on this
/// thread: a flush or merge that builds one asks for its
/// [`super::write_footprint`] first and fails when refused. The reserve is
/// thread-bound, so `f` must write on the calling thread.
pub fn with_write_reserve<R>(reserve: Reserve, f: impl FnOnce() -> R) -> R {
    let previous = WRITE.with(|w| w.borrow_mut().replace(reserve));
    let _restore = Restore(previous);
    f()
}

/// The write reserve in force on this thread, if any.
pub(crate) fn write_reserve() -> Option<Reserve> {
    WRITE.with(|w| w.borrow().clone())
}

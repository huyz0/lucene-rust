//! Mapping the library's memory accounting ([`lucene_util::memory`]) onto
//! statuses.

use lucene_util::memory::{Exceeded, Reason};

use crate::status::{set_last_error, Status};

/// The status and message for a request a bound or cancel stopped.
pub fn exceeded(e: &Exceeded) -> Status {
    set_last_error(e.message.clone());
    match e.reason {
        Reason::Cancelled => Status::Cancelled,
        Reason::Request | Reason::Process => Status::MemoryLimit,
    }
}

#[test]
fn cancellation_and_memory_refusals_keep_their_distinct_statuses() {
    for (reason, expected) in [
        (Reason::Request, Status::MemoryLimit),
        (Reason::Process, Status::MemoryLimit),
        (Reason::Cancelled, Status::Cancelled),
    ] {
        let message = format!("stopped by {reason:?}");
        let failure = Exceeded { reason, message };
        assert_eq!(exceeded(&failure), expected);
        assert_eq!(crate::status::last_error(), failure.message);
    }
}

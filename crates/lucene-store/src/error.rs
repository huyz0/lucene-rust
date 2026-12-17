use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("unexpected end of input at offset {offset}")]
    Eof { offset: usize },
    #[error("malformed vint/vlong: too many bytes")]
    MalformedVarint,
    #[error("corrupted index: {0}")]
    Corrupted(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Port of `LockObtainFailedException`: a lock (in practice
    /// `write.lock`) is held elsewhere -- by another process, or by another
    /// writer in this one.
    #[error("lock obtain failed: {0}")]
    LockObtainFailed(String),
    /// Port of `LockReleaseFailedException`: a lock could not be released
    /// cleanly, and the directory may need manual intervention.
    #[error("lock release failed: {0}")]
    LockReleaseFailed(String),
    /// Port of `AlreadyClosedException` where it survives ownership: a lock
    /// that was released, or invalidated behind its holder's back.
    #[error("already closed: {0}")]
    AlreadyClosed(String),
    /// Port of `IllegalArgumentException` from the store package's
    /// constructors and `NRTCachingDirectory.rename`.
    #[error("illegal argument: {0}")]
    IllegalArgument(String),
}

#[derive(Debug, Error)]
#[error("{message}")]
struct LocalInputCapacity {
    message: String,
    shortfall: Option<u64>,
}

impl Error {
    /// A local input could not reserve capacity for this request.
    pub fn local_input_capacity(message: String) -> Self {
        Self::local_input_refusal(message, None)
    }

    /// An admission refusal with the budget state at the time it failed.
    /// A request larger than the entire quota cannot be helped by eviction.
    pub fn local_input_shortfall(message: String, in_use: u64, requested: u64, limit: u64) -> Self {
        let shortfall =
            (requested <= limit).then(|| requested.saturating_sub(limit.saturating_sub(in_use)));
        Self::local_input_refusal(message, shortfall)
    }

    fn local_input_refusal(message: String, shortfall: Option<u64>) -> Self {
        Self::Io(std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            LocalInputCapacity { message, shortfall },
        ))
    }

    /// Whether a local input explicitly failed capacity admission.
    pub fn is_local_input_capacity(&self) -> bool {
        matches!(
            self,
            Self::Io(error) if error.get_ref().is_some_and(|cause| cause.is::<LocalInputCapacity>())
        )
    }

    /// The bytes this local input needed freed when admission failed.
    /// Unknown refusals and requests too large for their quota return `None`.
    pub fn local_input_shortfall_bytes(&self) -> Option<u64> {
        let Self::Io(error) = self else {
            return None;
        };
        error
            .get_ref()?
            .downcast_ref::<LocalInputCapacity>()?
            .shortfall
    }
    /// `NoSuchFileException`/`FileNotFoundException`: the `catch` clauses
    /// `FileSwitchDirectory.listAll` and `NRTCachingDirectory.slowFileExists`
    /// narrow on.
    pub fn is_no_such_file(&self) -> bool {
        matches!(self, Error::Io(e) if e.kind() == std::io::ErrorKind::NotFound)
    }

    /// Java's `NoSuchFileException(message)`.
    pub(crate) fn no_such_file(message: impl Into<String>) -> Self {
        Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            message.into(),
        ))
    }

    /// Java's `FileAlreadyExistsException(message)`.
    pub(crate) fn file_already_exists(message: impl Into<String>) -> Self {
        Error::Io(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            message.into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_refusals_report_only_recoverable_shortfalls() {
        let unknown = Error::local_input_capacity("busy".into());
        assert!(unknown.is_local_input_capacity());
        assert_eq!(unknown.local_input_shortfall_bytes(), None);
        assert_eq!(unknown.to_string(), "busy");
        for (in_use, requested, want) in [(80, 30, Some(10)), (120, 30, Some(30)), (0, 101, None)] {
            let refusal = Error::local_input_shortfall("quota".into(), in_use, requested, 100);
            assert!(refusal.is_local_input_capacity());
            assert_eq!(refusal.local_input_shortfall_bytes(), want);
        }
        for other in [
            Error::Io(std::io::ErrorKind::WouldBlock.into()),
            Error::Corrupted("busy".into()),
        ] {
            assert!(!other.is_local_input_capacity());
            assert_eq!(other.local_input_shortfall_bytes(), None);
        }
    }

    #[test]
    fn io_helpers_carry_the_java_exception_kind() {
        assert!(Error::no_such_file("x").is_no_such_file());
        let e = Error::file_already_exists("y");
        assert!(matches!(&e, Error::Io(io) if io.kind() == std::io::ErrorKind::AlreadyExists));
        assert!(!e.is_no_such_file());
        assert!(!Error::Corrupted("z".into()).is_no_such_file());
        assert_eq!(
            Error::LockObtainFailed("held".into()).to_string(),
            "lock obtain failed: held"
        );
        assert_eq!(
            Error::LockReleaseFailed("r".into()).to_string(),
            "lock release failed: r"
        );
        assert_eq!(
            Error::AlreadyClosed("c".into()).to_string(),
            "already closed: c"
        );
        assert_eq!(
            Error::IllegalArgument("a".into()).to_string(),
            "illegal argument: a"
        );
    }
}

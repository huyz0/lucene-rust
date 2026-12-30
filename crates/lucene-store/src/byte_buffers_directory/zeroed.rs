//! One allocation of a file's known length, for a caller that fills a file
//! in place before handing it to a directory that keeps files in memory
//! ([`Directory::write_file`](crate::Directory::write_file)).

use std::sync::Arc;

use crate::error::{Error, Result};

/// The most bytes [`zeroed_bytes`] allocates at once: far past any memory,
/// short of where an allocation of it would panic.
const MOST: u64 = 0x4000_0000_0000_0000;

/// `len` zero bytes in one allocation, asked of the allocator as zeroed
/// memory: a large one is fresh pages the kernel already zeroed, so no pass
/// writes zeros over bytes about to be written. Fill them through
/// [`Arc::get_mut`] (the allocation is not shared yet), then hand them to
/// [`Directory::write_file`](crate::Directory::write_file). The whole of
/// `len` is allocated now, so it must be within the caller's memory bound.
///
/// # Errors
/// A `len` no allocation of this process can hold.
pub fn zeroed_bytes(len: u64) -> Result<Arc<[u8]>> {
    let len = usize::try_from(len)
        .ok()
        .filter(|_| len <= MOST)
        .ok_or_else(|| {
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("{len} bytes do not fit in memory"),
            ))
        })?;
    let zeroed = Arc::<[u8]>::new_zeroed_slice(len);
    // SAFETY: `new_zeroed_slice` returns memory whose every byte is zero,
    // and zero is a valid `u8`.
    #[allow(unsafe_code)]
    let bytes = unsafe { zeroed.assume_init() };
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::zeroed_bytes;
    use crate::{ByteBuffersDirectory, Directory};

    #[test]
    fn zeroed_bytes_are_zero_unshared_and_refused_past_memory() {
        let mut bytes = zeroed_bytes(5).unwrap();
        assert_eq!(&*bytes, &[0; 5]);
        Arc::get_mut(&mut bytes)
            .expect("unshared")
            .copy_from_slice(b"abcde");
        assert_eq!(&*bytes, b"abcde");
        assert!(zeroed_bytes(u64::MAX).is_err());
        assert!(zeroed_bytes(0).unwrap().is_empty());
    }

    #[test]
    fn a_memory_directory_takes_the_bytes_without_a_copy() {
        let dir = ByteBuffersDirectory::new();
        assert!(dir.keeps_files_in_memory());
        let bytes: Arc<[u8]> = Arc::from(&b"hello"[..]);
        dir.write_file("f", Arc::clone(&bytes)).unwrap();
        assert_eq!(dir.file_length("f").unwrap(), 5);
        assert_eq!(&*dir.open("f").unwrap(), b"hello");
        // Held, not copied: the directory shares the caller's allocation.
        assert!(Arc::strong_count(&bytes) > 1);
        assert!(
            dir.write_file("f", bytes).is_err(),
            "an existing name is refused"
        );
    }

    #[test]
    fn a_directory_without_memory_files_writes_them_through_an_output() {
        let tmp = std::env::temp_dir().join(format!("lucene-write-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let dir = crate::FsDirectory::open(&tmp);
        assert!(!dir.keeps_files_in_memory());
        dir.write_file("f", Arc::from(&b"abc"[..])).unwrap();
        assert_eq!(dir.file_length("f").unwrap(), 3);
        let boxed: Box<dyn Directory> = Box::new(ByteBuffersDirectory::new());
        assert!(boxed.keeps_files_in_memory(), "a wrapper forwards it");
        boxed.write_file("g", Arc::from(&b"xy"[..])).unwrap();
        assert_eq!(boxed.file_length("g").unwrap(), 2);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

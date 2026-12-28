#![cfg(test)]
use super::*;
use crate::data_output::DataOutput;
use crate::index_output::IndexOutput;
use crate::lock::NoLockFactory;

fn write(dir: &dyn Directory, name: &str, bytes: &[u8]) -> u64 {
    let mut out = dir.create_output(name).unwrap();
    out.write_bytes(bytes);
    out.close().unwrap()
}

#[test]
fn written_files_read_back_and_list_sorted() {
    let dir = ByteBuffersDirectory::new();
    let checksum = write(&dir, "b.dat", b"hello");
    assert_eq!(checksum, crc32fast::hash(b"hello") as u64);
    write(&dir, "a.dat", b"");
    assert_eq!(dir.list_all().unwrap(), vec!["a.dat", "b.dat"]);
    let input = dir.open("b.dat").unwrap();
    assert_eq!(&*input, b"hello");
    assert_eq!(format!("{input:?}"), "Input::Shared(5 bytes)");
    assert_eq!(dir.file_length("b.dat").unwrap(), 5);
    assert_eq!(dir.file_length("a.dat").unwrap(), 0);
    assert!(dir.file_exists("a.dat"));
    assert!(!dir.file_exists("c.dat"));
    assert!(dir.pending_deletions().unwrap().is_empty());
    dir.sync(&["b.dat".to_string()]).unwrap();
    dir.sync_meta_data().unwrap();
    assert!(dir.fs_directory_path().is_none());
    assert!(format!("{dir:?}").contains("SingleInstanceLockFactory"));
}

#[test]
fn an_open_output_is_listed_empty_and_unreadable() {
    let dir = ByteBuffersDirectory::default();
    let mut out = dir.create_output("_0.fdt").unwrap();
    out.write_bytes(b"abc");
    assert_eq!(out.file_pointer(), 3);
    assert!(out.path().is_none());
    assert_eq!(dir.list_all().unwrap(), vec!["_0.fdt"]);
    assert_eq!(dir.file_length("_0.fdt").unwrap(), 0);
    let err = dir.open("_0.fdt").unwrap_err();
    assert!(
        matches!(&err, Error::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied),
        "{err}"
    );
    out.close().unwrap();
    assert_eq!(&*dir.open("_0.fdt").unwrap(), b"abc");
}

#[test]
fn a_file_is_written_once() {
    let dir = ByteBuffersDirectory::new();
    write(&dir, "x", b"1");
    let err = dir.create_output("x").unwrap_err();
    assert!(
        matches!(&err, Error::Io(e) if e.kind() == std::io::ErrorKind::AlreadyExists),
        "{err}"
    );
}

#[test]
fn missing_files_are_no_such_file() {
    let dir = ByteBuffersDirectory::new();
    assert!(dir.open("nope").unwrap_err().is_no_such_file());
    assert!(dir.file_length("nope").unwrap_err().is_no_such_file());
    assert!(dir.delete_file("nope").unwrap_err().is_no_such_file());
    assert!(dir.rename("nope", "x").unwrap_err().is_no_such_file());
}

#[test]
fn rename_moves_and_refuses_to_overwrite() {
    let dir = ByteBuffersDirectory::new();
    write(&dir, "pending_segments_1", b"commit");
    write(&dir, "other", b"o");
    dir.rename("pending_segments_1", "segments_1").unwrap();
    assert_eq!(dir.list_all().unwrap(), vec!["other", "segments_1"]);
    assert_eq!(&*dir.open("segments_1").unwrap(), b"commit");
    let err = dir.rename("other", "segments_1").unwrap_err();
    assert!(
        matches!(&err, Error::Io(e) if e.kind() == std::io::ErrorKind::AlreadyExists),
        "{err}"
    );
    // An output renamed while open publishes under its new name.
    let mut out = dir.create_output("tmp").unwrap();
    dir.rename("tmp", "final").unwrap();
    out.write_bytes(b"late");
    out.close().unwrap();
    assert_eq!(&*dir.open("final").unwrap(), b"late");
}

#[test]
fn delete_removes_and_a_later_close_is_harmless() {
    let dir = ByteBuffersDirectory::new();
    write(&dir, "a", b"1");
    dir.delete_file("a").unwrap();
    assert!(dir.list_all().unwrap().is_empty());
    let out = dir.create_output("b").unwrap();
    dir.delete_file("b").unwrap();
    out.close().unwrap();
    assert!(!dir.file_exists("b"));
    assert_eq!(dir.remove_entry("b"), None);
}

#[test]
fn temp_outputs_get_fresh_names() {
    let dir = ByteBuffersDirectory::new();
    // Occupy the first name the counter will produce.
    write(&dir, "_0_sort_0.tmp", b"taken");
    let a = dir.create_temp_output("_0", "sort").unwrap();
    let b = dir.create_temp_output("_0", "sort").unwrap();
    assert_eq!(a.name(), "_0_sort_1.tmp");
    assert_eq!(b.name(), "_0_sort_2.tmp");
    a.close().unwrap();
    b.close().unwrap();
    assert_eq!(dir.list_all().unwrap().len(), 3);
}

#[test]
fn copy_from_copies_between_directories() {
    let src = ByteBuffersDirectory::new();
    let dst = ByteBuffersDirectory::new();
    write(&src, "a", b"payload");
    dst.copy_from(&src, "a", "b").unwrap();
    assert_eq!(&*dst.open("b").unwrap(), b"payload");
    // A missing source fails and leaves no partial destination.
    assert!(dst.copy_from(&src, "missing", "c").is_err());
    assert!(!dst.file_exists("c"));
}

#[test]
fn default_lock_factory_is_per_directory() {
    let a = ByteBuffersDirectory::new();
    let b = ByteBuffersDirectory::new();
    let held = a.obtain_lock("write.lock").unwrap();
    assert!(matches!(
        a.obtain_lock("write.lock"),
        Err(Error::LockObtainFailed(_))
    ));
    let _other = b.obtain_lock("write.lock").unwrap();
    held.close().unwrap();
    a.obtain_lock("write.lock").unwrap();

    let none = ByteBuffersDirectory::with_lock_factory(Arc::new(NoLockFactory));
    let _x = none.obtain_lock("write.lock").unwrap();
    let _y = none.obtain_lock("write.lock").unwrap();
}

#[test]
fn publish_hook_sees_only_files_still_listed() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let hook_seen = Arc::clone(&seen);
    let dir = ByteBuffersDirectory::with_publish_hook(Arc::new(move |len| {
        hook_seen.lock().unwrap().push(len)
    }));
    write(&dir, "kept", b"1234");
    let out = dir.create_output("dropped").unwrap();
    dir.delete_file("dropped").unwrap();
    out.close().unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![4]);
    assert_eq!(dir.remove_entry("kept"), Some(4));
}

#[test]
fn a_sized_file_reads_back_with_its_checksum() {
    let dir = ByteBuffersDirectory::new();
    let mut out = dir.create_output_sized("_0.si", 11).unwrap();
    // An open sized file is listed and unreadable, as any open output.
    assert_eq!(dir.file_length("_0.si").unwrap(), 0);
    assert!(dir.open("_0.si").is_err());
    out.write_bytes(b"hello ");
    out.write_byte(b'w');
    out.write_bytes(b"orld");
    assert_eq!(out.close().unwrap(), crc32fast::hash(b"hello world") as u64);
    assert_eq!(&*dir.open("_0.si").unwrap(), b"hello world");
    let empty = dir.create_output_sized("empty", 0).unwrap();
    empty.close().unwrap();
    assert_eq!(dir.file_length("empty").unwrap(), 0);
    assert!(dir.open("empty").is_ok());
}

#[test]
fn a_sized_file_written_short_or_long_publishes_nothing() {
    let dir = ByteBuffersDirectory::new();
    let mut short = dir.create_output_sized("short", 4).unwrap();
    short.write_bytes(b"abc");
    let err = short.close().unwrap_err().to_string();
    assert!(
        err.contains("short: 3 bytes written to a file sized 4 bytes"),
        "{err}"
    );
    assert!(dir.open("short").is_err());

    let mut long = dir.create_output_sized("long", 2).unwrap();
    long.write_bytes(&[1u8; 9000]);
    let err = long.close().unwrap_err().to_string();
    assert!(
        err.contains("long: 9000 bytes written to a file sized 2 bytes"),
        "{err}"
    );
    assert!(dir.open("long").is_err());

    // A long write buffered below the output's chunk fails at close too.
    let mut buffered = dir.create_output_sized("buffered", 2).unwrap();
    buffered.write_bytes(b"abc");
    assert!(buffered.close().is_err());
    assert!(dir.open("buffered").is_err());
}

#[test]
fn a_sized_file_refuses_a_taken_name_and_reports_its_size() {
    let published = Arc::new(AtomicU64::new(0));
    let seen = Arc::clone(&published);
    let dir = ByteBuffersDirectory::with_publish_hook(Arc::new(move |len| {
        seen.fetch_add(len, Ordering::Relaxed);
    }));
    write(&dir, "a", b"xy");
    assert!(dir.create_output_sized("a", 1).is_err());
    let mut out = dir.create_output_sized("b", 3).unwrap();
    out.write_bytes(b"abc");
    out.close().unwrap();
    assert_eq!(published.load(Ordering::Relaxed), 5);
    // Deleted while open: published into nothing, and not reported.
    let mut gone = dir.create_output_sized("c", 1).unwrap();
    gone.write_byte(1);
    dir.delete_file("c").unwrap();
    gone.close().unwrap();
    assert_eq!(published.load(Ordering::Relaxed), 5);
}

#[test]
fn a_directory_without_sized_files_ignores_the_length() {
    let tmp = lucene_util::test_support::TempDir::new("sized");
    let dir = crate::FsDirectory::open(&*tmp);
    let mut out = dir.create_output_sized("a", 99).unwrap();
    out.write_bytes(b"ab");
    out.close().unwrap();
    assert_eq!(dir.file_length("a").unwrap(), 2);
}

#[test]
fn a_sized_file_too_large_for_memory_is_refused() {
    let dir = ByteBuffersDirectory::new();
    let err = dir
        .create_output_sized("huge", u64::MAX)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("huge: 18446744073709551615 bytes do not fit in memory"),
        "{err}"
    );
    assert!(!dir.file_exists("huge"));
}

#[test]
fn a_sized_file_filled_in_pieces_from_threads_reads_back_once_published() {
    let dir = ByteBuffersDirectory::new();
    let shared: &dyn Directory = &dir;
    let mut file = shared.create_sized_file("_0.fdt", 10).unwrap().unwrap();
    assert_eq!(file.name(), "_0.fdt");
    assert_eq!(file.name_and_bytes_mut().0, "_0.fdt");
    assert_eq!(format!("{file:?}"), "SizedFile(_0.fdt, 10 bytes)");
    // Listed and unreadable until published.
    assert!(dir.file_exists("_0.fdt"));
    assert!(dir.open("_0.fdt").is_err());
    std::thread::scope(|s| {
        for (i, piece) in file.bytes_mut().chunks_mut(4).enumerate() {
            s.spawn(move || piece.fill(i as u8 + 1));
        }
    });
    assert_eq!(file.publish(), 10);
    assert_eq!(
        &*dir.open("_0.fdt").unwrap(),
        [1, 1, 1, 1, 2, 2, 2, 2, 3, 3]
    );
}

#[test]
fn a_sized_file_refuses_what_a_sized_output_refuses() {
    let dir = ByteBuffersDirectory::new();
    write(&dir, "a", b"x");
    assert!(dir.create_sized_file("a", 1).is_err());
    assert!(dir.create_sized_file("huge", u64::MAX).is_err());
    assert!(!dir.file_exists("huge"));
    // Dropped unpublished: listed, unreadable, deletable.
    drop(dir.create_sized_file("dropped", 3).unwrap());
    assert!(dir.open("dropped").is_err());
    dir.delete_file("dropped").unwrap();
}

#[test]
fn a_directory_without_sized_files_has_none() {
    let tmp = lucene_util::test_support::TempDir::new("sized-file");
    let dir = crate::FsDirectory::open(&*tmp);
    assert!(dir.create_sized_file("a", 3).unwrap().is_none());
}

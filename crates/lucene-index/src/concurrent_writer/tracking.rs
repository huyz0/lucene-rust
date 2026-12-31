//! The directory wrapper that tracks created files and the guard that retires a flushed buffer's graphs.

use super::lock;
use lucene_store::{Directory, FsIndexOutput, Input};
use std::sync::Mutex;

/// A [`Directory`] that records every file created through it, so a build
/// that fails can delete exactly its own files -- Java's
/// `TrackingDirectoryWrapper`. `IndexFileDeleter::refresh` would instead
/// delete every unreferenced file, including another thread's segment in the
/// middle of being written.
pub(crate) struct TrackingDirectory<'a> {
    inner: &'a dyn Directory,
    created: Mutex<Vec<String>>,
}

impl<'a> TrackingDirectory<'a> {
    pub(crate) fn new(inner: &'a dyn Directory) -> Self {
        TrackingDirectory {
            inner,
            created: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn created(&self) -> Vec<String> {
        lock(&self.created).clone()
    }
}

impl Directory for TrackingDirectory<'_> {
    fn list_all(&self) -> lucene_store::Result<Vec<String>> {
        self.inner.list_all()
    }

    fn open(&self, name: &str) -> lucene_store::Result<Input> {
        self.inner.open(name)
    }

    fn open_aligned(&self, name: &str, alignment: usize) -> lucene_store::Result<Input> {
        self.inner.open_aligned(name, alignment)
    }
    fn open_member(
        &self,
        container: &str,
        offset: u64,
        len: u64,
        member: &str,
    ) -> lucene_store::Result<Option<Input>> {
        self.inner.open_member(container, offset, len, member)
    }

    fn create_output(&self, name: &str) -> lucene_store::Result<FsIndexOutput> {
        let output = self.inner.create_output(name)?;
        lock(&self.created).push(name.to_string());
        Ok(output)
    }

    fn create_output_with_estimate(
        &self,
        name: &str,
        estimated_bytes: Option<u64>,
    ) -> lucene_store::Result<FsIndexOutput> {
        let output = self
            .inner
            .create_output_with_estimate(name, estimated_bytes)?;
        lock(&self.created).push(name.to_string());
        Ok(output)
    }

    fn sync(&self, names: &[String]) -> lucene_store::Result<()> {
        self.inner.sync(names)
    }

    fn create_temp_output(
        &self,
        prefix: &str,
        suffix: &str,
    ) -> lucene_store::Result<FsIndexOutput> {
        self.inner.create_temp_output(prefix, suffix)
    }

    fn create_temp_output_with_estimate(
        &self,
        prefix: &str,
        suffix: &str,
        estimated_bytes: Option<u64>,
    ) -> lucene_store::Result<FsIndexOutput> {
        self.inner
            .create_temp_output_with_estimate(prefix, suffix, estimated_bytes)
    }

    fn rename(&self, source: &str, dest: &str) -> lucene_store::Result<()> {
        self.inner.rename(source, dest)?;
        let mut created = lock(&self.created);
        if let Some(name) = created.iter_mut().find(|n| *n == source) {
            *name = dest.to_string();
        }
        Ok(())
    }

    fn delete_file(&self, name: &str) -> lucene_store::Result<()> {
        self.inner.delete_file(name)
    }

    fn sync_meta_data(&self) -> lucene_store::Result<()> {
        self.inner.sync_meta_data()
    }

    fn obtain_lock(&self, name: &str) -> lucene_store::Result<Box<dyn lucene_store::Lock>> {
        self.inner.obtain_lock(name)
    }

    fn file_length(&self, name: &str) -> lucene_store::Result<u64> {
        self.inner.file_length(name)
    }

    fn pending_deletions(&self) -> lucene_store::Result<std::collections::BTreeSet<String>> {
        self.inner.pending_deletions()
    }

    fn fs_directory_path(&self) -> Option<&std::path::Path> {
        self.inner.fs_directory_path()
    }
}

/// Retires a flushed buffer's graphs when dropped ([`BufferGraph::retire`]).
///
/// [`BufferGraph::retire`]: lucene_codecs::buffer_vectors::BufferGraph::retire
pub(super) struct RetireGraphs<'a>(pub(super) &'a [crate::index_writer::BufferGraphField]);

impl Drop for RetireGraphs<'_> {
    fn drop(&mut self) {
        for g in self.0 {
            g.graph.retire();
        }
    }
}

#[test]
fn creation_history_is_independent_of_current_directory_contents() {
    use lucene_store::{ByteBuffersDirectory, DataOutput};
    let dir = ByteBuffersDirectory::new();
    let tracked = TrackingDirectory::new(&dir);
    let lock = tracked.obtain_lock("writer.lock").unwrap();
    assert!(dir.obtain_lock("writer.lock").is_err());
    drop(lock);
    let mut out = tracked.create_output_with_estimate("a", Some(3)).unwrap();
    out.write_bytes(b"abc");
    out.close().unwrap();
    tracked.sync(&["a".into()]).unwrap();
    tracked.rename("a", "b").unwrap();
    tracked.sync_meta_data().unwrap();
    assert_eq!(tracked.file_length("b").unwrap(), 3);
    assert_eq!(&tracked.open("b").unwrap()[..], b"abc");
    assert_eq!(&tracked.open_aligned("b", 4096).unwrap()[..], b"abc");
    assert!(tracked.open_aligned("b", 1).is_err());
    assert!(tracked.open_member("b", 1, 2, "member").unwrap().is_none());
    assert_eq!(tracked.list_all().unwrap(), ["b"]);
    tracked.delete_file("b").unwrap();
    assert!(tracked.pending_deletions().unwrap().is_empty());
    assert!(dir.list_all().unwrap().is_empty());
    assert_eq!(
        tracked.created(),
        ["b"],
        "a renamed file is tracked by its new name"
    );
}

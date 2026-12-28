#![cfg(test)]
//! A directory whose operations a test can refuse, one by one.

use lucene_store::directory::{FsDirectory, Input};
use lucene_store::index_output::{CloseVerdict, OutputFaults, WriteVerdict};
use lucene_store::{Directory, FsIndexOutput, Lock, Result};

/// What is about to happen to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Open,
    Create,
    /// The output has flushed its bytes and is closing.
    Close,
    Rename,
    Delete,
}

type Hook = std::sync::Arc<dyn Fn(Op, &str) -> std::io::Result<()> + Send + Sync>;

/// `inner`, asking `hook` before every [`Op`]; an error refuses it.
pub(crate) struct HookDirectory {
    pub(crate) inner: FsDirectory,
    hook: Hook,
}

impl HookDirectory {
    pub(crate) fn new(
        inner: FsDirectory,
        hook: impl Fn(Op, &str) -> std::io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        HookDirectory {
            inner,
            hook: std::sync::Arc::new(hook),
        }
    }
}

struct CloseHook(Hook);

impl OutputFaults for CloseHook {
    fn before_write(&mut self, _: &str, _: usize) -> WriteVerdict {
        WriteVerdict::Write
    }
    fn on_close(&mut self, name: &str) -> CloseVerdict {
        match (self.0)(Op::Close, name) {
            Ok(()) => CloseVerdict::Close,
            Err(e) => CloseVerdict::FailAfterFlush(e),
        }
    }
}

impl Directory for HookDirectory {
    fn list_all(&self) -> Result<Vec<String>> {
        self.inner.list_all()
    }
    fn open(&self, name: &str) -> Result<Input> {
        (self.hook)(Op::Open, name)?;
        self.inner.open(name)
    }
    fn create_output(&self, name: &str) -> Result<FsIndexOutput> {
        (self.hook)(Op::Create, name)?;
        let mut out = self.inner.create_output(name)?;
        out.set_faults(Box::new(CloseHook(self.hook.clone())));
        Ok(out)
    }
    fn sync(&self, names: &[String]) -> Result<()> {
        self.inner.sync(names)
    }
    fn rename(&self, source: &str, dest: &str) -> Result<()> {
        (self.hook)(Op::Rename, source)?;
        self.inner.rename(source, dest)
    }
    fn delete_file(&self, name: &str) -> Result<()> {
        (self.hook)(Op::Delete, name)?;
        self.inner.delete_file(name)
    }
    fn sync_meta_data(&self) -> Result<()> {
        self.inner.sync_meta_data()
    }
    fn obtain_lock(&self, name: &str) -> Result<Box<dyn Lock>> {
        self.inner.obtain_lock(name)
    }
}

use gostd::errors::{self, Error, Result};
use gostd::path;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, Write};
use std::rc::Rc;

/// before the temporary file is created
pub const STAGE_CREATE: &str = "create";

/// before each write to the temporary file
pub const STAGE_WRITE: &str = "write";

/// before the temporary file's mode is set
pub const STAGE_CHMOD: &str = "chmod";

/// before the temporary file is synced
pub const STAGE_SYNC: &str = "sync";

/// before the temporary file is closed
pub const STAGE_CLOSE: &str = "close";

/// before the temporary file replaces the target
pub const STAGE_RENAME: &str = "rename";

/// after the rename, before the directory sync
pub const STAGE_DIR_SYNC: &str = "dirsync";

/// FaultHook is called at a save stage with the stage and the temporary
/// file's name (the target's for StageDirSync, "" before creation). An
/// error fails the stage.
pub type FaultHook = Rc<dyn Fn(&str, &str) -> Result<()>>;

/// Hooks are the installed fault hooks: the one every save feeds, and those
/// SetFaultHookFor scoped to one target. They are per thread, as is all a
/// package holds.
#[derive(Default)]
struct Hooks {
    global: Option<FaultHook>,
    scoped: HashMap<String, FaultHook>,
}

thread_local!(static HOOKS: RefCell<Hooks> = RefCell::default());

/// SetFaultHook installs fn as the save fault hook and returns a function
/// that removes it. It exists for tests of atomicity, in this package and
/// in internal/pptx/ops; production code never calls it (the architecture test
/// enforces that).
pub fn set_fault_hook(fn_: FaultHook) -> Rc<dyn Fn()> {
    let prev = HOOKS.with_borrow_mut(|h| h.global.replace(fn_));
    Rc::new(move || HOOKS.with_borrow_mut(|h| h.global = prev.clone()))
}

/// SetFaultHookFor is SetFaultHook for the saves of one document only:
/// saves whose target is dst, and saves of a package opened from dst to
/// another file (a plan's snapshots), which a process-wide hook sees as
/// well. Tests saving other documents at the same time (parallel corpus
/// runs) neither see the fault nor feed the hook. A scoped hook runs
/// before the global one.
pub fn set_fault_hook_for(dst: &str, fn_: FaultHook) -> Rc<dyn Fn()> {
    let key = path::clean(dst);
    let prev = HOOKS.with_borrow_mut(|h| h.scoped.insert(key.clone(), fn_));
    Rc::new(move || {
        HOOKS.with_borrow_mut(|h| match &prev {
            Some(p) => h.scoped.insert(key.clone(), p.clone()),
            None => h.scoped.remove(&key),
        });
    })
}

/// faultScope is what a save is of: its target and the path of the
/// package it writes ("" for one opened from memory).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FaultScope {
    pub(crate) dst: String,
    pub(crate) src: String,
}

/// fault runs the hooks for a save stage.
pub(crate) fn fault(at: &FaultScope, stage: &str, file: &str) -> Result<()> {
    // Clones: a hook may save, or install a hook, itself.
    let (scoped, global) = HOOKS.with_borrow(|h| {
        if h.scoped.is_empty() {
            return (None, h.global.clone());
        }
        let mut scoped = h.scoped.get(&path::clean(&at.dst));
        if scoped.is_none() && !at.src.is_empty() {
            scoped = h.scoped.get(&path::clean(&at.src));
        }
        (scoped.cloned(), h.global.clone())
    });
    for hook in [scoped, global].into_iter().flatten() {
        hook(stage, file)?;
    }
    Ok(())
}

/// faultWriter passes each write of a save to the temporary file through
/// the fault hook, and keeps the first error, so atomicWrite can tell a
/// failure to write the file from a failure of fill itself (a damaged
/// member it copies, a part that does not serialise), which is not a
/// *WriteError.
pub(crate) struct FaultWriter<'a> {
    pub(crate) w: &'a std::fs::File,
    /// name is the file's, for errors.
    pub(crate) name: &'a str,
    pub(crate) at: &'a FaultScope,
    pub(crate) err: Option<Error>,
}

impl Write for FaultWriter<'_> {
    /// Write runs the write fault hook, then writes b to the file.
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let mut w = self.w;
        let done = fault(self.at, STAGE_WRITE, "").and_then(|()| {
            w.write_all(b)
                .map_err(|e| errors::path_error("write", self.name, e))
        });
        done.map(|()| b.len()).map_err(|e| {
            let text = e.to_string();
            self.err.get_or_insert(e);
            io::Error::other(text)
        })
    }

    /// Does nothing: the file has no buffer.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

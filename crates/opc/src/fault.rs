use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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

/// faultHook, when set, is called at every save stage with the stage and
/// the temporary file's name (the target's for StageDirSync, "" before
/// creation). A non-nil error fails the stage. faultFor holds the hooks
/// SetFaultHookFor scoped to one target. Both are guarded by faultMu, and
/// faultHooks counts what is installed so that saves skip the lock when
/// nothing is.
// PORT: the Go variable faultMu (fault.go:31); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn fault_mu() -> () {
    todo!()
}

// PORT: the Go variable faultHook (fault.go:32); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn fault_hook() -> Option<Rc<dyn Fn(&str, &str) -> std::result::Result<(), gostd::Error>>> {
    todo!()
}

// PORT: the Go variable faultFor (fault.go:33); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn fault_for() -> std::collections::BTreeMap<String, Rc<dyn Fn(&str, &str) -> std::result::Result<(), gostd::Error>>> {
    todo!()
}

// PORT: the Go variable faultHooks (fault.go:34); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn fault_hooks() -> Cell<i32> {
    todo!()
}

/// SetFaultHook installs fn as the save fault hook and returns a function
/// that removes it. It exists for tests of atomicity, in this package and
/// in internal/pptx/ops; production code never calls it (the architecture test
/// enforces that).
pub fn set_fault_hook(fn_: &mut dyn FnMut(&str, &str) -> std::result::Result<(), gostd::Error>) -> Rc<dyn Fn()> {
    todo!()
}

/// SetFaultHookFor is SetFaultHook for the saves of one document only:
/// saves whose target is dst, and saves of a package opened from dst to
/// another file (a plan's snapshots), which a process-wide hook sees as
/// well. Tests saving other documents at the same time (parallel corpus
/// runs) neither see the fault nor feed the hook. A scoped hook runs
/// before the global one.
pub fn set_fault_hook_for(dst: &str, fn_: Rc<dyn Fn(&str, &str) -> std::result::Result<(), gostd::Error>>) -> Rc<dyn Fn()> {
    todo!()
}

/// faultScope is what a save is of: its target and the path of the
/// package it writes ("" for one opened from memory).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FaultScope {
    pub(crate) dst: String,
    pub(crate) src: String,
}

/// fault runs the hooks for a save stage.
pub(crate) fn fault(at: &FaultScope, stage: &str, file: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// faultWriter passes each write of a save through the fault hook.
pub(crate) struct FaultWriter {
    pub(crate) w: Box<dyn std::io::Write>,
    pub(crate) at: FaultScope,
}

impl FaultWriter {
    /// Write runs the write fault hook, then writes b to the underlying writer.
    pub fn write(&self, b: &[u8]) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

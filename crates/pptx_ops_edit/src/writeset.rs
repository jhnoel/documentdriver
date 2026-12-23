use crate::*;
use std::rc::Rc;

impl Workspace {
    /// DeclarePart adds a part the plan may change as a whole (relationships,
    /// content types, media). Slide parts are declared through Target and
    /// Container instead, which also say which objects may change.
    pub fn declare_part(&self, name: &str) {
        self.core.declare_part(name);
    }

    /// Core returns the edit core's workspace, for a shared writer that edits
    /// a part with no shape tree through the core (coreprops.Set on the core
    /// properties part). Changes it makes are declared there.
    pub fn core(&self) -> Rc<ooxml_edit::Workspace> {
        self.core.clone()
    }
}

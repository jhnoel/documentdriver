package edit

import core "github.com/jhnoel/documentdriver/internal/ooxml/edit"

// DeclarePart adds a part the plan may change as a whole (relationships,
// content types, media). Slide parts are declared through Target and
// Container instead, which also say which objects may change.
func (w *Workspace) DeclarePart(name string) { w.core.DeclarePart(name) }

// Core returns the edit core's workspace, for a shared writer that edits
// a part with no shape tree through the core (coreprops.Set on the core
// properties part). Changes it makes are declared there.
func (w *Workspace) Core() *core.Workspace { return w.core }

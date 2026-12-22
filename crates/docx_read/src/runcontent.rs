use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// outsideRunNote is the note at a paragraph holding run content outside
/// a run, which read does not show and find does not count (ruling B76
/// (d), contract §10).
pub(crate) const OUTSIDE_RUN_NOTE: &str = "content outside a run is not shown";

/// noteOutsideRuns notes, once at each, the addressed paragraphs of the
/// body and of the headers, footers and notes that hold run content
/// outside a run (model.HasContentOutsideRun). The bytes stay as they are.
pub(crate) fn note_outside_runs(st: &Rc<docx_model::Document>) {
    todo!()
}

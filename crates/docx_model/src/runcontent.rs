use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Shown is what read shows for one element of a paragraph's content: the
/// one decision read's renderer (internal/docx/view), the paragraph text
/// (ParagraphText), the segment offsets select resolves through
/// (BuildSegments), comment anchors and bookmark text all take (ruling
/// B89).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Shown {
    #[default]
    ShownNot = 0,
    ShownStray = 1,
    ShownText = 2,
    ShownDeleted = 3,
    ShownChar = 4,
    ShownObject = 5,
    ShownRun = 6,
    ShownContent = 7,
    ShownBranch = 8,
}

/// ShownAs returns what read shows for n, a child of paragraph content
/// (inRun false: of a w:p or of a ShownContent wrapper) or of a run (inRun
/// true).
pub fn shown_as(n: impl Into<Option<Node>>, in_run: bool) -> Shown {
    todo!()
}

impl Shown {
    /// Text returns the text element n, which ShownAs answered s for,
    /// contributes: a ShownText or ShownDeleted element its character data, a
    /// ShownChar element its character, a ShownObject element ObjectChar, and
    /// anything else nothing.
    pub fn text(self, n: Node) -> String {
        todo!()
    }

    /// InView reports whether the text of an element ShownAs answered s for
    /// shows in view v, inIns and inDel saying whether it is inside an
    /// insertion or a deletion: the final view shows neither deleted text nor
    /// content of a deletion, the original nothing of an insertion, the all
    /// view everything.
    pub fn in_view(self, v: View, in_ins: bool, in_del: bool) -> bool {
        todo!()
    }
}

/// HasContentOutsideRun reports whether paragraph p holds run content
/// outside any run (ShownAs gives ShownStray at paragraph level): directly
/// under w:p, or under a wrapper that is not a run (a hyperlink, a
/// revision, a field, a content control; of an mc:AlternateContent its
/// effective branch). The file is defective there (CT_P and those
/// wrappers allow runs, not run content); read does not show it, notes it,
/// and no text counts it (B76 (d), B89). Nested paragraphs are not p's
/// content.
pub fn has_content_outside_run(p: Node) -> bool {
    todo!()
}

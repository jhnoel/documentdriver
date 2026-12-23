use crate::*;
use LeafKind::*;
use Shown::*;
use ooxml_tree::Node;
use std::borrow::Cow;

/// Shown is what read shows for one element of a paragraph's content: the
/// one decision read's renderer (internal/docx/view), the paragraph text
/// (ParagraphText), the segment offsets select resolves through
/// (BuildSegments), comment anchors and bookmark text all take (ruling
/// B89).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Shown {
    /// ShownNot is nothing to show: a property, a marker, a nested story
    /// paragraph, a character data node.
    #[default]
    ShownNot = 0,
    /// ShownStray is content standing where the schema does not allow it
    /// (run content outside a run, or a wrapper or equation inside one):
    /// not shown, not part of the text, never edited; a selection that
    /// would span it is refused (B76 (d), B89).
    ShownStray = 1,
    /// ShownText is a w:t: its character data.
    ShownText = 2,
    /// ShownDeleted is a w:delText: its character data, in the views that
    /// show deletions.
    ShownDeleted = 3,
    /// ShownChar is a one-character leaf (KindChar): its character.
    ShownChar = 4,
    /// ShownObject is one object, ObjectChar in the text: an equation at
    /// paragraph level; in a run a drawing, a picture, an embedded object,
    /// an mc:AlternateContent (whatever its branches hold), a note
    /// reference or another KindObject leaf, or an element of a vocabulary
    /// the taxonomy does not name.
    ShownObject = 5,
    /// ShownRun is a w:r: its children are run content (ShownAs with inRun).
    ShownRun = 6,
    /// ShownContent is a wrapper whose children are paragraph content
    /// (a hyperlink, a revision, a field, a content control, a ruby, an
    /// unknown element at paragraph level).
    ShownContent = 7,
    /// ShownBranch is an mc:AlternateContent at paragraph level: its
    /// effective branch (AlternateContentBranch) is paragraph content.
    ShownBranch = 8,
}

/// ShownAs returns what read shows for n, a child of paragraph content
/// (inRun false: of a w:p or of a ShownContent wrapper) or of a run (inRun
/// true).
pub fn shown_as(n: impl Into<Option<Node>>, in_run: bool) -> Shown {
    let Some(n) = n.into() else { return ShownNot };
    if !is_element(n) || is_w(n, "p") {
        return ShownNot;
    }
    let equation = is_local(n, "oMath") || is_local(n, "oMathPara");
    if !in_run {
        if is_w(n, "r") {
            return ShownRun;
        }
        if equation {
            return ShownObject;
        }
        if is_local(n, "AlternateContent") {
            return ShownBranch;
        }
        return match classify(n) {
            KindText | KindChar | KindObject => ShownStray,
            KindProps | KindMarker | KindStory => ShownNot,
            KindUnknown | KindWrapper => ShownContent,
        };
    }
    if is_w(n, "ruby") {
        return ShownContent;
    }
    if is_local(n, "AlternateContent") {
        return ShownObject;
    }
    if equation {
        return ShownStray;
    }
    match classify(n) {
        KindText if is_w(n, "delText") => ShownDeleted,
        KindText => ShownText,
        KindChar => ShownChar,
        KindObject | KindUnknown => ShownObject,
        KindWrapper => ShownStray,
        KindMarker | KindProps | KindStory => ShownNot,
    }
}

impl Shown {
    /// Text returns the text element n, which ShownAs answered s for,
    /// contributes: a ShownText or ShownDeleted element its character data, a
    /// ShownChar element its character, a ShownObject element ObjectChar, and
    /// anything else nothing.
    pub fn text(self, n: Node) -> Cow<'static, str> {
        match self {
            ShownText | ShownDeleted => text_content(n),
            ShownChar => Cow::Borrowed(CHAR_TEXT.get(n.local()).copied().unwrap_or("")),
            ShownObject => Cow::Borrowed(OBJECT_CHAR),
            _ => Cow::Borrowed(""),
        }
    }

    /// InView reports whether the text of an element ShownAs answered s for
    /// shows in view v, inIns and inDel saying whether it is inside an
    /// insertion or a deletion: the final view shows neither deleted text nor
    /// content of a deletion, the original nothing of an insertion, the all
    /// view everything.
    pub fn in_view(self, v: View, in_ins: bool, in_del: bool) -> bool {
        match v {
            View::Current => self != ShownDeleted && !in_del,
            View::Baseline => !in_ins,
            View::All => true,
        }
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
    p.children_seq().any(|c| match shown_as(c, false) {
        ShownStray => true,
        ShownContent => has_content_outside_run(c),
        ShownBranch => alternate_content_branch(c).is_some_and(has_content_outside_run),
        _ => false,
    })
}

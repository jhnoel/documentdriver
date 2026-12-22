use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Ctx resolves what a text body refers to outside itself: displayed
/// colours and hyperlink relationships. The read model implements it over
/// the slide's theme and relationships; a nil Ctx shows only plain sRGB
/// colours' hex and no hyperlink targets.
pub trait Ctx {
    /// Color returns the displayed hex (RRGGBB, "" when unknown) of the
    /// colour element el, read for property prop, or false when the
    /// colour is not shown at all.
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String>;
    /// Link returns the target of relationship rid of the body's part and
    /// whether it is external, or false when there is no such
    /// relationship.
    fn link(&self, rid: &str) -> Option<(String, bool)>;
}

impl Ctx for pptx_ops_edit::PartRels {
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String> {
        todo!() // PORT: call the method of the same name
    }
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        todo!() // PORT: call the method of the same name
    }
}

/// ReadBody projects a p:txBody (or any element holding a:p children) as
/// the read model does, without displayed colours or hyperlink targets.
pub fn read_body(body: Node) -> Body {
    todo!()
}

/// ReadBodyWith projects a p:txBody with ctx resolving colours and links.
/// The read model shows text bodies through it, so the views and the text
/// operations read text the same way.
pub fn read_body_with(body: Node, ctx: Option<&dyn Ctx>) -> Body {
    todo!()
}

/// equations numbers the equations of a text body (or any element
/// holding a:p children) in document order, from 1: each a14:m that is a
/// child of one of its a:p. It is nil when there are none.
pub(crate) fn equations(body: Node) -> std::collections::HashMap<Node, i64> {
    todo!()
}

/// isEquation reports whether n is an equation, a14:m.
pub(crate) fn is_equation(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// readPara projects one a:p element as a paragraph, numbering its
/// equations by eqs (equations of its body).
pub(crate) fn read_para(p: impl Into<Option<Node>>, ctx: Option<&dyn Ctx>, eqs: &std::collections::HashMap<Node, i64>) -> Para {
    todo!()
}

/// pprShown reads the paragraph properties the HTML shows as alignment,
/// level and bullet choice.
pub(crate) fn ppr_shown(ppr: Node) -> (String, i64, String) {
    todo!()
}

/// emuPt shows an EMU length attribute in points, "" when absent or not
/// an integer.
pub(crate) fn emu_pt(n: Node, attr: &str) -> String {
    todo!()
}

/// spacingShown reads a CT_TextSpacing element (a:lnSpc, a:spcBef,
/// a:spcAft): "150%" for a:spcPct (val in 1000ths of a percent, or a
/// percentage string), "12pt" for a:spcPts (val in 100ths of a point).
pub(crate) fn spacing_shown(el: impl Into<Option<Node>>) -> String {
    todo!()
}

/// pctShown reads a percentage attribute in 1000ths of a percent (or a
/// percentage string) as "N%", "" when absent or unreadable.
pub(crate) fn pct_shown(n: Node, attr: &str) -> String {
    todo!()
}

/// pfmtShown reads the rest of the paragraph formatting the HTML shows.
pub(crate) fn pfmt_shown(ppr: impl Into<Option<Node>>, ctx: Option<&dyn Ctx>) -> PFmt {
    todo!()
}

/// colorShown reads a colour element as written, with the hex ctx
/// displays (only a plain sRGB colour's own value without ctx); false
/// when it is not shown.
pub(crate) fn color_shown(prop: &str, el: impl Into<Option<Node>>, ctx: Option<&dyn Ctx>) -> Option<Color> {
    todo!()
}

/// bulletOf reads a paragraph's bullet choice as the read model does.
pub(crate) fn bullet_of(ppr: Node) -> String {
    todo!()
}

/// item is one child of an a:p that the HTML shows: a run (a:r, a:fld),
/// a line break (a:br) or an equation (a14:m, a child of the a:p), with
/// the element and, for runs inside mc:AlternateContent, the enclosing
/// mc:AlternateContent child of the paragraph.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Item {
    pub(crate) run: Run,
    pub(crate) el: Node,
    /// non-nil when el sits in mc:AlternateContent
    pub(crate) mc: Option<Node>,
    /// a:t, nil if absent
    pub(crate) text: Option<Node>,
}

/// items lists what the read model shows of paragraph p, in order,
/// numbering equations by eqs (-1 for one eqs does not hold). An a14:m
/// inside a paragraph's mc:AlternateContent is not shown.
pub(crate) fn items(p: Node, ctx: Option<&dyn Ctx>, eqs: &std::collections::HashMap<Node, i64>) -> Vec<Item> {
    todo!()
}

/// rprShown reads the run formatting the HTML shows from an a:rPr (nil
/// for none).
pub(crate) fn rpr_shown(rpr: impl Into<Option<Node>>, ctx: Option<&dyn Ctx>) -> Fmt {
    todo!()
}

/// linkShown reads an a:hlinkClick: an external relationship's target
/// when it has no action, else the action ("internal" for a relationship
/// to a part, "unresolved" when there is none to read).
pub(crate) fn link_shown(h: Node, ctx: Option<&dyn Ctx>) -> Link {
    todo!()
}

/// fillShown projects a fill element as a run or bullet fill.
pub(crate) fn fill_shown(f: impl Into<Option<Node>>, ctx: Option<&dyn Ctx>) -> Fill {
    todo!()
}

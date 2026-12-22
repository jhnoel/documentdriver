use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RenameParts are the texts RenameGuard reads (the glue fills them with
/// Workspace.PartText): every chart, chartEx, pivot cache definition,
/// external link, drawing, form control (ctrlProp) and VML part of the
/// workbook. A drawing's hyperlinks are not guarded: the rename rewrites
/// them (RenameDrawingLinks).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RenameParts {
    pub charts: Vec<String>,
    pub chart_exs: Vec<String>,
    pub pivot_caches: Vec<String>,
    pub external_links: Vec<String>,
    pub drawings: Vec<String>,
    pub ctrl_props: Vec<String>,
    pub vmls: Vec<String>,
}

/// RenameGuard refuses renaming sheet old when a construct on
/// renameRefuses names it: a chart's <c:f> or a chartEx's <cx:f> whose
/// formula references old (namesSheet); a pivot cache whose
/// worksheetSource@sheet is old; an external link whose sheetNames list
/// old; a drawing shape's textlink, a form control's fmlaLink, fmlaRange, fmlaGroup or fmlaTxbx (ctrlProp
/// attributes, or the x:Fmla* elements of a legacy VML control) that
/// references old. Each refusal is a Rejection, operation_failed at at,
/// detail naming the construct and its part. A part that does not scan
/// refuses too (what it names is unknown). Nothing naming old is
/// never a refusal.
pub fn rename_guard(p: &RenameParts, old: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// vmlNamesSheet reports whether a VML part's x:Fmla* elements (the
/// formulas of a legacy form control: FmlaLink, FmlaRange, FmlaGroup,
/// FmlaTxbx, FmlaMacro) reference sheet old. VML as Excel writes it is
/// not well-formed XML (unclosed <br>), so it is walked as xmlscan
/// tokens, not as a tree: the text right after a Fmla* start tag is the
/// formula.
pub(crate) fn vml_names_sheet(src: &str, old: &str) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// namesSheet reports whether formula text f references sheet old
/// (ignoring case) in a reference, a name or a function prefix of this
/// workbook, either end of a 3-D span included.
pub(crate) fn names_sheet(f: &str, old: &str) -> bool {
    todo!()
}

/// formControlAttrs are the formControlPr attributes that hold formulas.
pub(crate) static FORM_CONTROL_ATTRS: &'static [&'static str] = &["fmlaLink", "fmlaRange", "fmlaGroup", "fmlaTxbx"];

/// renameGuardVisitor scans one part of a RenameGuard group (kind says
/// which) for a construct naming sheet old.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RenameGuardVisitor {
    pub(crate) kind: String,
    pub(crate) old: String,
    pub(crate) depth: i64,
    pub(crate) formula_depth: i64,
    pub(crate) names_depth: i64,
    pub(crate) text: String,
    pub(crate) found: bool,
}

impl ooxml_tree::Visitor for RenameGuardVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl RenameGuardVisitor {
    /// Start tracks nesting and notes references to the old sheet name.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End checks completed chart formulas for the old sheet name and unwinds nesting.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf appends text inside a chart formula to the visitor's buffer.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

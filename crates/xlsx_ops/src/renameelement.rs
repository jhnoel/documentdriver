use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RenameElement rewrites one top-level worksheet element for sheet old
/// becoming name (local its local name, xml its bytes): in
/// conditionalFormatting the <formula> texts, in dataValidations the
/// formula1/formula2 texts (RenameChecked; an *InvalidFormula for one it
/// refuses), in hyperlinks each
/// hyperlink@location (RenameText). Any other element is returned as it
/// is. It returns the number of texts changed.
pub fn rename_element(local: &str, xml: &str, old: &str, name: &str) -> std::result::Result<(String, i64), gostd::Error> {
    todo!()
}

/// elementFormulaEdits returns the byte edits that fn (a formula text in,
/// its rewrite out) makes to the formula texts of xml's
/// conditionalFormatting or dataValidations elements. xml is either a
/// run of sibling elements that starts with such an element (what
/// Sheet.Element returns), or a wrapper (the caller's renameRoot) whose
/// top-level children are such elements. FormulaTexts matches by local
/// name, so namespace declarations do not matter; each element is
/// walked with xmlscan and passed to it as its own substring, with its
/// start offset added to the spans it yields. The rule index restarts
/// per element and the rewrites do not use it.
pub(crate) fn element_formula_edits(local: &str, xml: &str, fn_: &mut dyn FnMut(&str) -> std::result::Result<String, gostd::Error>) -> std::result::Result<Vec<ooxml_xmlscan::Edit>, gostd::Error> {
    todo!()
}

/// siblingFormulaEdits returns fn's byte edits to the formula texts of
/// the local elements among the sibling nodes of xml[from:to]: text,
/// comments and other elements between them are skipped.
pub(crate) fn sibling_formula_edits(local: &str, xml: &str, from: i64, to: i64, fn_: &mut dyn FnMut(&str) -> std::result::Result<String, gostd::Error>) -> std::result::Result<Vec<ooxml_xmlscan::Edit>, gostd::Error> {
    todo!()
}

/// formulaEdits returns the byte edits fn makes to the formula texts
/// sheet.FormulaTexts yields for one conditionalFormatting or
/// dataValidations element child's bytes, offset by base.
pub(crate) fn formula_edits(local: &str, child: &str, base: i64, fn_: &mut dyn FnMut(&str) -> std::result::Result<String, gostd::Error>) -> std::result::Result<Vec<ooxml_xmlscan::Edit>, gostd::Error> {
    todo!()
}

/// renameElementVisitor collects the rewrites of a hyperlinks element
/// scan: the hyperlink locations fn changes, as byte edits for
/// xmlscan.Apply.
#[derive(Clone)]
pub(crate) struct RenameElementVisitor {
    pub(crate) src: String,
    /// fn is a location in, its rewrite out (formula.Rename).
    pub(crate) fn_: Rc<dyn Fn(&str) -> String>,
    pub(crate) edits: Vec<ooxml_xmlscan::Edit>,
}

impl ooxml_tree::Visitor for RenameElementVisitor {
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

impl RenameElementVisitor {
    /// Start records the edit for a hyperlink node's location attribute
    /// whose decoded value fn changes, keeping the attribute's
    /// quote: the replacement is xmlscan.EscapeAttr of the changed decoded
    /// value, at the raw span tree.Node.AttrSpan returns.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End does nothing: the hyperlink visitor keeps no element stack.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf does nothing: hyperlink locations are read in Start.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// linkRenames is what a rename did to one sheet's hyperlinks: the
/// ranges (hyperlink@ref, parsed and normalised) of the links whose
/// location it rewrote, in document order, and whether it rewrote the
/// location of a link whose ref does not parse (read leaves that link
/// out, so its sheet stands for it).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LinkRenames {
    pub(crate) areas: Vec<xlsx_formula::Range>,
    pub(crate) unparsed: bool,
}

/// renamedLinks returns the linkRenames of xml, a worksheet's
/// <hyperlinks> element as Sheet.Element gives it (decls the
/// worksheet root's namespace declarations), for sheet old becoming
/// name: the links whose location formula.Rename rewrites, as
/// RenameElement's visitor decides. An element that ReadHyperlinks cannot
/// read as one hyperlinks element (RenameElement has rewritten it all
/// the same) is unparsed: its sheet stands for its links.
pub(crate) fn renamed_links(xml: &str, decls: &str, old: &str, name: &str) -> LinkRenames {
    todo!()
}

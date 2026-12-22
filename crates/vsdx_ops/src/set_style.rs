use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// styleShape is what setStyle reads of its target before writing: the
/// shape's address in the page, the page part that holds it, its node in
/// the working tree, and its resolver shape for effective cells.
#[derive(Clone)]
pub(crate) struct StyleShape {
    pub(crate) addr: String,
    pub(crate) part: String,
    pub(crate) node: Option<Node>,
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) shape: Option<Rc<vsdx_inherit::Shape>>,
    /// in is whether the plan's units are inches: lengths compare in
    /// read's form in those units (markInherits, as shownLength).
    pub(crate) in_: Cell<bool>,
}

/// setStyle applies the style fields of s (fill, line and name) to the
/// shape at s.At, which it resolves through aliases, and returns the
/// changed address when it wrote anything. Fill "none" writes
/// FillPattern 0 and removes the FillForegnd, FillBkgnd and
/// FillBkgndTrans an earlier op of the plan made, a hex writes
/// FillForegnd with FillPattern 1 and a pattern fill its cells
/// (fillCells); line "none" writes LinePattern 0 and removes the
/// LineColor and LineWeight an earlier op of the plan made, and a line
/// writes LineWeight in inches
/// for w (in the plan's units), LineColor for color and LinePattern for
/// dash, adding LinePattern 1 when a weight or colour would otherwise
/// stay hidden under a none line; name writes Name and NameU. A cell
/// whose effective formula is outside formula.Allowed is refused with
/// operation_failed at at, naming the cell and formula, before anything
/// is written, and a field whose effective value already equals the
/// wanted one writes nothing. Foreign, guide, master and stencil
/// shapes are operation_failed at at, a missing shape is not_found at
/// at, and an unreadable page part is unreadable_target.
pub(crate) fn set_style(ws: &vsdx_edit::Workspace, s: &ObjectSetSpec, aliases: &std::collections::BTreeMap<String, String>, units: &str) -> std::result::Result<(Vec<String>, String), gostd::Error> {
    todo!()
}

/// styleFillHexSpec validates and normalises the fill of s: "" when
/// s has no fill or fill none, otherwise the upper-case hex, with an
/// operation_failed fault at fill for a colour that is not #RRGGBB.
pub(crate) fn style_fill_hex_spec(s: &ObjectSetSpec) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// styleLineSpec validates and normalises the line of s and returns its
/// colour in upper case, or "" when it has none: an operation_failed
/// fault at line for a weight that is not finite or is negative, or a
/// colour that is not #RRGGBB.
pub(crate) fn style_line_spec(s: &ObjectSetSpec) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// loadStyleShape reads the target shape a of address addr from the
/// working tree of its page, found through the workspace's document
/// (ws.Doc, so a page an earlier op added is found): the shape node from
/// the core's tree (so a prior op's writes are visible), its page part, and its resolver
/// shape, refusing stencils, Foreign and guide shapes, and reporting a
/// missing page or shape as not_found at at and an unreadable page part
/// as unreadable_target.
pub(crate) fn load_style_shape(ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address, addr: &str) -> std::result::Result<Rc<StyleShape>, gostd::Error> {
    todo!()
}

/// loadShapeSheet reads the shape a of address addr as loadStyleShape
/// does, Foreign and guide shapes included (their place cells are
/// written by group.create).
pub(crate) fn load_shape_sheet(ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address, addr: &str) -> std::result::Result<Rc<StyleShape>, gostd::Error> {
    todo!()
}

/// pageContents returns the part and the working PageContents root of
/// the page of address a (its Container and PageDup), found through the
/// workspace's document (ws.Doc, so a page an earlier op added is
/// found), refusing a stencil (operation_failed at at), and reporting a
/// missing page as not_found at at and an unreadable page part as
/// unreadable_target.
pub(crate) fn page_contents(ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address) -> std::result::Result<(String, Node), gostd::Error> {
    todo!()
}

/// findPageEntry returns the page entry of address a in d (its
/// Container, the a.PageDup-th page of that ID) and its duplicate
/// depth, and false when d has no such page.
pub(crate) fn find_page_entry(d: &vsdx_doc::Document, a: &vsdx_vsd::Address) -> (vsdx_doc::PageEntry, i64, bool) {
    todo!()
}

/// styleCells builds the cells setStyle writes for the fill and line
/// of s on st, in Visio order, skipping a field whose effective value
/// already equals the wanted one and marking each field's cells
/// through markInherits (a solid fill also removes the background
/// cells an earlier op of the plan made), and reports an
/// operation_failed fault when a cell to be written is outside
/// formula.Allowed, in the formula refusal form at fill or line.
pub(crate) fn style_cells(st: &StyleShape, s: &ObjectSetSpec, hex: &str, color: &str, scale: f64) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    todo!()
}

/// styleLineCells builds the cells for a non-none line of s appended to
/// cells: the present w, color and dash, with LinePattern 1 when a
/// weight or colour would stay hidden under a none pattern or a themed
/// one whose theme value is not derived.
pub(crate) fn style_line_cells(st: &StyleShape, s: &ObjectSetSpec, color: &str, scale: f64, cells: &[vsdx_edit::EditCell]) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    todo!()
}

/// styleLineMatches reports whether every present field of the line of
/// s already equals the effective line of st.
pub(crate) fn style_line_matches(st: &StyleShape, s: &ObjectSetSpec, color: &str, scale: f64) -> bool {
    todo!()
}

/// stylePatternIs reports whether the effective cell name of st is the
/// number want (a stored 0 for a none fill or line).
pub(crate) fn style_pattern_is(st: &StyleShape, name: &str, want: f64) -> bool {
    todo!()
}

/// stylePatternThemed reports whether the effective cell name of st
/// stores the themed value and its theme value is not derived
/// (inherit.Resolver.Effective).
pub(crate) fn style_pattern_themed(st: &StyleShape, name: &str) -> bool {
    todo!()
}

/// styleFillHex returns the effective fill hex of st as read shows it,
/// a theme value included, and false when the fill is none, themed
/// and not derived, or unresolvable.
pub(crate) fn style_fill_hex(st: &StyleShape) -> Option<String> {
    todo!()
}

/// styleNumberCell returns the effective number of cell name of st, a
/// theme value included (inherit.Resolver.Effective), and false when
/// it is absent, themed and not derived, or not a number.
pub(crate) fn style_number_cell(st: &StyleShape, name: &str) -> Option<f64> {
    todo!()
}

/// styleStoredCell returns the effective V of cell name of st as read
/// shows it: the stored value, or for a Themed cell its theme value
/// when derived ("Themed" when not), and false when no sheet stores it.
pub(crate) fn style_stored_cell(st: &StyleShape, name: &str) -> Option<String> {
    todo!()
}

/// styleInheritedCell returns the V of cell name as st would show it
/// without a cell of its own (its master shape's, then its style
/// chain's), and whether any sheet on that chain stores it.
pub(crate) fn style_inherited_cell(st: &StyleShape, name: &str) -> Option<String> {
    todo!()
}

/// styleInheritedShape returns st as it would be without a cell of its
/// own: the same shape with its sheet left out, so the style helpers
/// (styleStoredCell, styleNumberCell, styleColorCell, textBgOf) give
/// its master's cells, then its style chain's. st.shape is not nil.
pub(crate) fn style_inherited_shape(st: &StyleShape) -> Rc<StyleShape> {
    todo!()
}

/// styleColorCell returns the effective colour of cell name of st in
/// upper-case hex, a theme value included, and false when it is
/// absent, themed and not derived, or unresolvable.
pub(crate) fn style_color_cell(st: &StyleShape, name: &str) -> Option<String> {
    todo!()
}

/// styleRefused reports whether the effective cell name of st may
/// not be written: its formula is outside formula.Allowed. It
/// returns the cell for the formula refusal form.
pub(crate) fn style_refused(st: &StyleShape, name: &str) -> Option<FormulaCell> {
    todo!()
}

/// styleSetName writes name as the Name and NameU attributes of st's
/// shape, removing both when name is empty. The name the input's shape
/// showed (its stored Name, or none for "") puts back the input's own
/// Name and NameU bytes instead (R2(b), hunt7 #9), so a rename and its
/// opposite write nothing and keep a universal name that differs.
pub(crate) fn style_set_name(ws: &vsdx_edit::Workspace, st: &StyleShape, name: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

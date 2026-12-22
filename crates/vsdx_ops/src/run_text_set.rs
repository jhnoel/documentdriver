use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl TextSetSpec {
    /// Run implements text.set: it replaces the shape's shown text with the
    /// HTML's body, when the body already shows the HTML (as read renders
    /// it) it writes nothing, when the HTML is what read showed for the
    /// input it puts back the input's own Text and Character and Paragraph
    /// sections (ruling A5), and a shape showing its master's text gains
    /// a local Text with local rows only where the HTML differs from the
    /// inherited ones. The HTML must account for every field of the shown
    /// text (contract section 7, chunk CC11): sent back, or listed in
    /// delete (a listed field is removed from the Text and its Field row
    /// deleted, and is in the result's deleted; a field both sent back and
    /// listed is deleted), else operation_failed at html with the addresses
    /// left out in detail. A field placeholder whose shape is not the target,
    /// or whose number is past the shape's fields, is not_found at html; a
    /// Foreign or guide shape and a master shape are operation_failed at
    /// at; a page whose part cannot be edited is unreadable_target.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// textSetAddress resolves an `at` of text.set to a shape address and
/// its parsed form: an alias is looked up in aliases (with what may
/// follow it, $p/s5), a master shape and a stencil are refused here
/// (the edit layer would otherwise have no master to check against),
/// and anything else is not_found at at.
pub(crate) fn text_set_address(at: &str, aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<(String, vsdx_vsd::Address), gostd::Error> {
    todo!()
}

/// textShape holds what text.set reads of its target before writing:
/// the shape and its owner (itself, or its master shape when it shows
/// the master's Text) as resolver shapes, the shown body and formats,
/// masterText whether the shown Text is the master's (its Field rows
/// live on the master shape, so text.set deletes no local row for a
/// field it drops), and the shown fields in text order.
#[derive(Clone)]
pub(crate) struct TextShape {
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) shape: Rc<vsdx_inherit::Shape>,
    pub(crate) body: RefCell<vsdx_text::Body>,
    pub(crate) form: RefCell<vsdx_text::Formats>,
    pub(crate) master_text: Cell<bool>,
    /// fields is the shown Text's fld elements in order: the IX of the
    /// n-th field and its cached text.
    pub(crate) fields: RefCell<Vec<TextField>>,
}

/// textField is one fld of a shown Text: its Field row IX and the text
/// stored in the element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextField {
    pub(crate) ix: i64,
    pub(crate) text: String,
}

/// loadTextShape reads the target shape of address a from the working
/// tree of its page: the shape node from the core's tree (so a prior
/// op's text is visible), indexed through inherit against the
/// workspace's document (ws.Doc: pages an earlier op added included;
/// masters and styles as opened, which no op changes). It refuses stencils, Foreign and guide shapes, and
/// reports a missing page or shape as not_found at at and an unreadable
/// page part as unreadable_target.
pub(crate) fn load_text_shape(ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address, resolved: &str) -> std::result::Result<Rc<TextShape>, gostd::Error> {
    todo!()
}

/// fillShownText sets the body, formats, masterText and fields of st
/// from the text its shape shows (its own Text, else its master's).
pub(crate) fn fill_shown_text(st: &TextShape) {
    todo!()
}

/// textRestoreInput puts back the input's own Text and Character and
/// Paragraph sections of the shape at resolved when body and formats
/// render as the text read showed for the input (ruling A5, R2(b)), and
/// reports whether it did. A shape the plan made, or whose input text
/// the edit layer did not record (edit.ErrNoInputText), is left to the
/// caller's write.
pub(crate) fn text_restore_input(ws: &vsdx_edit::Workspace, st: &TextShape, body: &vsdx_text::Body, formats: &vsdx_text::Formats, resolved: &str) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// findTextShape returns the dup-th Shape with stored ID id under root
/// in document order, or nil. It walks the tree once.
pub(crate) fn find_text_shape(root: Node, id: u32, dup: i64) -> Option<Node> {
    todo!()
}

/// textShapeOf builds the resolver shape of a shape node: its sheet,
/// its style attributes and its master, inherited from the nearest
/// enclosing shape that stores one (a group child's master).
pub(crate) fn text_shape_of(node: impl Into<Option<Node>>) -> Rc<vsdx_inherit::Shape> {
    todo!()
}

/// textSetFields returns the fld elements of a shown Text in text
/// order, with their IX and cached text.
pub(crate) fn text_set_fields(eff: Node) -> Vec<TextField> {
    todo!()
}

/// resolveTextFields maps every field placeholder of body to the IX and
/// cached text of the shape's n-th fld, leaving Ref as written: a
/// placeholder whose shape is not the target, or whose number is past
/// the shape's fields, is not_found at html.
pub(crate) fn resolve_text_fields(body: &vsdx_text::Body, fields: &[TextField], addr: &vsdx_vsd::Address, resolved: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// resolveTextDeletes resolves the delete list to the 1-based field
/// numbers (in text order) of the shape's shown fields it names: a raw
/// is resolved through aliases, and one that is not a field of the
/// target shape (or past its fields) is not_found at delete. Listed
/// twice counts once.
pub(crate) fn resolve_text_deletes(list: &[String], aliases: &std::collections::BTreeMap<String, String>, fields: &[TextField], addr: &vsdx_vsd::Address, resolved: &str) -> std::result::Result<Vec<i64>, gostd::Error> {
    todo!()
}

/// checkTextFieldAccounting refuses a text.set whose body leaves a
/// shown field out without listing it in delete: every field of the
/// shown text is either sent back (its placeholder is in body) or
/// deleted, and one left out is operation_failed at html with the
/// addresses left out in detail, in text order.
pub(crate) fn check_text_field_accounting(body: &vsdx_text::Body, st: &TextShape, deleted: &[i64], resolved: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// stripTextDeletes removes the placeholders of the deleted fields
/// from body: a field both sent back and listed for deletion is
/// deleted, so its run does not reach the written Text.
pub(crate) fn strip_text_deletes(body: &mut vsdx_text::Body, deleted: &[i64]) {
    todo!()
}

/// textSetFormats builds the formats the HTML shows for the text of
/// shape owner, as read shows them (ruling B78): the rows owner has
/// through its own sheet or its master shape, whichever sheet owns the
/// Text, with their effective cells (textSetPair), each field shown
/// when it differs from the shape's text style chain, as model.formats
/// does (ruling B90); a value the style already shows (12 pt spelled
/// either way) is shown as nothing.
pub(crate) fn text_set_formats(r: Option<&vsdx_inherit::Resolver>, owner: Option<&vsdx_inherit::Shape>) -> vsdx_text::Formats {
    todo!()
}

/// textSetCellPair is the own and inherited cells of one row cell, as
/// the shown formats read them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextSetCellPair {
    pub(crate) own: vsdx_sheet::SheetCell,
    pub(crate) inh: vsdx_sheet::SheetCell,
    pub(crate) has_own: bool,
    pub(crate) has_inh: bool,
}

/// textSetPair returns the pair of owner and below at key: the own cell
/// when owner holds it through its own sheet or its master shape
/// (inherit.Resolver.ShapeCell), the text style chain's cell at key
/// (below is owner's StyleBase; inherit.Resolver.StyleCell).
pub(crate) fn text_set_pair(r: &vsdx_inherit::Resolver, owner: Option<&vsdx_inherit::Shape>, below: Option<&vsdx_inherit::Shape>, key: &vsdx_sheet::Key) -> TextSetCellPair {
    todo!()
}

/// textSetChar builds the shown character format of one local row.
pub(crate) fn text_set_char(r: &vsdx_inherit::Resolver, owner: Option<&vsdx_inherit::Shape>, below: Option<&vsdx_inherit::Shape>, row: &mut vsdx_sheet::Key) -> vsdx_text::CharFormat {
    todo!()
}

/// textSetPara builds the shown paragraph format of one local row.
pub(crate) fn text_set_para(r: &vsdx_inherit::Resolver, owner: Option<&vsdx_inherit::Shape>, below: Option<&vsdx_inherit::Shape>, row: &mut vsdx_sheet::Key) -> vsdx_text::ParaFormat {
    todo!()
}

/// textSetOnOff returns the shown form of a bit: "on" only locally, "off"
/// only when the inherited one sets it, "" when they agree.
pub(crate) fn text_set_on_off(own: bool, inh: bool) -> String {
    todo!()
}

/// textSetBool parses a stored boolean V: a Visio boolean spelling, or
/// a number other than zero.
pub(crate) fn text_set_bool(v: &str) -> Option<bool> {
    todo!()
}

/// textSetIsOn reports whether a stored V is set.
pub(crate) fn text_set_is_on(v: &str) -> bool {
    todo!()
}

/// textSetShown returns own's value as show spells it, or "" when own
/// is not a number or shows as the inherited one does.
pub(crate) fn text_set_shown(own: &vsdx_sheet::SheetCell, inh: &vsdx_sheet::SheetCell, inh_ok: bool, show: &mut dyn FnMut(f64) -> String) -> String {
    todo!()
}

/// textSetAlign returns own's HorzAlign as shown, or "" when it is not
/// 0 to 3 or stores the inherited number.
pub(crate) fn text_set_align(own: &vsdx_sheet::SheetCell, inh: &vsdx_sheet::SheetCell, inh_ok: bool) -> String {
    todo!()
}

/// textSetPoints returns inches in points, as Size shows it.
pub(crate) fn text_set_points(n: f64) -> String {
    todo!()
}

/// textSetLength returns inches in points with the unit, as indents
/// and spacings show it.
pub(crate) fn text_set_length(n: f64) -> String {
    todo!()
}

/// textSetLineHeight returns a SpLine value as shown: a negative value
/// as a percentage, otherwise in points.
pub(crate) fn text_set_line_height(n: f64) -> String {
    todo!()
}

/// textSetKeepRows returns body with each run and paragraph pointed at
/// a Character or Paragraph row the shape already shows with the
/// html's format for it (st.form, the lowest such IX), and true when
/// every one has such a row: text.set then writes only the Text and
/// every row and cell stays as stored (a words-only change keeps the
/// format; ruling B90). A plain run or paragraph may also take no
/// marker when the shape shows nothing for row 0. It reports false when
/// some format has no such row, and the caller writes the rows.
pub(crate) fn text_set_keep_rows(st: &TextShape, body: &vsdx_text::Body, formats: &vsdx_text::Formats) -> Option<vsdx_text::Body> {
    todo!()
}

/// textSetFilter returns the formats text.set writes for the html's
/// formats in (renumbered): the effective format is what the html says,
/// a field it leaves out meaning the text style's value (ruling B90;
/// Visio unconfirmed). For each field of each row the wanted value is
/// compared with what the shape shows there without a local cell
/// (textBase: its master shape's row, then the styles): equal, the
/// field is cleared and the writer keeps the cell in its inherited
/// form; different, the field holds the wanted value, the html's form
/// for a stated field and the style's stored value (emit.Stored) for an
/// unstated one. Style is written as the value without a local cell
/// with bits 1, 2 and 4 as wanted. A field the html leaves out that the
/// style chain has no value for while the shape has one from its master
/// is an error naming the field.
pub(crate) fn text_set_filter(st: &Rc<TextShape>, in_: &vsdx_text::Formats) -> std::result::Result<vsdx_text::Formats, gostd::Error> {
    todo!()
}

/// textSetWriter holds what textSetFilter compares a row's fields with:
/// the values without a local cell (base) and the shape's text style
/// chain (style, its inherit.Resolver.StyleBase).
#[derive(Clone)]
pub(crate) struct TextSetWriter {
    pub(crate) st: Rc<TextShape>,
    pub(crate) base: vsdx_emit::Base,
    pub(crate) style: vsdx_inherit::Shape,
}

/// textSetNoStyle is the error for a field the html leaves out whose
/// text style has no value: name is the field as the detail names it.
pub(crate) fn text_set_no_style(name: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl TextSetWriter {
    /// styleValue returns the text style chain's stored value of cell in
    /// row ix of section (inherit.Resolver.StyleCell).
    pub(crate) fn style_value(&self, section: &str, ix: i64, cell: &str) -> Option<String> {
        todo!()
    }

    /// decide returns the value field holds for cell of row ix: stated is
    /// the html's value ("" when left out) and statedNorm its normal form;
    /// norm puts a stored value in the same form. It returns "" when the
    /// wanted value equals the one without a local cell, stated when a
    /// stated value differs, and the style's value as emit.Stored when an
    /// unstated one does; name is the field for textSetNoStyle.
    pub(crate) fn decide(&self, section: &str, ix: i64, cell: &str, name: &str, stated: &str, stated_norm: &str, norm: &mut dyn FnMut(&str) -> String) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// textSetStyleBits returns a stored Style value's bits, 0 when absent
/// or not a number (Visio's default).
pub(crate) fn text_set_style_bits(v: &str, ok: bool) -> i64 {
    todo!()
}

/// textSetOn returns "on" when bit is set in bits, else "off".
pub(crate) fn text_set_on(bits: i64, bit: i64) -> String {
    todo!()
}

impl TextSetWriter {
    /// char decides the cells of Character row ix for the html's cf.
    pub(crate) fn char(&self, ix: i64, cf: &vsdx_text::CharFormat) -> std::result::Result<vsdx_text::CharFormat, gostd::Error> {
        todo!()
    }

    /// flag decides a cell that is 0 when no sheet stores it (Strikethru):
    /// stated "on" or "off", else the style's; it returns the wanted
    /// "on"/"off" where it differs from the value without a local cell,
    /// else "".
    pub(crate) fn flag(&self, section: &str, ix: i64, cell: &str, stated: &str) -> String {
        todo!()
    }

    /// para decides the cells of Paragraph row ix for the html's pf.
    pub(crate) fn para(&self, ix: i64, pf: &vsdx_text::ParaFormat) -> std::result::Result<vsdx_text::ParaFormat, gostd::Error> {
        todo!()
    }
}

/// textSetBit returns style with bit set or cleared.
pub(crate) fn text_set_bit(style: i64, bit: i64, on: bool) -> i64 {
    todo!()
}

/// textSetSizeNorm returns an html font size ("12pt" or "12") in the
/// form textSetStoredPoints gives a stored Size, or the value itself
/// when it is not a number ("" stays "").
pub(crate) fn text_set_size_norm(v: &str) -> String {
    todo!()
}

/// textSetStoredPoints returns a stored Size (inches) in points as
/// read shows it, or the value itself when it is not a number.
pub(crate) fn text_set_stored_points(v: &str) -> String {
    todo!()
}

/// textSetStoredLength returns a stored indent or spacing (inches) as
/// read shows it, or the value itself when it is not a number.
pub(crate) fn text_set_stored_length(v: &str) -> String {
    todo!()
}

/// textSetStoredLineHeight returns a stored SpLine as read shows it, or
/// the value itself when it is not a number.
pub(crate) fn text_set_stored_line_height(v: &str) -> String {
    todo!()
}

/// textSetStoredNumber returns a stored number in canonical form, or
/// the value itself when it is not a number.
pub(crate) fn text_set_stored_number(v: &str) -> String {
    todo!()
}

/// textSetAlignCode returns the HorzAlign number of an html alignment
/// ("" for none or an unknown one).
pub(crate) fn text_set_align_code(align: &str) -> String {
    todo!()
}

/// textSetLengthPoints returns a point length as textSetLength spells
/// it, or the value itself when it is not a number.
pub(crate) fn text_set_length_points(value: &str) -> String {
    todo!()
}

/// textSetLineHeightPoints returns a line height as textSetLineHeight
/// spells it, or the value itself when it is not a number.
pub(crate) fn text_set_line_height_points(value: &str) -> String {
    todo!()
}

use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// errDxfField is DxfXML's error for a CellFormat field a dxf does not
    /// take.
    pub(crate) fn err_dxf_field = "edit: a differential format takes bold, italic, underline, color, fill, border and border_color only"
}

/// DxfXML returns f as the <dxf> element Excel writes for a conditional
/// format, unprefixed, children in CT_Dxf order (font, fill, border):
///   - font: <b/> or <b val="0"/>, <i/> or <i val="0"/>, <u/> or
///     <u val="none"/>, <color rgb="FFRRGGBB"/>, in CT_Font order
///     (apache-poi 56274.xlsx, written by Excel: <font><b/><i val="0"/></font>;
///     open-xml-sdk missingcalcchainpart.xlsx: <u val="none"/>);
///   - fill: <fill><patternFill><bgColor rgb="FFRRGGBB"/></patternFill></fill>,
///     the bgColor a dxf's solid fill takes (apache-poi
///     NewStyleConditionalFormattings.xlsx, Excel's "Light red fill with
///     dark red text": <font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill>);
///   - border: left, right, top and bottom of style Border, each with
///     <color rgb="FFRRGGBB"/> (BorderColor) or <color auto="1"/>
///     (openpyxl conditional-formatting.xlsx, saved by Excel; apache-poi
///     StructuredRefs-lots-with-lookups.xlsx for the automatic colour).
///
/// Colours are written upper case. A field a dxf does not take
/// (NumberFormat, Align, Valign, Wrap), a colour that is not RRGGBB, a
/// border style the schema does not list or "none", border_color
/// without border, and an f that sets nothing are errors.
pub fn dxf_xml(f: &CellFormat) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// PlanDxf returns the dxfId of dxf in t: an existing entry whose bytes
/// are dxf's (the first), else len(t.Dxfs), the entry to append (add
/// true).
pub fn plan_dxf(t: &xlsx_cellfmt::Lists, dxf: &str) -> (i64, bool) {
    todo!()
}

impl Styles {
    /// Dxf returns the bytes of dxfs entry i, false when there is none.
    pub fn dxf(&self, i: i64) -> Option<String> {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrDxfsOther is WithDxf's error on a styles part whose dxfs list
    /// holds an mc:AlternateContent whose branches differ in entries
    /// (cellfmt.Lists.DxfsAmbiguous), for a format it would append: the id
    /// the new entry would take is not derived.
    pub fn err_dxfs_other = "the styles part's dxfs list holds an mc:AlternateContent whose branches differ in entries; the tool does not add a conditional format's format to it"
}

impl Styles {
    /// WithDxf returns the dxfId of the differential format f (DxfXML):
    /// an existing entry with the same bytes, else one appended to dxfs
    /// (created where CT_Stylesheet puts it, count kept right). A bad f is
    /// an error that changes nothing; so are ErrDxfsOther (an entry would be
    /// appended past an mc:AlternateContent whose branches differ) and
    /// *DxfTaken (a reference the workbook already holds names the index the
    /// entry would take, ruling C13: dxfNamedAt).
    pub fn with_dxf(&self, f: &CellFormat) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

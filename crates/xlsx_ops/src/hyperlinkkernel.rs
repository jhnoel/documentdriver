use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// LinkSpec is one <hyperlink> to write: Ref its range as the sheet
/// stores it ("A1", "B2:C3"), RID its relationship id, and Location,
/// Display and Tooltip its attributes; "" leaves an attribute out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkSpec {
    pub ref_: String,
    pub rid: String,
    pub location: String,
    pub display: String,
    pub tooltip: String,
}

/// LinkElement returns spec as a <hyperlink> element in the sheet's
/// element prefix p ("" or "x:"), its attributes in the schema's order
/// (ref, r:id, location, tooltip, display) and escaped. relPrefix is the
/// prefix bound to relNS (the sheet's relationships namespace) where the
/// element goes; "" when none is, and the element then declares
/// xmlns:r itself, as some writers do. With wrap, the element is
/// returned inside a new <hyperlinks> element of its own.
pub fn link_element(p: &str, rel_prefix: &str, rel_ns: &str, spec: &LinkSpec, wrap: bool) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// RelPrefix returns the prefix the start tags tags (in scope order,
/// outermost first; each a whole start tag or "<w"+declarations+">")
/// bind to a relationships namespace (sml.IsRel) last, and that
/// namespace; "" and sml.NSRel when none does.
pub fn rel_prefix(tags: &[&str]) -> (String, String) {
    todo!()
}

/// LinksInside returns the indexes of links whose range lies inside rows
/// r1..r2, columns c1..c2 of sheet, in order. A link whose range
/// intersects the rectangle without lying inside it is a Rejection
/// (operation_failed at at, detail its range): Excel keeps one hyperlink
/// per cell, and the tool does not cut one. A link whose range does not
/// parse is left alone (a defect the input had; contract section 10).
pub fn links_inside(links: &[xlsx_sheet::Hyperlink], sheet_name: &str, r1: i64, c1: i64, r2: i64, c2: i64) -> std::result::Result<Vec<i64>, gostd::Error> {
    todo!()
}

/// SpliceLinks returns the <hyperlinks> element xml (as
/// edit.Sheet.Element gives it, "" for none; list is its
/// sheet.ReadHyperlinks) with the links at the indexes remove taken out
/// and add (a <hyperlink> element, "" for none) put in: where the first
/// removed link was, or after the last link when none is removed. When
/// xml is "" or a self-closing <hyperlinks/> (which holds nothing),
/// the result is wrapped (add inside a <hyperlinks> element of its own,
/// LinkElement with wrap). The result is "" when no link is left; the
/// bytes of every other link and of the element's own tags are kept.
pub fn splice_links(xml: &str, list: &xlsx_sheet::HyperlinkList, remove: &[i64], add: &str, wrapped: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

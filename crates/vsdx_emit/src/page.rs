use gostd::bail;
use gostd::fmt::V;
use ooxml_xmlscan::escape_attr;
use vsdx_vsd::{
    ELEM_CELL, ELEM_PAGE, ELEM_PAGE_CONTENTS, ELEM_PAGE_SHEET, ELEM_REL, ELEM_SHAPES, NS_MAIN2012,
    NS_REL, format_inches,
};

/// Page is a new page: stored ID, name, size in inches and print
/// orientation (1 portrait, 2 landscape; 0 writes none), and the
/// relationship id of its part in pages.xml.rels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub id: u32,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub orientation: i64,
    pub rel_id: String,
}

/// PageXML returns the Page element of pages.xml: ID, NameU and Name,
/// ViewScale -1, ViewCenterX/Y at the page centre, a PageSheet
/// (LineStyle, FillStyle, TextStyle 0) with PageWidth, PageHeight,
/// PageScale and DrawingScale 1 (U IN), DrawingSizeType 1,
/// DrawingScaleType 0 and, when Orientation is set,
/// PrintPageOrientation; then Rel r:id. Chunk K6.
pub fn page_xml(p: &Page) -> std::result::Result<Vec<u8>, gostd::Error> {
    if !(0..=2).contains(&p.orientation) {
        bail!(
            "vsdx emit: print orientation {} is not 0 (none), 1 (portrait) or 2 (landscape)",
            p.orientation
        );
    }
    if !p.width.is_finite() || !p.height.is_finite() {
        bail!(
            "vsdx emit: page size ({}, {}) inches is not finite",
            V(p.width),
            V(p.height)
        );
    }
    if p.width <= 0.0 || p.height <= 0.0 {
        bail!(
            "vsdx emit: page size ({}, {}) inches must be positive",
            V(p.width),
            V(p.height)
        );
    }
    let name = escape_attr(&p.name, b'\'');
    let rel = escape_attr(&p.rel_id, b'\'');
    let mut b = format!(
        "<{ELEM_PAGE} ID='{}' NameU='{name}' Name='{name}' ViewScale='-1' ViewCenterX='{}' ViewCenterY='{}'>",
        p.id,
        format_inches(p.width / 2.0),
        format_inches(p.height / 2.0)
    );
    b.push_str(&format!(
        "<{ELEM_PAGE_SHEET} LineStyle='0' FillStyle='0' TextStyle='0'>"
    ));
    b.push_str(&page_cell(
        vsdx_vsd::CELL_PAGE_WIDTH,
        &format_inches(p.width),
        "",
    ));
    b.push_str(&page_cell(
        vsdx_vsd::CELL_PAGE_HEIGHT,
        &format_inches(p.height),
        "",
    ));
    b.push_str(&page_cell("PageScale", "1", "IN"));
    b.push_str(&page_cell("DrawingScale", "1", "IN"));
    b.push_str(&page_cell("DrawingSizeType", "1", ""));
    b.push_str(&page_cell("DrawingScaleType", "0", ""));
    if p.orientation != 0 {
        b.push_str(&page_cell(
            vsdx_vsd::CELL_ORIENTATION,
            &p.orientation.to_string(),
            "",
        ));
    }
    b.push_str(&format!(
        "</{ELEM_PAGE_SHEET}><{ELEM_REL} r:id='{rel}'/></{ELEM_PAGE}>"
    ));
    Ok(b.into_bytes())
}

/// pageCell returns one PageSheet Cell element: Name n with value v,
/// carrying U='IN' when unit is "IN".
pub(crate) fn page_cell(n: &str, v: &str, unit: &str) -> String {
    if unit == "IN" {
        return format!("<{ELEM_CELL} N='{n}' V='{v}' U='IN'/>");
    }
    format!("<{ELEM_CELL} N='{n}' V='{v}'/>")
}

/// PageContentsXML returns an empty page part: PageContents in the main
/// namespace with xml:space="preserve" and an empty Shapes element, as
/// the corpus's pages hold. Chunk K6.
pub fn page_contents_xml() -> Vec<u8> {
    format!(
        "<?xml version='1.0' encoding='utf-8' ?>\n<{ELEM_PAGE_CONTENTS} xmlns='{NS_MAIN2012}' xmlns:r='{NS_REL}' xml:space='preserve'><{ELEM_SHAPES}/></{ELEM_PAGE_CONTENTS}>\n"
    )
    .into_bytes()
}

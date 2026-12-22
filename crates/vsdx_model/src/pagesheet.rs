use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;
use vsdx_doc::{Document, PageEntry};
use vsdx_inherit::{Resolver, Shape};
use vsdx_sheet::{Sheet, SheetCell};

/// sheetShape builds the resolver shape of a PageSheet node (a page's
/// or a master's): its indexed sheet and its LineStyle, FillStyle and
/// TextStyle attributes as stored, for the style-chain lookup of its
/// cells. A nil node gives an empty shape with no sheet. Chunk NW
/// (extracted from pageFacts, for pages and masters alike).
pub(crate) fn sheet_shape(node: Option<Node>) -> (Rc<Shape>, Option<Rc<Sheet>>) {
    let shape = vsdx_inherit::page_shape(node);
    let sheet = shape.sheet.borrow().clone();
    (shape, sheet)
}

/// masterFacts fills p's page height (and size, when both width and
/// height are derived) from master m's PageSheet, in the frame the
/// contract draft gives a master: its own page sheet, origin top-left,
/// y down. It reports whether PageHeight was derived; without it p
/// keeps H zero and the caller leaves box, from and to out, with a
/// note naming the master. Chunk NW.
pub(crate) fn master_facts(p: &Page, r: &Resolver, m: &vsdx_doc::MasterEntry) -> bool {
    let (page_shape, _) = sheet_shape(m.page_sheet);
    let w = shape_number(r, &page_shape, vsdx_vsd::CELL_PAGE_WIDTH);
    let h = shape_number(r, &page_shape, vsdx_vsd::CELL_PAGE_HEIGHT);
    let Some(h) = h.filter(|h| finite_size(0.0, *h)) else {
        note(p, &p.id.borrow(), "master has no PageHeight");
        return false;
    };
    p.h.set(h);
    if let Some(w) = w.filter(|w| finite_size(*w, h)) {
        p.w.set(w);
        p.has_size.set(true);
        p.orientation.replace(orientation(w, h).into());
    }
    true
}

/// orientation is the orientation of a w by h page: "" when square.
fn orientation(w: f64, h: f64) -> &'static str {
    if h > w {
        "portrait"
    } else if w > h {
        "landscape"
    } else {
        ""
    }
}

/// pageFacts fills the page's size (PageWidth, PageHeight), Orientation
/// (from the size), PrintOrientation (PrintPageOrientation of the page
/// sheet through its style chain), the drawing-scale note and Layers
/// (Layer rows: Name, IX, Visible, Print, Lock and the colour,
/// inherit.LayerColor, with a note for a colour not derived) from its
/// PageSheet.
/// Chunk M6.
pub(crate) fn page_facts(p: &Page, d: &Document, r: &Resolver, e: &PageEntry) {
    let id = vsdx_vsd::page_id(e.id, page_dup(d, e));
    p.id.replace(id.clone());
    p.name.replace(e.name.clone());
    p.name_u.replace(e.name_u.clone());
    p.background.set(e.background);
    if e.has_back {
        let mut back = vsdx_vsd::page_id(e.back_page, 1);
        if !has_page_id(d, e.back_page) {
            back = format!("#{}", e.back_page);
            note(
                p,
                &id,
                format!("background page {back} is not in the drawing"),
            );
        }
        p.back_page.replace(back);
    }
    let (page_shape, page_sheet) = sheet_shape(e.page_sheet);
    let w = shape_number(r, &page_shape, vsdx_vsd::CELL_PAGE_WIDTH);
    let h = shape_number(r, &page_shape, vsdx_vsd::CELL_PAGE_HEIGHT);
    match (w, h) {
        (Some(w), Some(h)) if finite_size(w, h) => {
            p.w.set(w);
            p.h.set(h);
            p.has_size.set(true);
            p.orientation.replace(orientation(w, h).into());
        }
        _ => note(p, &id, "page size not derived"),
    }
    if let Some(f) = shape_number(r, &page_shape, vsdx_vsd::CELL_ORIENTATION) {
        if f == 1.0 {
            p.print_orientation.replace("portrait".into());
        } else if f == 2.0 {
            p.print_orientation.replace("landscape".into());
        }
    }
    let cell = |name| {
        r.cell(Some(&page_shape), &vsdx_sheet::shape_cell(name))
            .map(|(c, _)| c)
    };
    if let (Some(page_scale), Some(drawing_scale)) = (cell("PageScale"), cell("DrawingScale"))
        && scaled(&page_scale, &drawing_scale)
    {
        let text = scale_text(&page_scale, &drawing_scale);
        note(
            p,
            &id,
            format!("drawing scale {text}: lengths are stored drawing units"),
        );
    }
    let (layers, _) = vsdx_inherit::page_layers(page_sheet.as_deref());
    for l in layers {
        let mut layer = Layer {
            id: vsdx_vsd::layer_id(&id, &l.name),
            name: l.name.clone(),
            index: l.index,
            visible: l.visible,
            print: l.print,
            lock: l.lock,
            ..Layer::default()
        };
        let paint = vsdx_inherit::layer_color(d, &l);
        if paint.underived {
            note(
                p,
                &layer.id,
                format!("layer colour {} not derived", l.color),
            );
        } else if !paint.hex.is_empty() {
            layer.color = paint.hex;
            layer.transparency = paint.trans;
            layer.has_transparency = paint.has_trans;
        }
        p.layers.borrow_mut().push(layer);
    }
}

/// scaleText returns the drawing scale of two scale cells as
/// "<PageScale> = <DrawingScale>", each as its stored value (geom.FormatNum)
/// and unit abbreviation as stored (IN_F and FT_I as in and ft), which
/// chunk CC6 derives the page note and the scaled-page refusal from.
/// It reports "" when either cell is not a number.
pub(crate) fn scale_text(page_scale: &SheetCell, drawing_scale: &SheetCell) -> String {
    let ps = scale_pair(page_scale);
    let ds = scale_pair(drawing_scale);
    if ps.is_empty() || ds.is_empty() {
        return String::new();
    }
    format!("{ps} = {ds}")
}

/// scaled reports whether two scale cells differ, as numbers or in
/// unit (IN and IN_F are the same unit, FT and FT_I likewise): a page
/// whose PageScale and DrawingScale differ is a scaled page, whose
/// geometry v1 does not edit. A cell that is not a number is never
/// scaled.
pub(crate) fn scaled(page_scale: &SheetCell, drawing_scale: &SheetCell) -> bool {
    match (
        vsdx_vsd::number(&page_scale.v),
        vsdx_vsd::number(&drawing_scale.v),
    ) {
        (Some(ps), Some(ds)) => {
            ps != ds || scale_unit(&page_scale.u) != scale_unit(&drawing_scale.u)
        }
        _ => false,
    }
}

/// scalePair returns one scale cell as "<number> <unit>" (the number
/// alone when the unit is empty), or "" when the cell is not a number.
pub(crate) fn scale_pair(cell: &SheetCell) -> String {
    let Some(n) = vsdx_vsd::number(&cell.v) else {
        return String::new();
    };
    let u = scale_unit(&cell.u);
    if u.is_empty() {
        geom::format_num(n)
    } else {
        format!("{} {u}", geom::format_num(n))
    }
}

/// scaleUnit returns Visio's abbreviation for a stored unit U: IN,
/// IN_F to in, FT, FT_I to ft, MM to mm, CM to cm, M to m, and any
/// other unit as stored.
pub(crate) fn scale_unit(u: &str) -> &str {
    match u {
        "IN" | "IN_F" => "in",
        "FT" | "FT_I" => "ft",
        "MM" => "mm",
        "CM" => "cm",
        "M" => "m",
        _ => u,
    }
}

/// layerMembers returns the layer addresses of a LayerMember value
/// ("0;2"); an index with no layer row is left out with a note. Chunk M6.
pub(crate) fn layer_members(p: &Page, v: &str) -> Vec<String> {
    let mut out = Vec::new();
    if v.is_empty() {
        return out;
    }
    for tok in vsdx_inherit::member_tokens(v) {
        let Some(ix) = vsdx_inherit::member_index(tok) else {
            note(
                p,
                &p.id.borrow(),
                format!("layer index {tok} has no layer row"),
            );
            continue;
        };
        match p.layers.borrow().iter().find(|l| l.index == ix) {
            Some(layer) => out.push(layer.id.clone()),
            None => note(
                p,
                &p.id.borrow(),
                format!("layer index {ix} has no layer row"),
            ),
        }
    }
    out
}

/// PageSheet returns a Page holding only the page-sheet facts of e (ID,
/// names, background, size, orientations, layers, notes), without its
/// shapes: the summary's page entries (read.Document, chunk R1). Chunk M6.
pub fn page_sheet(d: Option<&Document>, r: &Resolver, e: Option<&PageEntry>) -> Rc<Page> {
    let p = Page::default();
    if let (Some(d), Some(e)) = (d, e) {
        page_facts(&p, d, r, e);
    }
    Rc::new(p)
}

/// hasPageID reports whether d has a page with stored ID id.
pub(crate) fn has_page_id(d: &Document, id: u32) -> bool {
    d.pages.borrow().iter().any(|e| e.id == id)
}

/// pageContext returns the resolver shape of PageSheet node as every
/// shape's page context (inherit.Shape.Page), or nil when the page or
/// master has no PageSheet, so a theme index of 65534 is not derived
/// rather than read from an empty sheet.
pub(crate) fn page_context(node: Option<Node>) -> Option<Rc<Shape>> {
    node.map(vsdx_inherit::page_shape)
}

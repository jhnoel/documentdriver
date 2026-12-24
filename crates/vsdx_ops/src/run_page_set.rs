use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::fmt::v_f64;
use gostd::strconv::{itoa, parse_uint};
use ooxml_tree::{Document, Kind, Node};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use vsdx_edit::EditCell;
use vsdx_sheet::shape_cell;
use vsdx_vsd as vsd;

/// The error for the operation's target when it cannot be read.
fn unreadable(target: &str, detail: impl Into<String>) -> gostd::Error {
    gostd::Error::of(vsdx_edit::Unreadable {
        target: target.to_string(),
        detail: detail.into(),
    })
}

/// Reports whether n is the element local of the main namespace.
fn is_elem(n: Node, local: &str) -> bool {
    n.local() == local && vsd::is_main(n.space())
}

/// resolvePage returns the page address raw names, resolving $alias
/// (with what may follow it) through ResolveAlias: a resolved
/// address that is no page (a shape, layer, prop or field suffix
/// that names one) is operation_failed at field.
pub(crate) fn resolve_page(
    raw: &str,
    aliases: &BTreeMap<String, String>,
    field: &str,
) -> Result<String> {
    let resolved = resolve_alias(raw, aliases, field)?;
    if !vsd::parse(&resolved).is_ok_and(|a| a.kind == vsd::KIND_PAGE && !a.in_master) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{resolved} is not a page address"
        )
        .into());
    }
    Ok(resolved)
}

/// sizeInches returns the plan size in inches (units pt or in).
pub(crate) fn size_inches(size: &[f64], units: &str) -> (f64, f64) {
    let per_inch = if units == "in" {
        1.0
    } else {
        vsd::POINTS_PER_INCH as f64
    };
    let at = |i: usize| size.get(i).copied().unwrap_or(0.0) / per_inch;
    (at(0), at(1))
}

/// shownSize returns the plan size in inches, keeping the stored
/// width or height (oldW, oldH inches) where the plan's value is the
/// one read shows for it in the plan's units (vsd.SameShown over
/// vsd.ShowInches), so read's size sent back writes nothing.
pub(crate) fn shown_size(size: &[f64], units: &str, old_w: f64, old_h: f64) -> (f64, f64) {
    let (mut w, mut h) = size_inches(size, units);
    let in_ = units == "in";
    let same = |i: usize, old: f64| {
        size.get(i)
            .is_some_and(|&v| vsd::same_shown(v, in_, &vsd::show_inches(old, in_)))
    };
    if same(0, old_w) {
        w = old_w;
    }
    if same(1, old_h) {
        h = old_h;
    }
    (w, h)
}

/// sizeOkay reports whether size, in units, is two finite positive
/// numbers whose inches, the form a page stores, are positive too: the
/// smallest positive number of points is 0 inches.
pub(crate) fn size_okay(size: &[f64], units: &str) -> bool {
    let (w, h) = size_inches(size, units);
    size.len() == 2 && size.iter().all(|v| v.is_finite()) && w > 0.0 && h > 0.0
}

/// orientationOf returns the shape of a w by h inch page.
pub(crate) fn orientation_of(w: f64, h: f64) -> String {
    if h > w {
        "portrait".to_string()
    } else if w > h {
        "landscape".to_string()
    } else {
        String::new()
    }
}

/// orientationInt returns the print value of an orientation.
pub(crate) fn orientation_int(o: &str) -> i64 {
    match o {
        "portrait" => 1,
        "landscape" => 2,
        _ => 0,
    }
}

/// openDoc opens the workspace package for styles and part names.
pub(crate) fn open_doc(
    ws: &vsdx_edit::Workspace,
) -> Result<(Rc<vsdx_doc::Document>, Rc<vsdx_inherit::Resolver>)> {
    let d = vsdx_doc::open(&ws.package()).map_err(|err| errorf!(wrap err; "vsdx page: {err}"))?;
    let r = vsdx_inherit::new(&d);
    Ok((d, r))
}

/// pagesPartName returns the pages.xml part of the drawing.
pub(crate) fn pages_part_name(ws: &vsdx_edit::Workspace, d: &vsdx_doc::Document) -> Result<String> {
    let part = d.part.borrow().clone();
    let rels = ws
        .package()
        .rels(&part)
        .map_err(|err| errorf!(wrap err; "vsdx page: {err}"))?;
    for rel in rels.all() {
        if rel.external() || !ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_PAGES) {
            continue;
        }
        if let Ok(part) = rels.target_part(&rel) {
            return Ok(part);
        }
    }
    let err = vsdx_edit::err_not_found();
    Err(errorf!(wrap err; "{err}: pages"))
}

/// shapeIDOf returns the stored ID of a Shape or Page element.
pub(crate) fn shape_id_of(n: Node) -> Option<u32> {
    parse_uint(&n.attr("ID")?, 10, 32).ok().map(|u| u as u32)
}

/// pageElem returns the dup-th Page with stored ID id in root.
pub(crate) fn page_elem(root: Node, id: u32, dup: i64) -> Option<Node> {
    let nth = usize::try_from(dup.checked_sub(1)?).ok()?;
    root.elements_seq()
        .filter(|&c| is_elem(c, vsd::ELEM_PAGE) && shape_id_of(c) == Some(id))
        .nth(nth)
}

/// pageSheetOf returns the PageSheet child of a Page element.
pub(crate) fn page_sheet_of(elem: impl Into<Option<Node>>) -> Option<Node> {
    elem.into()?
        .elements_seq()
        .find(|&c| is_elem(c, vsd::ELEM_PAGE_SHEET))
}

/// pageFacts returns the effective size and print value of a sheet.
pub(crate) fn page_facts(
    r: &vsdx_inherit::Resolver,
    page_sheet: impl Into<Option<Node>>,
) -> (f64, f64, bool, i64) {
    let sheet = page_sheet.into().map(|ps| vsdx_sheet::index(ps).0);
    let shape = vsdx_inherit::Shape {
        sheet: RefCell::new(sheet),
        ..Default::default()
    };
    let number = |name: &str| {
        r.cell(Some(&shape), &shape_cell(name.to_string()))
            .and_then(|(c, _)| vsd::number(&c.v))
    };
    let (Some(w), Some(h)) = (number(vsd::CELL_PAGE_WIDTH), number(vsd::CELL_PAGE_HEIGHT)) else {
        return (0.0, 0.0, false, 0);
    };
    (w, h, true, print_value(number(vsd::CELL_ORIENTATION)))
}

/// The print orientation f stores: 1 or 2, and 0 for anything else.
fn print_value(f: Option<f64>) -> i64 {
    match f {
        Some(1.0) => 1,
        Some(2.0) => 2,
        _ => 0,
    }
}

/// inheritedPrint returns the effective print of a new page.
pub(crate) fn inherited_print(r: &vsdx_inherit::Resolver) -> i64 {
    print_value(
        r.cell(None, &shape_cell(vsd::CELL_ORIENTATION))
            .and_then(|(c, _)| vsd::number(&c.v)),
    )
}

/// pagePartOf resolves the contents part of a Page element.
pub(crate) fn page_part_of(
    ws: &vsdx_edit::Workspace,
    pages_part: &str,
    elem: impl Into<Option<Node>>,
) -> String {
    let part = || {
        let rel = elem
            .into()?
            .elements_seq()
            .find(|&c| is_elem(c, vsd::ELEM_REL))?;
        let rel_id = rel.attr_ns(vsd::NS_REL, "id").filter(|id| !id.is_empty())?;
        let rels = ws.package().rels(pages_part).ok()?;
        rels.target_part(&rels.get(&rel_id)?).ok()
    };
    part().unwrap_or_default()
}

/// topObjects returns the top-level object addresses on contents.
pub(crate) fn top_objects(contents: impl Into<Option<Document>>, container: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(root) = contents.into().and_then(|d| d.root()) else {
        return out;
    };
    let Some(shapes) = root.elements_seq().find(|&c| is_elem(c, vsd::ELEM_SHAPES)) else {
        return out;
    };
    walk_page_shapes(root, container, &mut |addr, n| {
        if n.parent() == Some(shapes) {
            out.push(addr.to_string());
        }
    });
    out
}

/// staleDependents returns "addr Cell" for ThePage! dependents.
pub(crate) fn stale_dependents(
    contents: impl Into<Option<Document>>,
    container: &str,
    w_changed: bool,
    h_changed: bool,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if !w_changed && !h_changed {
        return out;
    }
    let Some(root) = contents.into().and_then(|d| d.root()) else {
        return out;
    };
    let mut seen: HashMap<u32, i64> = HashMap::new();
    let mut cur = String::new();
    root.walk(&mut |n| {
        if n.kind() != Kind::ElementNode {
            return true;
        }
        if is_elem(n, vsd::ELEM_SHAPE) {
            if vsd::deleted(n) {
                return false;
            }
            cur = match shape_id_of(n) {
                Some(id) => {
                    let dup = seen.entry(id).or_insert(0);
                    *dup += 1;
                    vsd::shape_id(container, id, *dup)
                }
                None => String::new(),
            };
            return true;
        }
        if cur.is_empty() || out.len() >= 10 || !is_elem(n, vsd::ELEM_CELL) {
            return true;
        }
        let Some(f) = n.attr("F").filter(|f| f.contains("ThePage!")) else {
            return true;
        };
        if h_changed && f.contains(vsd::CELL_PAGE_HEIGHT)
            || w_changed && f.contains(vsd::CELL_PAGE_WIDTH)
        {
            out.push(format!("{cur} {}", n.attr("N").unwrap_or_default()));
        }
        true
    });
    out
}

/// formulaOK reports whether f is in the decision (c) allow list.
pub(crate) fn formula_ok(f: &str) -> bool {
    if matches!(
        f,
        "" | vsd::FORMULA_INHERITED | vsd::FORMULA_NONE | "THEMEVAL()"
    ) || f.starts_with("THEMEGUARD(")
    {
        return true;
    }
    let t = gostd::strings::trim_space(f);
    if vsd::number(t).is_some() {
        return true;
    }
    match gostd::strings::fields(t)[..] {
        [n, unit] => {
            vsd::number(n).is_some()
                && matches!(unit, "IN" | "FT" | "MM" | "CM" | "M" | "PT" | "DEG" | "RAD")
        }
        _ => false,
    }
}

/// unwritableCells returns the first cell of names outside the
/// allow list, for the formula refusal form.
pub(crate) fn unwritable_cells(
    page_sheet: impl Into<Option<Node>>,
    names: &[&str],
) -> Vec<FormulaCell> {
    let Some(page_sheet) = page_sheet.into() else {
        return Vec::new();
    };
    let (sh, _) = vsdx_sheet::index(page_sheet);
    for &name in names {
        if let Some(c) = sh
            .cell(&shape_cell(name.to_string()))
            .filter(|c| !formula_ok(&c.f))
        {
            return vec![FormulaCell {
                name: name.to_string(),
                formula: c.f.into_owned(),
            }];
        }
    }
    Vec::new()
}

impl PageSetSpec {
    /// Run applies page.set (decision 6): size and orientation, then
    /// background and background_page, then layers (setPageLayers).
    /// Changed: the page when it wrote, and the objects whose layers read
    /// shows differently; deleted: the layer addresses that no longer
    /// resolve (a deleted layer, a renamed layer's old name).
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        src: Rc<dyn ids::Source>,
    ) -> Result<(String, Vec<String>, Vec<String>, String)> {
        let addr = resolve_page(&self.at, aliases, "at")?;
        let (mut changed, mut stale) = (Vec::new(), String::new());
        if self.size.is_some() || !self.orientation.is_empty() {
            (_, changed, _, stale) = self.run_size(ws, aliases, units, &*src)?;
        }
        let wrote = apply_background(
            ws,
            aliases,
            &addr,
            self.background.as_ref(),
            &self.background_page,
        )?;
        if wrote && !changed.contains(&addr) {
            changed.insert(0, addr.clone());
        }
        let mut deleted = Vec::new();
        if let Some(layers) = &self.layers {
            let lc = set_page_layers(ws, &vsdx_inherit::new(&ws.doc()), &addr, layers)?;
            if lc.wrote && !changed.contains(&addr) {
                changed.insert(0, addr);
            }
            // Objects whose layers read shows differently, and the layer
            // addresses that no longer resolve (§4).
            let mut listed: HashSet<String> = changed.iter().cloned().collect();
            for o in lc.objects {
                if listed.insert(o.clone()) {
                    changed.push(o);
                }
            }
            deleted = lc.gone;
        }
        Ok((String::new(), changed, deleted, stale))
    }

    /// runSize applies page.set's size and orientation.
    pub(crate) fn run_size(
        &self,
        ws: &vsdx_edit::Workspace,
        aliases: &BTreeMap<String, String>,
        units: &str,
        _src: &dyn ids::Source,
    ) -> Result<(String, Vec<String>, Vec<String>, String)> {
        let addr = resolve_page(&self.at, aliases, "at")?;
        if self
            .size
            .as_ref()
            .is_some_and(|size| !size_okay(size, units))
        {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "size",
                "size must be two positive numbers"
            )
            .into());
        }
        if !matches!(self.orientation.as_str(), "" | "portrait" | "landscape") {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "orientation",
                "orientation must be portrait or landscape"
            )
            .into());
        }
        let (d, r) = open_doc(ws)?;
        let part = pages_part_name(ws, &d)?;
        let pages = ws
            .core()
            .tree(&part)
            .map_err(|err| unreadable(&addr, vsdx_doc::why(&err)))?;
        let Some(a) = vsd::parse(&addr)
            .ok()
            .filter(|a| a.kind == vsd::KIND_PAGE && !a.in_master)
        else {
            return Err(errorf!("vsdx page: {addr}: want a page address (page0)"));
        };
        let Some(elem) = pages
            .root()
            .and_then(|root| page_elem(root, a.container, a.page_dup))
        else {
            let err = vsdx_edit::err_not_found();
            return Err(errorf!(wrap err; "{err}: {addr}"));
        };
        let page_sheet = page_sheet_of(elem);
        let (old_w, old_h, has_size, old_print) = page_facts(&r, page_sheet);
        if !has_size {
            return Err(unreadable(&addr, "page size not derived"));
        }
        let (new_w, new_h);
        let mut desired = 0;
        if let Some(size) = &self.size {
            (new_w, new_h) = shown_size(size, units, old_w, old_h);
            let shape = orientation_of(new_w, new_h);
            if !self.orientation.is_empty() && shape != self.orientation {
                return Err(orientation_mismatch(size, &shape, &self.orientation).into());
            }
            // A size equal to read's, with no orientation, is read's
            // output sent back: it leaves the print orientation as it is,
            // even where it disagrees with the size's shape.
            if !self.orientation.is_empty() {
                desired = orientation_int(&self.orientation);
            } else if new_w != old_w || new_h != old_h {
                desired = orientation_int(&shape);
            }
        } else {
            if self.orientation.is_empty() {
                return Err(cli::err!(
                    cli::CODE_INVALID_OPERATION,
                    "",
                    "page.set needs orientation or size"
                )
                .into());
            }
            let derived = orientation_of(old_w, old_h);
            (new_w, new_h) = if derived.is_empty() || self.orientation == derived {
                (old_w, old_h)
            } else {
                (old_h, old_w)
            };
            desired = orientation_int(&self.orientation);
        }
        let size_changed = new_w != old_w || new_h != old_h;
        let derived = orientation_of(old_w, old_h);
        if !size_changed
            && (self.orientation.is_empty()
                || !derived.is_empty() && orientation_int(&derived) == desired)
        {
            // The size read shows, sent back alone, is a no-op: it does not
            // align the print orientation either. Read's own size and
            // orientation sent back: the page's shape does not change, so
            // the print orientation does not follow it (a no-op, even where
            // print_orientation differs).
            desired = 0;
        }
        if size_changed {
            scaled_refusal(&r, Some(&d), a.container, a.page_dup, &addr, "size")?;
        }
        let cell = |n: &str, v: String| EditCell {
            n: n.to_string(),
            v,
            ..Default::default()
        };
        let mut cells = Vec::new();
        if size_changed {
            // An error when a cell is refused.
            formula_refusal(
                &addr,
                "size",
                &unwritable_cells(page_sheet, &[vsd::CELL_PAGE_WIDTH, vsd::CELL_PAGE_HEIGHT]),
            )?;
            cells.push(cell(vsd::CELL_PAGE_WIDTH, vsd::format_inches(new_w)));
            cells.push(cell(vsd::CELL_PAGE_HEIGHT, vsd::format_inches(new_h)));
        }
        if desired != 0 && desired != old_print {
            formula_refusal(
                &addr,
                "orientation",
                &unwritable_cells(page_sheet, &[vsd::CELL_ORIENTATION]),
            )?;
            cells.push(cell(vsd::CELL_ORIENTATION, itoa(desired)));
        }
        if cells.is_empty() {
            return Ok(Default::default());
        }
        let mut stale = String::new();
        let mut changed = vec![addr.clone()];
        if size_changed {
            let content_part = page_part_of(ws, &part, elem);
            let contents = if content_part.is_empty() {
                None
            } else {
                ws.core().tree(&content_part).ok()
            };
            let container = vsd::page_id(a.container, a.page_dup);
            let kept = stale_dependents(contents, &container, new_w != old_w, new_h != old_h);
            if !kept.is_empty() {
                stale = kept.join(", ") + " left stale";
            }
            changed.extend(top_objects(contents, &container));
        }
        ws.set_cells(&addr, &cells)?;
        Ok((String::new(), changed, Vec::new(), stale))
    }
}

/// orientationMismatch is the invalid_operation at orientation for a
/// size that contradicts the orientation asked for; a square size
/// (shape "") takes no orientation.
pub(crate) fn orientation_mismatch(size: &[f64], shape: &str, asked: &str) -> cli::Error {
    let at = |i: usize| v_f64(size.get(i).copied().unwrap_or(0.0));
    let (w, h) = (at(0), at(1));
    if shape.is_empty() {
        return cli::err!(
            cli::CODE_INVALID_OPERATION,
            "orientation",
            "size [{w} {h}] is square: a square size takes no orientation"
        );
    }
    cli::err!(
        cli::CODE_INVALID_OPERATION,
        "orientation",
        "size [{w} {h}] is {shape}, not {asked}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_allow_list() {
        for f in [
            "",
            "Inh",
            "No Formula",
            "THEMEVAL()",
            "THEMEGUARD(RGB(1,2,3))",
            " 8.5 ",
            "8.5 IN",
            "210  MM",
        ] {
            assert!(formula_ok(f), "{f}");
        }
        for f in [
            "THEMEVAL(1)",
            "Width*0.5",
            "8.5 in",
            "8.5 IN IN",
            "x IN",
            "8.5IN",
        ] {
            assert!(!formula_ok(f), "{f}");
        }
    }

    #[test]
    fn orientation_messages() {
        assert_eq!(
            orientation_mismatch(&[8.5, 8.5], "", "portrait").message,
            "size [8.5 8.5] is square: a square size takes no orientation"
        );
        assert_eq!(
            orientation_mismatch(&[1e21, 792.0], "landscape", "portrait").message,
            "size [1e+21 792] is landscape, not portrait"
        );
        assert!(!size_okay(&[1.0], "pt") && !size_okay(&[1.0, f64::INFINITY], "pt"));
        assert!(size_okay(&[1.0, 2.0], "pt"));
        assert!(!size_okay(&[1e-323, 34.0], "pt") && size_okay(&[1e-323, 34.0], "in"));
    }
}

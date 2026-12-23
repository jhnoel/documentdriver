use crate::*;
use gostd::Result;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// PageInfo locates one page: its stored order, which is also its PDF
/// page in LibreOffice's export, and its size in points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageInfo {
    /// the page address, "page0"
    pub page: String,
    /// 0-based PDF page index, the page's stored order
    pub index: i64,
    /// pages in stored order
    pub count: i64,
    /// the page is a background page
    pub background: bool,
    /// page size in points
    pub w: f64,
    pub h: f64,
}

/// Locate maps address to its PageInfo. LibreOffice exports every page,
/// background pages included, in pages.xml order (measured on V8: page0
/// is PDF page 1 composited with its background page3, page1 is PDF
/// page 2, and page3 is PDF page 3 on its own), so the index is the
/// 0-based PDF page number. A non-page or unknown address is not_found
/// at --page; a page whose size cannot be derived is an error; a page
/// that cannot be read (its part is missing or not well formed) is
/// unreadable_target at --page, as read refuses it, so a caller that
/// renders the page refuses it before any rendering; a drawing that cannot
/// be opened is invalid_document.
pub fn locate(input: &[u8], address: &str) -> Result<PageInfo> {
    let a = vsdx_vsd::parse(address)
        .map_err(|err| cli::Error::new(cli::CODE_NOT_FOUND, "--page", err.to_string()))?;
    let not_found = || {
        cli::err!(
            cli::CODE_NOT_FOUND,
            "--page",
            "no page {address}: not found"
        )
    };
    if a.kind != vsdx_vsd::KIND_PAGE {
        return Err(not_found().into());
    }
    let (_, d, r) =
        open_doc(input).map_err(|err| cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err))?;
    let pages = d.pages.borrow();
    let index = page_index(&pages, a.container, a.page_dup)
        .ok_or_else(|| absent(&d, a.kind, not_found()))?;
    let e = Some(&pages[index]);
    let p = vsdx_model::page_sheet(Some(&d), &r, e);
    if !p.has_size.get() {
        gostd::bail!("vsdx: page {address} has no page size");
    }
    vsdx_model::build_page(Some(&d), &r, e, &vsdx_model::Options::default())
        .map_err(|err| unreadable("--page", "the page cannot be read", &err))?;
    let ppi = vsdx_vsd::POINTS_PER_INCH as f64;
    Ok(PageInfo {
        page: p.id.borrow().clone(),
        index: index as i64,
        count: pages.len() as i64,
        background: p.background.get(),
        w: p.w.get() * ppi,
        h: p.h.get() * ppi,
    })
}

/// glued_ends are the glued connector ends of the page at address, by the
/// connector's address and whether it is the begin, each with whether it is
/// where its glue puts it (None: that cannot be derived). A page that is not
/// there or cannot be read has none.
pub fn glued_ends<'a>(
    input: impl Into<Input<'a>>,
    address: &str,
) -> Result<BTreeMap<(String, bool), Option<bool>>> {
    let (_, d, r) = open_doc(input)?;
    let Ok(a) = vsdx_vsd::parse(address) else {
        return Ok(BTreeMap::new());
    };
    let e = page_entry(&d, a.container, a.page_dup);
    let o = vsdx_model::Options::default();
    let Ok(p) = vsdx_model::build_page(Some(&d), &r, e.as_deref(), &o) else {
        return Ok(BTreeMap::new());
    };
    let ends = p.connections.take().into_iter().flat_map(|c| {
        let glue = [c.from_glue, c.to_glue].into_iter().zip(c.at_glue);
        glue.zip([true, false])
            .filter(|((glue, _), _)| !glue.is_empty())
            .map(move |((_, at), begin)| ((c.connector.clone(), begin), at))
    });
    Ok(ends.collect())
}

/// text_overflows are the objects among ids on the page at address, but its
/// connectors, whose text box cannot hold their text: the address, the reason
/// (box: lower than one line or narrower than one character; insets: they
/// leave no room) and the numbers in words. A line is as high as its font. A
/// page that is not there or cannot be read has none.
pub fn text_overflows<'a>(
    input: impl Into<Input<'a>>,
    address: &str,
    ids: &HashSet<&str>,
) -> Result<Vec<(String, &'static str, String)>> {
    let (_, d, r) = open_doc(input)?;
    let Ok(a) = vsdx_vsd::parse(address) else {
        return Ok(Vec::new());
    };
    let e = page_entry(&d, a.container, a.page_dup);
    let o = vsdx_model::Options {
        draw: true,
        ..Default::default()
    };
    let Ok(p) = vsdx_model::build_page(Some(&d), &r, e.as_deref(), &o) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for o in p.objects.borrow().iter() {
        if o.kind == vsdx_model::CONNECTOR || !ids.contains(o.id.as_str()) {
            continue;
        }
        let drawing = o.draw.borrow().clone();
        let text = drawing.and_then(|d| d.text.borrow().clone());
        if let Some((reason, detail)) = text.and_then(|text| overflow(&text)) {
            out.push((o.id.clone(), reason, detail));
        }
    }
    Ok(out)
}

/// overflow is why the text block text cannot hold its text, and the numbers
/// in words, or None when it can or has none.
fn overflow(text: &vsdx_model::TextBlock) -> Option<(&'static str, String)> {
    // The lowest line and the widest character.
    let (mut line, mut wide) = (f64::INFINITY, 0.0f64);
    for para in &text.paras {
        let shown = |run: &&vsdx_model::TextRun| !run.text.trim().is_empty();
        let mut high = 0.0f64;
        for run in para.runs.iter().filter(shown) {
            let style = &run.style;
            high = high.max(style.size);
            for c in run.text.chars().filter(|c| !c.is_whitespace()) {
                let ems = render::rune_width(&style.font, style.bold, style.italic, c);
                wide = wide.max(ems * style.size);
            }
        }
        if high > 0.0 {
            line = line.min(high);
        }
    }
    if line == f64::INFINITY {
        return None;
    }
    let n = geom::format_num;
    if text.h < line {
        let detail = format!("text box {} pt high, a line {} pt", n(text.h), n(line));
        return Some(("box", detail));
    }
    if text.w < wide {
        let detail = format!("text box {} pt wide, a character {} pt", n(text.w), n(wide));
        return Some(("box", detail));
    }
    let [left, top, right, bottom] = text.margin;
    let full = |side: &str, a: f64, b: f64, size: f64| {
        (a + b >= size).then(|| {
            (
                "insets",
                format!(
                    "{side} insets {} + {} pt, text box {} pt",
                    n(a),
                    n(b),
                    n(size)
                ),
            )
        })
    };
    full("left and right", left, right, text.w)
        .or_else(|| full("top and bottom", top, bottom, text.h))
}

/// PageModel returns the read model of one page (or master) of input,
/// with its objects kept by o.IDs and o.Region, as Page shows them but
/// without the JSON. An unknown address is not_found; a page that
/// cannot be read is unreadable_target at --page (at --master for a
/// master), as Page reports it.
pub fn page_model(input: &[u8], address: &str, o: &Options) -> Result<Rc<vsdx_model::Page>> {
    let a = vsdx_vsd::parse(address)
        .map_err(|err| cli::Error::new(cli::CODE_NOT_FOUND, "", err.to_string()))?;
    if a.kind != vsdx_vsd::KIND_PAGE && a.kind != vsdx_vsd::KIND_MASTER {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "", "no page {address}: not found").into());
    }
    let (_, d, r) = open_doc(input)?;
    let full = o.detail == "full";
    let mo = vsdx_model::Options {
        sites: o.detail == "sites" || full,
        full,
        ..Default::default()
    };
    let p = build_container(&d, &r, &a, &mo, address, || {
        cli::err!(
            cli::CODE_NOT_FOUND,
            "--page",
            "no page {address}: not found"
        )
    })?;
    check_ids(&p, address, &o.ids)?;
    let kept = select_objects(&p, o);
    p.objects.replace(kept);
    Ok(p)
}

/// buildContainer builds the page or master a, parsed from address,
/// names. A master that does not exist is not_found at --master, a page
/// no_page's error; one that cannot be read is unreadable_target at
/// --master or --page.
pub(crate) fn build_container(
    d: &Rc<vsdx_doc::Document>,
    r: &Rc<vsdx_inherit::Resolver>,
    a: &vsdx_vsd::Address,
    mo: &vsdx_model::Options,
    address: &str,
    no_page: impl FnOnce() -> cli::Error,
) -> Result<Rc<vsdx_model::Page>> {
    if a.kind == vsdx_vsd::KIND_MASTER {
        let m = d.master(a.container).ok_or_else(|| {
            let path = "--master";
            let err = cli::err!(cli::CODE_NOT_FOUND, path, "no master {address}: not found");
            absent(d, a.kind, err)
        })?;
        return vsdx_model::build_master(Some(d), r, Some(&m), mo)
            .map_err(|err| unreadable("--master", "the master cannot be read", &err));
    }
    let e = page_entry(d, a.container, a.page_dup).ok_or_else(|| absent(d, a.kind, no_page()))?;
    vsdx_model::build_page(Some(d), r, Some(&e), mo)
        .map_err(|err| unreadable("--page", "the page cannot be read", &err))
}

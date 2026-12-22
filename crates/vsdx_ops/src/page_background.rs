use crate::*;
use gostd::Result;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap};
use vsdx_vsd as vsd;

/// bgPage is one page in stored order with its background facts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct BgPage {
    pub(crate) addr: String,
    pub(crate) id: u32,
    pub(crate) background: bool,
    pub(crate) back: u32,
    pub(crate) has_back: bool,
}

/// bgPages lists the pages of pages.xml in stored order with their
/// Background and BackPage attributes, from the working tree.
pub(crate) fn bg_pages(ws: &vsdx_edit::Workspace) -> Result<Vec<BgPage>> {
    let mut out = Vec::new();
    let Some(root) = ws.pages_root()? else {
        return Ok(out);
    };
    let mut seen: HashMap<u32, i64> = HashMap::new();
    for c in root.elements_seq() {
        if c.local() != vsd::ELEM_PAGE || !vsd::is_main(c.space()) {
            continue;
        }
        let Some(id) = shape_id_of(c) else { continue };
        let dup = seen.entry(id).or_insert(0);
        *dup += 1;
        let back = back_page_of(c);
        out.push(BgPage {
            addr: vsd::page_id(id, *dup),
            id,
            background: c
                .attr("Background")
                .and_then(|v| vsd::bool(&v))
                .unwrap_or(false),
            back: back.unwrap_or(0),
            has_back: back.is_some(),
        });
    }
    Ok(out)
}

/// backPageOf reads a Page element's BackPage ID.
pub(crate) fn back_page_of(c: Node) -> Option<u32> {
    let n = vsd::number(&c.attr("BackPage")?)?;
    if n < 0.0 || n > f64::from(u32::MAX) || n.fract() != 0.0 {
        return None;
    }
    Some(n as u32)
}

/// pageOrderMixed reports whether a foreground page comes after a
/// background page in pages.
pub(crate) fn page_order_mixed(pages: &[BgPage]) -> bool {
    let mut saw_back = false;
    for p in pages {
        if p.background {
            saw_back = true;
        } else if saw_back {
            return true;
        }
    }
    false
}

/// checkPageOrder refuses (operation_failed at field) an op that
/// left the stored order mixed when it was not mixed before.
pub(crate) fn check_page_order(
    ws: &vsdx_edit::Workspace,
    before: &[BgPage],
    field: &str,
) -> Result<()> {
    if page_order_mixed(before) {
        return Ok(());
    }
    if page_order_mixed(&bg_pages(ws)?) {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, field, "foreground pages come before background pages: this order would put a foreground page after a background page").into());
    }
    Ok(())
}

/// findBg returns the page of pages at addr.
pub(crate) fn find_bg(pages: &[BgPage], addr: &str) -> Option<BgPage> {
    pages.iter().find(|p| p.addr == addr).cloned()
}

/// applyBackground applies page.add's or page.set's background and
/// background_page to the page at addr (docs/contract.md §3,
/// Background pages), kind first. It reports whether anything was
/// written. back is a page address, "none", or "" when not given.
pub(crate) fn apply_background(
    ws: &vsdx_edit::Workspace,
    aliases: &BTreeMap<String, String>,
    addr: &str,
    background: Option<&bool>,
    back: &str,
) -> Result<bool> {
    if background.is_none() && back.is_empty() {
        return Ok(false);
    }
    let mut pages = bg_pages(ws)?;
    let Some(mut cur) = find_bg(&pages, addr) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no {addr}: not found").into());
    };
    let mut wrote = false;
    if let Some(&background) = background.filter(|b| **b != cur.background) {
        if background {
            if pages.iter().filter(|p| !p.background).count() <= 1 {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    "background",
                    "{addr} is the last foreground page"
                )
                .into());
            }
        } else if let Some(p) = pages
            .iter()
            .find(|p| p.has_back && p.back == cur.id && p.addr != addr)
        {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "background",
                "{} uses {addr} as its background: set its background_page to \"none\" first",
                p.addr
            )
            .into());
        }
        ws.set_page_background(addr, Some(&background), None, false)?;
        move_for_kind(ws, addr, background)?;
        wrote = true;
        pages = bg_pages(ws)?;
        cur = find_bg(&pages, addr).unwrap_or_default();
    }
    match back {
        "" => {}
        "none" => {
            if cur.has_back {
                ws.set_page_background(addr, None, None, true)?;
                wrote = true;
            }
        }
        _ => {
            let target = resolve_alias(back, aliases, "background_page")?;
            if !vsd::parse(&target).is_ok_and(|a| a.kind == vsd::KIND_PAGE && !a.in_master) {
                return Err(cli::err!(
                    cli::CODE_NOT_FOUND,
                    "background_page",
                    "{target} is not a page of the drawing"
                )
                .into());
            }
            let Some(tp) = find_bg(&pages, &target) else {
                return Err(cli::err!(
                    cli::CODE_NOT_FOUND,
                    "background_page",
                    "no {target}: not found"
                )
                .into());
            };
            if target == addr {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    "background_page",
                    "{addr} cannot use itself as its background"
                )
                .into());
            }
            if !tp.background {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    "background_page",
                    "{target} is a foreground page: a background_page must be a background page"
                )
                .into());
            }
            let mut p = tp.clone();
            let mut steps = 0;
            while p.has_back && steps <= pages.len() {
                if p.back == cur.id {
                    return Err(cli::err!(
                        cli::CODE_OPERATION_FAILED,
                        "background_page",
                        "{target} would make a cycle of background pages back to {addr}"
                    )
                    .into());
                }
                let Some(next) = by_id(&pages, p.back) else {
                    break;
                };
                p = next;
                steps += 1;
            }
            if !cur.has_back || cur.back != tp.id {
                ws.set_page_background(addr, None, Some(&tp.id), false)?;
                wrote = true;
            }
        }
    }
    Ok(wrote)
}

/// byID returns the first page with stored ID id.
pub(crate) fn by_id(pages: &[BgPage], id: u32) -> Option<BgPage> {
    pages.iter().find(|p| p.id == id).cloned()
}

/// moveForKind moves addr after changing its kind: a background page
/// to the end, a foreground page after the last foreground page.
pub(crate) fn move_for_kind(ws: &vsdx_edit::Workspace, addr: &str, background: bool) -> Result<()> {
    let pages = bg_pages(ws)?;
    if background {
        if let Some(last) = pages.last().filter(|p| p.addr != addr) {
            ws.reorder_page(addr, &last.addr, "after")?;
        }
        return Ok(());
    }
    let others = || pages.iter().filter(|p| p.addr != addr);
    if let Some(last_fg) = others().rfind(|p| !p.background) {
        ws.reorder_page(addr, &last_fg.addr, "after")?;
    } else if let Some(first_bg) = others().find(|p| p.background) {
        ws.reorder_page(addr, &first_bg.addr, "before")?;
    }
    Ok(())
}

use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::fmt::q;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_vsd as vsd;

/// pageInfo is one page in stored order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PageInfo {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) name_u: String,
}

/// currentPages lists pages in stored order from the core tree.
pub(crate) fn current_pages(root: Node) -> Vec<PageInfo> {
    root.elements_seq()
        .filter(|c| c.local() == vsd::ELEM_PAGE && vsd::is_main(c.space()))
        .filter_map(|c| {
            let attr = |name: &str| c.attr(name).unwrap_or_default().into_owned();
            Some(PageInfo {
                id: shape_id_of(c)?,
                name: attr("Name"),
                name_u: attr("NameU"),
            })
        })
        .collect()
}

/// duplicateName reports whether name names a page already.
pub(crate) fn duplicate_name(pages: &[PageInfo], name: &str) -> bool {
    pages
        .iter()
        .any(|p| ascii::equal_fold(&p.name, name) || ascii::equal_fold(&p.name_u, name))
}

/// afterFor returns the after address for a page.add, and the page
/// the new page is moved before when it goes before the first page:
/// AddPage only appends or inserts after a page, so a page before
/// the first is appended and then reordered before to, the first page.
pub(crate) fn after_for(pages: &[PageInfo], to: &str, position: &str) -> Result<(String, String)> {
    if to.is_empty() || position != "before" {
        return Ok((to.to_string(), String::new()));
    }
    let a = vsd::parse(to)?;
    let mut seen = 0;
    let idx = pages.iter().position(|p| {
        if p.id == a.container {
            seen += 1;
        }
        p.id == a.container && seen == a.page_dup
    });
    let Some(idx) = idx else {
        let err = vsdx_edit::err_not_found();
        return Err(errorf!(wrap err; "{err}: {to}"));
    };
    if idx == 0 {
        return Ok((String::new(), to.to_string()));
    }
    let prev = &pages[idx - 1];
    let dup = pages[..idx].iter().filter(|p| p.id == prev.id).count() as i64;
    Ok((vsd::page_id(prev.id, dup), String::new()))
}

/// addSize returns a new page's size in inches and its print value.
pub(crate) fn add_size(s: &PageAddSpec, units: &str) -> (f64, f64, i64) {
    if let Some(size) = &s.size {
        let (w, h) = size_inches(size, units);
        if !s.orientation.is_empty() {
            return (w, h, orientation_int(&s.orientation));
        }
        return (w, h, orientation_int(&orientation_of(w, h)));
    }
    if s.orientation == "landscape" {
        return (11.0, 8.5, 2);
    }
    (8.5, 11.0, 1)
}

impl PageAddSpec {
    /// Run applies page.add.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> Result<(String, Vec<String>, Vec<String>, String)> {
        if self.name.is_empty() {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "name",
                "name must not be empty"
            )
            .into());
        }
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
        if let Some(size) = self.size.as_ref().filter(|_| !self.orientation.is_empty()) {
            let (w, h) = size_inches(size, units);
            let shape = orientation_of(w, h);
            if shape != self.orientation {
                return Err(orientation_mismatch(size, &shape, &self.orientation).into());
            }
        }
        // to and position go together (chunk CC13), as the plan rules
        // refuse a lone one before the drawing is opened: a direct
        // caller gets the same refusal here, before any page is added.
        if let Some((msg, field)) = check_page_add_together(self) {
            return Err(cli::err!(cli::CODE_INVALID_OPERATION, field, "{msg}").into());
        }
        let to_addr = if self.to.is_empty() {
            String::new()
        } else {
            resolve_page(&self.to, aliases, "to")?
        };
        let (d, r) = open_doc(ws)?;
        let part = pages_part_name(ws, &d)?;
        // A page list that is missing or not well formed is the op's
        // target and cannot be read (§10): unreadable_target.
        let pages_tree = ws.core().tree(&part).map_err(|err| {
            gostd::Error::of(vsdx_edit::Unreadable {
                target: "pages".to_string(),
                detail: vsdx_doc::why(&err),
            })
        })?;
        let pages = pages_tree.root().map(current_pages).unwrap_or_default();
        if duplicate_name(&pages, &self.name) {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "name",
                "page name {} is already used",
                q(&self.name)
            )
            .into());
        }
        let order = bg_pages(ws)?;
        if !to_addr.is_empty() && !order.iter().any(|p| p.addr == to_addr) {
            return Err(cli::err!(cli::CODE_NOT_FOUND, "to", "no {to_addr}: not found").into());
        }
        let (mut after, before_first) = after_for(&pages, &to_addr, &self.position)?;
        let background = self.background == Some(true);
        if to_addr.is_empty() && !background {
            // A foreground page goes after the last foreground page, so
            // it stays before the background pages (§3, Background pages).
            if let Some(p) = order.iter().rfind(|p| !p.background) {
                after = p.addr.clone();
            }
            if order.last().is_some_and(|p| p.addr == after) {
                after = String::new();
            }
        }
        let (width, height, desired) = add_size(self, units);
        let orientation = if desired != 0 && desired != inherited_print(&r) {
            desired
        } else {
            0
        };
        let mut entry = |rel_id: &str| -> Result<Vec<u8>> {
            vsdx_emit::page_xml(&vsdx_emit::Page {
                name: self.name.clone(),
                width,
                height,
                orientation,
                rel_id: rel_id.to_string(),
                ..Default::default()
            })
        };
        let addr = ws.add_page(Some(&mut entry), &after)?;
        if !before_first.is_empty() && !ws.reorder_page(&addr, &before_first, "before")? {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "position",
                "the new page could not be placed before the first page"
            )
            .into());
        }
        if background {
            ws.set_page_background(&addr, Some(&true), None, false)?;
        }
        if !to_addr.is_empty() {
            check_page_order(ws, &order, "position")?;
        }
        if !self.background_page.is_empty() {
            if self.background_page == "none" {
                return Err(cli::err!(
                    cli::CODE_INVALID_OPERATION,
                    "background_page",
                    "page.add takes a background page's address, not \"none\""
                )
                .into());
            }
            apply_background(ws, aliases, &addr, None, &self.background_page)?;
        }
        Ok((addr.clone(), vec![addr], Vec::new(), String::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn before_a_page_is_after_the_one_before_it() {
        let pages = [0, 5, 5, 7].map(|id| PageInfo {
            id,
            ..Default::default()
        });
        let got =
            |at: &str, position: &str| after_for(&pages, at, position).map_err(|e| e.to_string());
        let after = |s: &str| Ok((s.to_string(), String::new()));
        assert_eq!(got("", ""), after(""));
        assert_eq!(got("page5", "after"), after("page5"));
        assert_eq!(
            got("page0", "before"),
            Ok((String::new(), "page0".to_string()))
        );
        assert_eq!(got("page5~2", "before"), after("page5"));
        assert_eq!(got("page7", "before"), after("page5~2"));
        assert_eq!(
            got("page9", "before"),
            Err("not in the drawing: page9".to_string())
        );
    }
}

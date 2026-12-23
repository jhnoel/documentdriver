use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// goneRefs is what the plan deleted, by the names formulas and
/// hyperlinks use.
#[derive(Clone, Default)]
pub(crate) struct GoneRefs {
    /// pages are the deleted pages' names; the index is into pageAt,
    /// their addresses.
    pages: PageNames,
    page_at: Vec<String>,
    /// shapes has, by page ID, the address of each deleted shape under
    /// its names (sheetNames).
    shapes: HashMap<u32, HashMap<String, String>>,
}

/// sheetNames returns the names of shape n as a reference spells them, in
/// lower case: Sheet.N, and the Name and NameU it stores.
fn sheet_names(n: Node) -> impl Iterator<Item = String> {
    let stored = ["Name", "NameU"]
        .into_iter()
        .filter_map(move |attr| n.attr(attr).filter(|v| !v.is_empty()))
        .map(|v| ascii::lower(&v));
    shape_id(n)
        .map(|id| format!("sheet.{id}"))
        .into_iter()
        .chain(stored)
}

/// DeadRef is what the cells of one sheet still name of what the plan
/// deleted.
#[derive(Clone, Debug)]
pub struct DeadRef {
    /// At is the address of the sheet: a shape, a page, a master, or
    /// "document".
    pub at: String,
    /// Cells are the cells, as formulas spell them, in stored order.
    pub cells: Vec<String>,
    /// Target is the address the deleted shape or page had.
    pub target: String,
}

impl Workspace {
    /// noteGone records that the plan deletes shape n, at address at, of
    /// page.
    pub(crate) fn note_gone(&self, page: u32, n: Node, at: &str) {
        let mut gone = self.gone.borrow_mut();
        let shapes = gone.shapes.entry(page).or_default();
        shapes.extend(sheet_names(n).map(|name| (name, at.to_string())));
    }

    /// noteGonePage records that the plan deletes the page at address at.
    pub(crate) fn note_gone_page(&self, at: &str, name: &str, name_u: &str) {
        let mut gone = self.gone.borrow_mut();
        let i = gone.page_at.len();
        gone.page_at.push(at.to_string());
        gone.pages.add(name, i);
        gone.pages.add(name_u, i);
    }

    /// DeadReferences returns the formulas and the hyperlinks into the
    /// drawing that name a shape or a page the plan deleted and nothing the
    /// drawing has now, in the order of the drawing. The drawing is read as a
    /// stream for it, and not at all when the plan deleted nothing.
    pub fn dead_references(&self) -> Vec<DeadRef> {
        let gone = self.gone.borrow();
        let mut out: Vec<DeadRef> = Vec::new();
        if gone.shapes.is_empty() && gone.page_at.is_empty() {
            return out;
        }
        let names = self.page_names_now();
        let ids: Vec<u32> = self.doc.pages.borrow().iter().map(|p| p.id).collect();
        let mut live: HashMap<u32, HashSet<String>> = HashMap::new();
        let mut index: HashMap<(Rc<str>, String), usize> = HashMap::new();
        self.scan_cells(&mut |c| {
            for r in c.named() {
                // The deleted page the reference names, if any.
                let page_gone = || {
                    let (i, _) = gone.pages.match_(&r.page, r.link)?;
                    Some(gone.page_at[i].clone())
                };
                let found = if r.page.is_empty() {
                    if c.page.is_empty() {
                        continue; // a shape of the master itself
                    }
                    Some((c.page_id, r.sheet.clone()))
                } else {
                    names.find(&r).map(|(i, sheet)| (ids[i], sheet))
                };
                let target = match found {
                    None => page_gone(),
                    Some((page, sheet)) => {
                        let name = ascii::lower(&sheet);
                        let shape = gone.shapes.get(&page).and_then(|s| s.get(&name)).cloned();
                        // When the page's name is another page's now, that
                        // page may not have the shape.
                        shape
                            .or_else(|| page_gone().filter(|_| !name.is_empty()))
                            .filter(|_| {
                                !live
                                    .entry(page)
                                    .or_insert_with(|| self.live_names(page))
                                    .contains(&name)
                            })
                    }
                };
                let Some(target) = target else { continue };
                let cell = recompute_ref_name(&c.key);
                let i = *index
                    .entry((c.at.clone(), target.clone()))
                    .or_insert_with(|| {
                        out.push(DeadRef {
                            at: c.at.to_string(),
                            cells: Vec::new(),
                            target,
                        });
                        out.len() - 1
                    });
                if out[i].cells.last() != Some(&cell) {
                    out[i].cells.push(cell);
                }
            }
        });
        out
    }

    /// liveNames returns the names of the shapes the pages with ID page
    /// have now.
    fn live_names(&self, page: u32) -> HashSet<String> {
        let mut out = HashSet::new();
        for p in self.doc.pages.borrow().iter() {
            if p.id != page || p.part.is_empty() {
                continue;
            }
            let Some(root) = self.core.tree(&p.part).ok().and_then(|d| d.root()) else {
                continue;
            };
            root.walk(&mut |n| {
                if !is_elem(n, vsdx_vsd::ELEM_SHAPE) {
                    return true;
                }
                if vsdx_vsd::deleted(n) {
                    return false;
                }
                out.extend(sheet_names(n));
                true
            });
        }
        out
    }
}

impl DeadRef {
    /// Detail says what the reference is, for a hazard: its cells, at most
    /// ten, and what they name.
    pub fn detail(&self) -> String {
        const MOST: usize = 10;
        let n = self.cells.len();
        let verb = if n > 1 { "refer" } else { "refers" };
        let mut cells = self.cells[..n.min(MOST)].join(", ");
        if n > MOST {
            cells += &format!(" and {} more", n - MOST);
        }
        format!("{cells} {verb} to {}, which the plan deleted", self.target)
    }
}

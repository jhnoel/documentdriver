use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// renameIndex is what renameRefs has to know of the drawing, kept through
/// operations that only rename pages (OnlyRenames), so that a plan of many
/// renames reads the drawing once.
#[derive(Clone, Default)]
pub(crate) struct RenameIndex {
    /// names are the names of the pages, None when they are to be read
    /// again.
    names: Option<PageNames>,
    /// cells are the cells that name a page, in the order scanPageNames
    /// has them, and byPart the indexes of those of each part.
    cells: Vec<RenameCell>,
    by_part: HashMap<Rc<str>, Vec<usize>>,
    /// byName has the indexes of the cells by nameKey of the names in them.
    by_name: HashMap<String, Vec<usize>>,
}

/// renameCell is a cell that names a page, with its element and that of
/// its sheet once the tree of its part was read.
#[derive(Clone)]
struct RenameCell {
    cell: CellRef,
    node: Option<(Node, Option<Node>)>,
}

/// nameKey returns what name shares with a subaddress that names it: the
/// text before the first "/", in lower case.
fn name_key(name: &str) -> String {
    ascii::lower(name.split_once('/').map_or(name, |(page, _)| page))
}

impl CellRef {
    /// keys returns the nameKey of each page the cell names, once each and
    /// sorted.
    fn keys(&self) -> Vec<String> {
        let named = self.named();
        let pages = named.iter().filter(|n| !n.page.is_empty());
        let mut out: Vec<String> = pages.map(|n| name_key(&n.page)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

impl Workspace {
    /// OnlyRenames says whether the operations from here on do nothing but
    /// rename pages. While they do, RenamePage keeps what it found.
    pub fn only_renames(&self, on: bool) {
        self.renaming.set(on);
        if !on {
            self.renames.take();
        }
    }

    /// renamesNow returns the kept index, or reads the drawing for one.
    fn renames_now(&self) -> RenameIndex {
        self.renames.take().unwrap_or_else(|| {
            let mut x = RenameIndex::default();
            self.scan_page_names(&mut |cell| {
                let at = x.cells.len();
                x.by_part.entry(cell.part.clone()).or_default().push(at);
                for k in cell.keys() {
                    x.by_name.entry(k).or_default().push(at);
                }
                x.cells.push(RenameCell { cell, node: None });
            });
            x
        })
    }

    /// renameRefs rewrites what names page i of the drawing's pages by its
    /// name (its Name or its NameU) to name it name: formulas and hyperlinks
    /// into the drawing (scanPageNames). Call it before the page is renamed. It
    /// returns the addresses of the page shapes and pages it rewrote, once
    /// each.
    pub(crate) fn rename_refs(&self, i: usize, name: &str) -> gostd::Result<Vec<String>> {
        let mut x = self.renames_now();
        let mut names = x.names.take().unwrap_or_else(|| self.page_names_now());
        let to = |old: &str, link: bool| {
            let (at, n) = names.match_(old, link)?;
            (at == i).then(|| name.to_string() + &old[n..])
        };
        let was = {
            let p = &self.doc.pages.borrow()[i];
            [p.name.clone(), p.name_u.clone()]
        };
        let was_keys = [name_key(&was[0]), name_key(&was[1])];
        let mut at: Vec<usize> = was_keys
            .iter()
            .filter_map(|k| x.by_name.get(k))
            .flatten()
            .copied()
            .collect();
        at.sort_unstable();
        at.dedup();
        let mut changed = Vec::new();
        let mut seen = HashSet::new();
        let mut gained: Vec<(String, usize)> = Vec::new();
        let mut keep = self.renaming.get();
        for j in at {
            let c = &x.cells[j].cell;
            let (attr, text) = if c.link {
                ("V", to(&c.text, true))
            } else {
                ("F", vsdx_formula::map_pages(&c.text, &to))
            };
            let Some(text) = text.filter(|text| *text != c.text) else {
                continue;
            };
            self.set_renamed(&mut x, j, attr, &text)?;
            let c = &mut x.cells[j].cell;
            if c.at.starts_with("page") && seen.insert(c.at.clone()) {
                changed.push(c.at.to_string());
            }
            let had = c.keys();
            if !c.link {
                c.refs = vsdx_formula::references(&text);
            }
            c.text = text;
            let has = c.keys();
            gained.extend(has.into_iter().filter(|k| !had.contains(k)).map(|k| (k, j)));
            // The cell's text no longer names anything: read it again.
            keep = keep && (c.link || !c.refs.is_empty());
        }
        if !keep {
            return Ok(changed);
        }
        for k in &was_keys {
            if let Some(js) = x.by_name.get_mut(k) {
                js.retain(|&j| x.cells[j].cell.keys().contains(k));
            }
        }
        for (k, j) in gained {
            x.by_name.entry(k).or_default().push(j);
        }
        names.rename(i, &was, name);
        x.names = (!names.shared).then_some(names);
        self.renames.replace(Some(x));
        Ok(changed)
    }

    /// setRenamed writes text to attribute attr of cell j of x.
    fn set_renamed(
        &self,
        x: &mut RenameIndex,
        j: usize,
        attr: &str,
        text: &str,
    ) -> gostd::Result<()> {
        let part = x.cells[j].cell.part.clone();
        if x.cells[j].node.is_none() {
            self.locate(x, &part)?;
        }
        let c = &x.cells[j];
        let Some((node, Some(sheet))) = c.node else {
            return Ok(());
        };
        self.cell_target(&part, &c.cell.at, sheet)
            .set_node_attr(node, attr, text)
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: {part}: {e}"))
    }

    /// locate finds the elements of the cells x has in part: none in a part
    /// that broke after them, which is left as it is.
    fn locate(&self, x: &mut RenameIndex, part: &str) -> gostd::Result<()> {
        let d = match self.core.tree(part) {
            Ok(d) => d,
            Err(err) if err.find::<opc::PartError>().is_some() => return Ok(()),
            Err(err) => return Err(wrap_edit(err)),
        };
        let Some(root) = d.root() else { return Ok(()) };
        let mut by_ord: HashMap<i64, Vec<usize>> = HashMap::new();
        for &j in x.by_part.get(part).into_iter().flatten() {
            by_ord.entry(x.cells[j].cell.ord).or_default().push(j);
        }
        let mut ord = 0;
        root.walk(&mut |n| {
            if !is_elem(n, vsdx_vsd::ELEM_CELL) {
                return true;
            }
            ord += 1;
            let Some(js) = by_ord.get(&ord) else {
                return true;
            };
            let mut el = n.parent();
            while is_elem(el, vsdx_vsd::ELEM_ROW) || is_elem(el, vsdx_vsd::ELEM_SECTION) {
                el = el.and_then(|e| e.parent());
            }
            for &j in js {
                x.cells[j].node = Some((n, el));
            }
            true
        });
        Ok(())
    }
}

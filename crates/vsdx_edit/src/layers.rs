use crate::*;
use gostd::strconv::{atoi, itoa};
use gostd::{Result, errorf};
use ooxml_tree::{Kind, Node};
use ooxml_xmlscan::escape_attr;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_vsd as vsd;

/// LayerEdit is one change to a page's Layer section: the row with
/// index IX gets Cells set (an existing row), is removed (Remove), or is
/// added (New, Cells then being the whole row in vsd.LayerCells order).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerEdit {
    pub ix: i64,
    pub cells: Vec<EditCell>,
    pub new: bool,
    pub remove: bool,
}

/// single_elem returns the one element of local name local that nodes
/// must be, or nil.
pub(crate) fn single_elem(nodes: &[Node], local: &str) -> Option<Node> {
    match nodes {
        [n] if n.kind() == Kind::ElementNode && is_elem(*n, local) => Some(*n),
        _ => None,
    }
}

impl Workspace {
    /// SetLayers applies edits, in order, to the Layer section of the page
    /// sheet of page (page0) in pages.xml: an existing row (matched by its
    /// IX) has its cells set (setRowCell: a cell it lacks is added at the
    /// end of the row), or is removed; a new row is appended to the
    /// section, which is created at the end of the page sheet's sections
    /// when the page has none. A section left without rows is removed. It
    /// checks nothing about membership or numbering: the caller refuses a
    /// removal shapes depend on. A missing page or row is an ErrNotFound
    /// error, a page without a page sheet an ErrNoPageSheet one.
    pub fn set_layers(&self, page: &str, edits: &[LayerEdit]) -> Result<()> {
        if edits.is_empty() {
            return Ok(());
        }
        let (part, h, ps) = self.layer_target(page)?;
        let mut sec = find_child(ps, vsd::ELEM_SECTION, vsd::SECTION_LAYER);
        for e in edits {
            if e.new {
                let s = match sec {
                    Some(s) => s,
                    None => self.ensure_section_in(&part, ps, "v:PageSheet", vsd::SECTION_LAYER)?,
                };
                sec = Some(s);
                self.append_row(&part, s, &layer_row_fragment(e.ix, &e.cells))?;
                continue;
            }
            let Some(row) = layer_row(sec, e.ix) else {
                return Err(not_found_at(&format!("{page} layer row {}", e.ix)));
            };
            if e.remove {
                h.remove_node(row).map_err(wrap_edit)?;
                continue;
            }
            for c in &e.cells {
                self.set_row_cell(&part, &h, row, c)?;
            }
        }
        if let Some(sec) = sec
            && child(sec, vsd::ELEM_ROW).is_none()
            && child(sec, vsd::ELEM_CELL).is_none()
        {
            h.remove_node(sec).map_err(wrap_edit)?;
        }
        Ok(())
    }

    /// layerTarget returns the pages part, a handle declaring the page
    /// sheet of page (page0) as the write's target, and the page sheet.
    pub(crate) fn layer_target(
        &self,
        page: &str,
    ) -> Result<(String, Rc<ooxml_edit::Handle>, Node)> {
        let a = vsd::parse(page).map_err(wrap_edit)?;
        if a.kind != vsd::KIND_PAGE || a.in_master || self.pages_part.is_empty() {
            return Err(not_found_at(page));
        }
        let part = self.pages_part.clone();
        let d = self
            .core
            .tree(&part)
            .map_err(|err| unreadable(page, &err.to_string()))?;
        let Some(ps) = d
            .root()
            .and_then(|root| find_page_sheet(root, a.container, a.page_dup))
        else {
            return Err(errorf!(wrap err_no_page_sheet(); "{}: {}", err_no_page_sheet(), page));
        };
        let h = self.core.target(&part, page, &[ps]);
        Ok((part, h, ps))
    }

    /// RenumberLayers gives the Layer rows of the page sheet of page
    /// (page0) new indices: a row whose IX is a key of to gets the value
    /// as its IX, and the rows are then put in the order of their indices,
    /// moving only from the first row out of place (a nil to only puts
    /// them in order). Rows keep their cells and bytes; the caller
    /// rewrites the memberships that name them and refuses what it cannot
    /// rewrite. A page with no Layer section, or a row of the section with
    /// an IX that is not a number, is an ErrNotFound error.
    pub fn renumber_layers(
        &self,
        page: &str,
        to: &std::collections::BTreeMap<i64, i64>,
    ) -> Result<()> {
        let (_, h, ps) = self.layer_target(page)?;
        let Some(sec) = find_child(ps, vsd::ELEM_SECTION, vsd::SECTION_LAYER) else {
            return Err(not_found_at(&format!("{page} layer section")));
        };
        let mut rows: Vec<(Node, i64)> = Vec::new();
        for r in sec.elements_seq() {
            if !is_elem(r, vsd::ELEM_ROW) {
                continue;
            }
            let v = r.attr("IX").unwrap_or_default();
            let Ok(mut ix) = atoi(&v) else {
                return Err(not_found_at(&format!(
                    "{page} layer row IX {}",
                    gostd::fmt::q(&v)
                )));
            };
            if let Some(&nx) = to.get(&ix)
                && nx != ix
            {
                h.set_node_attr(r, "IX", &itoa(nx)).map_err(wrap_edit)?;
                ix = nx;
            }
            rows.push((r, ix));
        }
        let mut sorted = rows.clone();
        sorted.sort_by_key(|r| r.1);
        let from = rows
            .iter()
            .zip(&sorted)
            .take_while(|(a, b)| a.0 == b.0)
            .count();
        for r in &sorted[from..] {
            h.append(sec, r.0).map_err(wrap_edit)?;
        }
        Ok(())
    }
}

/// layerRow returns the Row child of the Layer section sec whose IX is
/// ix, or nil (also when sec is nil).
pub(crate) fn layer_row(sec: impl Into<Option<Node>>, ix: i64) -> Option<Node> {
    let want = itoa(ix);
    sec.into()?
        .elements_seq()
        .find(|r| is_elem(*r, vsd::ELEM_ROW) && r.attr("IX").unwrap_or_default() == want)
}

/// layerRowFragment returns a Layer Row of index ix holding cells, as
/// XML.
pub(crate) fn layer_row_fragment(ix: i64, cells: &[EditCell]) -> Vec<u8> {
    let mut b = format!("<Row IX='{ix}'>");
    for c in cells {
        b.push_str(&prop_cell_fragment(&c.n, &c.v, &c.u));
    }
    b.push_str("</Row>");
    b.into_bytes()
}

impl Workspace {
    /// appendRow parses frag, one Row element, under the section sec of
    /// part and inserts it at the end of the section's rows.
    pub(crate) fn append_row(&self, part: &str, sec: Node, frag: &[u8]) -> Result<()> {
        let nodes = self
            .core
            .parse(sec, frag, &BTreeMap::new())
            .map_err(|err| errorf!(wrap err; "vsdx edit: layer row: {err}"))?;
        let Some(n) = single_elem(&nodes, vsd::ELEM_ROW) else {
            return Err(errorf!(
                "vsdx edit: layer row fragment is not a single Row element"
            ));
        };
        let pos = self
            .core
            .slot_end(
                sec,
                "v:Section",
                &vsdx_ns().name(vsd::ELEM_ROW),
                true,
                None,
                None,
            )
            .map_err(wrap_edit)?;
        self.core.insert(part, pos, n, &[]).map_err(wrap_edit)
    }

    /// ensureSectionIn returns the Section named name of the sheet element
    /// el (schema type typ, v:PageSheet), creating an empty one at the end
    /// of el's sections when it has none.
    pub(crate) fn ensure_section_in(
        &self,
        part: &str,
        el: Node,
        typ: &str,
        name: &str,
    ) -> Result<Node> {
        if let Some(s) = find_child(el, vsd::ELEM_SECTION, name) {
            return Ok(s);
        }
        let frag = format!("<Section N='{}'/>", escape_attr(name, b'\''));
        let nodes = self
            .core
            .parse(el, frag.as_bytes(), &BTreeMap::new())
            .map_err(|err| errorf!(wrap err; "vsdx edit: {name} section: {err}"))?;
        let Some(n) = single_elem(&nodes, vsd::ELEM_SECTION) else {
            return Err(errorf!(
                "vsdx edit: section fragment is not a single Section element"
            ));
        };
        let pos = self
            .core
            .slot_end(
                el,
                typ,
                &vsdx_ns().name(vsd::ELEM_SECTION),
                true,
                None,
                None,
            )
            .map_err(wrap_edit)?;
        self.core.insert(part, pos, n, &[]).map_err(wrap_edit)?;
        Ok(n)
    }
}

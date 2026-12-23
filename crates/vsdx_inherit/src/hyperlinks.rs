use crate::*;
use std::collections::HashSet;

/// Hyperlink is one effective Hyperlink row of a shape in read's form
/// (docs/contract.md §8): the row name (Row_<n> by place for a row stored
/// without one), the six text cells as stored
/// ("" when no sheet on the chain stores the cell), the three boolean
/// cells (false when absent), where the row is stored, and the cells
/// whose stored value is not a boolean (Bad), which read leaves out
/// and names in omitted. Read shows it and object.set compares a plan's
/// hyperlinks with it, so both use this one decoding.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hyperlink {
    pub name: String,
    pub description: String,
    pub address: String,
    pub sub_address: String,
    pub extra_info: String,
    pub frame: String,
    pub sort_key: String,
    pub new_window: bool,
    pub default: bool,
    pub invisible: bool,
    pub origin: Origin,
    pub bad: Vec<String>,
}

impl Resolver {
    /// Hyperlinks returns the effective Hyperlink rows of s in Rows order
    /// (the master's rows, then the shape's own), each cell resolved
    /// through Cell (the shape's own, else its master's). A row with neither
    /// a name nor an index overrides none: its cells are those of its sheet.
    pub fn hyperlinks(&self, s: Option<&Shape>) -> Vec<Hyperlink> {
        let mut out = Vec::new();
        let mut rows = Vec::new();
        for row in self.rows(s, vsdx_vsd::SECTION_HYPERLINK) {
            if row.key.row_ix >= -1 {
                rows.push((row, None));
                continue;
            }
            let master = self.master_shape(s).and_then(|m| m.own_sheet());
            let own = s.and_then(|s| s.own_sheet());
            for (sheet, origin) in [(master, MASTER), (own, LOCAL)] {
                if let Some(sheet) = sheet.filter(|sheet| sheet.unnamed_row(&row.key)) {
                    let key = row.key.clone();
                    rows.push((Row { key, origin }, Some(sheet)));
                }
            }
        }
        for (row, sheet) in rows {
            let cell = |name: &'static str| {
                let key = row.key.with_cell(name);
                match &sheet {
                    Some(sheet) => sheet.cell(&key).map(|c| c.v),
                    None => self.cell(s, &key).map(|(c, _)| c.v),
                }
            };
            let text = |name: &'static str| cell(name).unwrap_or_default().into_owned();
            let mut bad = Vec::new();
            let mut flag = |name: &'static str| {
                let Some(v) = cell(name) else { return false };
                vsdx_vsd::bool(&v).unwrap_or_else(|| {
                    bad.push(name.to_string());
                    false
                })
            };
            let new_window = flag(vsdx_vsd::CELL_LINK_NEW_WINDOW);
            let default = flag(vsdx_vsd::CELL_LINK_DEFAULT);
            let invisible = flag(vsdx_vsd::CELL_LINK_INVISIBLE);
            out.push(Hyperlink {
                name: row.key.row.to_string(),
                description: text(vsdx_vsd::CELL_LINK_DESCRIPTION),
                address: text(vsdx_vsd::CELL_LINK_ADDRESS),
                sub_address: text(vsdx_vsd::CELL_LINK_SUB_ADDRESS),
                extra_info: text(vsdx_vsd::CELL_LINK_EXTRA_INFO),
                frame: text(vsdx_vsd::CELL_LINK_FRAME),
                sort_key: text(vsdx_vsd::CELL_LINK_SORT_KEY),
                new_window,
                default,
                invisible,
                origin: row.origin,
                bad,
            });
        }
        name_links(&mut out);
        out
    }
}

/// name_links gives each link stored without a name the name Row_<n>: n is
/// its place in the list, or the next number no other link has.
fn name_links(links: &mut [Hyperlink]) {
    if links.iter().all(|l| !l.name.is_empty()) {
        return;
    }
    let stored: HashSet<String> = links.iter().map(|l| l.name.clone()).collect();
    let mut n = 0;
    for (i, link) in links.iter_mut().enumerate() {
        if !link.name.is_empty() {
            continue;
        }
        n = (n + 1).max(i + 1);
        while stored.contains(&format!("Row_{n}")) {
            n += 1;
        }
        link.name = format!("Row_{n}");
    }
}

/// hidden_hyperlinks counts the Hyperlink rows sheet stores that
/// Resolver::hyperlinks does not list: those that repeat a name or an index,
/// and those of a section whose own index is not one. A deleted row is none.
pub fn hidden_hyperlinks(sheet: &vsdx_sheet::Sheet) -> usize {
    let Some(node) = sheet.node else { return 0 };
    let named = |n: &ooxml_tree::Node| n.attr("N").as_deref() == Some(vsdx_vsd::SECTION_HYPERLINK);
    let deleted = |n: &ooxml_tree::Node| n.attr("Del").as_deref() == Some("1");
    let stored = node
        .elements_seq()
        .filter(|n| n.local() == vsdx_vsd::ELEM_SECTION && named(n) && !deleted(n))
        .flat_map(|section| section.elements_seq())
        .filter(|n| n.local() == vsdx_vsd::ELEM_ROW && !deleted(n))
        .count();
    let rows = sheet.rows(vsdx_vsd::SECTION_HYPERLINK);
    stored.saturating_sub(rows.iter().filter(|k| !sheet.deleted(k)).count())
}

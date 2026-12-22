use crate::*;
use gostd::strconv;
use ooxml_tree::{Kind, Node};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use vsdx_vsd::{ELEM_CELL, ELEM_ROW, ELEM_SECTION};

/// Cell is one stored Cell: its attributes as written (decoded) and
/// its node. HasV and HasF tell an absent attribute from an empty one.
///
/// (Go: `Cell`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SheetCell {
    pub n: String,
    pub v: String,
    pub u: String,
    pub f: String,
    pub e: String,
    pub has_v: bool,
    pub has_f: bool,
    pub node: Option<Node>,
}

impl SheetCell {
    /// Inherited reports whether the cell's formula is inherited (F="Inh").
    pub fn inherited(&self) -> bool {
        self.has_f && self.f == vsdx_vsd::FORMULA_INHERITED
    }
}

/// cellEntry is one stored cell and the key it is stored under, in
/// document order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct CellEntry {
    pub(crate) key: Key,
    pub(crate) cell: SheetCell,
}

/// mapThreshold is the number of cells or rows above which a sheet
/// builds a lookup map for them; at or below it Cell scans the entries
/// and row listing scans the rows of the section.
pub(crate) const MAP_THRESHOLD: usize = 48;

/// rowGroup is the row keys of one section name, in stored order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RowGroup {
    pub(crate) section: String,
    pub(crate) keys: Vec<Key>,
}

/// Sheet is the index of one sheet element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    pub node: Option<Node>,
    pub(crate) entries: Vec<CellEntry>,
    /// each key's index in entries, built only when the sheet holds more than mapThreshold cells
    pub(crate) cells: Option<HashMap<Key, usize>>,
    /// sections and rows with Del="1", keyed with Cell ""
    pub(crate) deleted: HashSet<Key>,
    pub(crate) rows: Vec<RowGroup>,
}

/// Index walks the direct children of el (a Shape, PageSheet or
/// StyleSheet) and their Sections and Rows, and returns its sheet. A
/// Section or Row without the attributes its key needs, and a repeated
/// key (the first one wins), are skipped and reported in skipped, which
/// the caller turns into notes. The cells are kept in a slice in
/// document order, sized from one count of the element's Cell and
/// Section/Row children; a lookup map is built only when that count
/// holds more than mapThreshold cells, and below that Cell scans the
/// slice. Chunk H1, MF5.
pub fn index(el: impl Into<Option<Node>>) -> (Rc<Sheet>, Vec<String>) {
    let mut skipped = Vec::new();
    let mut s = Sheet { node: el.into(), ..Default::default() };
    let Some(el) = s.node else {
        return (Rc::new(s), skipped);
    };
    let (cells, rows) = count_sheet(el);
    s.entries.reserve_exact(cells);
    if cells > MAP_THRESHOLD {
        s.cells = Some(HashMap::with_capacity(cells));
    }
    // Row keys already listed, built only for more than mapThreshold rows.
    let mut seen = (rows > MAP_THRESHOLD).then(|| HashSet::with_capacity(rows));
    for child in el.elements_seq() {
        match child.local() {
            ELEM_CELL => match read_cell(child) {
                Some(cell) => {
                    let key = shape_cell(&cell.n);
                    s.add_cell(cell, key, &mut skipped);
                }
                None => skipped.push("cell without N".to_string()),
            },
            ELEM_SECTION => s.index_section(child, &mut seen, &mut skipped),
            _ => {}
        }
    }
    (Rc::new(s), skipped)
}

impl Sheet {
    /// indexSection indexes one Section element of s and returns the updated
    /// skipped list. A Section without a name, or with an IX that is not a
    /// non-negative integer, is skipped with its contents.
    fn index_section(&mut self, section: Node, seen: &mut Option<HashSet<Key>>, skipped: &mut Vec<String>) {
        let Some(name) = section.attr("N").filter(|n| !n.is_empty()) else {
            skipped.push("section without N".to_string());
            return;
        };
        let mut sec_ix = -1;
        if let Some(v) = section.attr("IX") {
            let Some(ix) = parse_ix(&v) else {
                skipped.push(format!("section {name}: bad IX {v}"));
                return;
            };
            sec_ix = ix;
        }
        if section.attr("Del").is_some_and(|v| v == "1") {
            self.deleted.insert(indexed_row_cell(&name, sec_ix, -1, ""));
        }
        for child in section.elements_seq() {
            match child.local() {
                ELEM_CELL => match read_cell(child) {
                    Some(cell) => {
                        let key = indexed_row_cell(&name, sec_ix, -1, &cell.n);
                        self.add_cell(cell, key, skipped);
                    }
                    None => skipped.push(format!("cell without N in section {name}")),
                },
                ELEM_ROW => self.index_row(child, &name, sec_ix, seen, skipped),
                _ => {}
            }
        }
    }

    /// indexRow indexes one Row element of the section named section with
    /// section index secIX, and returns the updated skipped list. A Row with
    /// neither a name nor an index is skipped with its cells.
    fn index_row(
        &mut self,
        row: Node,
        section: &str,
        sec_ix: i64,
        seen: &mut Option<HashSet<Key>>,
        skipped: &mut Vec<String>,
    ) {
        let Some((row_name, row_ix)) = row_identity(row) else {
            skipped.push(format!("row without N or IX in section {section}"));
            return;
        };
        let row_key =
            Key { section: section.to_string(), section_ix: sec_ix, row: row_name, row_ix, cell: String::new() };
        if row.attr("Del").is_some_and(|v| v == "1") {
            self.deleted.insert(row_key.clone());
        }
        self.add_row(section, &row_key, seen);
        for child in row.elements_seq() {
            if child.local() != ELEM_CELL {
                continue;
            }
            match read_cell(child) {
                Some(cell) => {
                    let key = row_key.with_cell(&cell.n);
                    self.add_cell(cell, key, skipped);
                }
                None => skipped.push(format!("cell without N in section {section}")),
            }
        }
    }

    /// addCell inserts cell at key into s, keeping the first cell stored at
    /// a key and reporting a repeated key in skipped.
    fn add_cell(&mut self, cell: SheetCell, key: Key, skipped: &mut Vec<String>) {
        if self.position(&key).is_some() {
            let Key { section, section_ix, row, row_ix, cell } = key;
            skipped.push(format!("duplicate cell {section}/{section_ix}/{row}/{row_ix}/{cell}"));
            return;
        }
        if let Some(cells) = &mut self.cells {
            cells.insert(key.clone(), self.entries.len());
        }
        self.entries.push(CellEntry { key, cell });
    }

    /// position returns the index in entries of the cell stored at k.
    fn position(&self, k: &Key) -> Option<usize> {
        match &self.cells {
            Some(cells) => cells.get(k).copied(),
            None => self.entries.iter().position(|e| e.key == *k),
        }
    }

    /// addRow records rowKey under section in s, unless that row is
    /// already listed in it.
    fn add_row(&mut self, section: &str, row_key: &Key, seen: &mut Option<HashSet<Key>>) {
        if let Some(seen) = seen
            && !seen.insert(row_key.clone())
        {
            return;
        }
        match self.rows.iter_mut().find(|g| g.section == section) {
            Some(group) => {
                if seen.is_some() || !group.keys.contains(row_key) {
                    group.keys.push(row_key.clone());
                }
            }
            None => self.rows.push(RowGroup { section: section.to_string(), keys: vec![row_key.clone()] }),
        }
    }
}

/// countSheet counts the Cell elements at the shape, section and row
/// level of el and the Row elements at the section level: upper bounds
/// on the cells and the rows Index holds (it counts repeated and
/// skipped ones too). It sizes the entries slice, the lookup map and
/// the row duplicate map once, in one walk of the element's own
/// children.
pub(crate) fn count_sheet(el: Node) -> (usize, usize) {
    let elements = |n: Node| {
        std::iter::successors(n.first_child(), |c| c.next_sibling()).filter(|c| c.kind() == Kind::ElementNode)
    };
    let (mut cells, mut rows) = (0, 0);
    for child in elements(el) {
        match child.local() {
            ELEM_CELL => cells += 1,
            ELEM_SECTION => {
                for sub in elements(child) {
                    match sub.local() {
                        ELEM_CELL => cells += 1,
                        ELEM_ROW => {
                            rows += 1;
                            cells += elements(sub).filter(|c| c.local() == ELEM_CELL).count();
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    (cells, rows)
}

/// readCell returns the cell stored by node and whether it has a name. An
/// absent V or F leaves the corresponding Has flag clear, so an empty
/// stored value stays distinct from an absent one.
pub(crate) fn read_cell(node: Node) -> Option<SheetCell> {
    let n = node.attr("N").filter(|n| !n.is_empty())?;
    let v = node.attr("V");
    let f = node.attr("F");
    Some(SheetCell {
        n: n.into_owned(),
        has_v: v.is_some(),
        has_f: f.is_some(),
        v: v.unwrap_or_default().into_owned(),
        u: node.attr("U").unwrap_or_default().into_owned(),
        f: f.unwrap_or_default().into_owned(),
        e: node.attr("E").unwrap_or_default().into_owned(),
        node: Some(node),
    })
}

/// rowIdentity returns the name and index of a Row element: a named row
/// has its name and index -1, an indexed row has an empty name and its
/// index. It reports false when the row has neither a non-empty name nor
/// a usable index.
pub(crate) fn row_identity(row: Node) -> Option<(String, i64)> {
    if let Some(n) = row.attr("N").filter(|n| !n.is_empty()) {
        return Some((n.into_owned(), -1));
    }
    Some((String::new(), parse_ix(&row.attr("IX")?)?))
}

/// parseIX parses an IX attribute value, reporting false for anything
/// that is not a non-negative decimal integer.
pub(crate) fn parse_ix(v: &str) -> Option<i64> {
    strconv::atoi(v).ok().filter(|&ix| ix >= 0)
}

impl Sheet {
    /// Cell returns the stored cell at k.
    pub fn cell(&self, k: &Key) -> Option<SheetCell> {
        self.position(k).map(|i| self.entries[i].cell.clone())
    }

    /// Deleted reports whether the section or row of k is stored with
    /// Del="1" here, which blocks inheritance of it (format notes section 2).
    /// A section deletion is keyed with RowIX -1, so it never collides with
    /// row zero.
    pub fn deleted(&self, k: &Key) -> bool {
        !self.deleted.is_empty()
            && (self.deleted.contains(&indexed_row_cell(&k.section, k.section_ix, -1, ""))
                || self.deleted.contains(&k.with_cell("")))
    }

    /// Rows returns the row keys (Cell "") of every section of that name in
    /// stored order, so Geometry rows of different section IX are mixed; each
    /// key carries its SectionIX.
    pub fn rows(&self, section: &str) -> Vec<Key> {
        self.rows.iter().find(|g| g.section == section).map(|g| g.keys.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "sheet_test.rs"]
mod tests;

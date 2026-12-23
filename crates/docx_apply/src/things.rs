use crate::*;
use docx_read::Object;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Things are what a document has besides paragraphs that has an address or
/// is a setting of its own, as read shows it, with the place of each: what a
/// result's changed and deleted lists are made from.
#[derive(Clone, Debug, Default)]
pub struct Things {
    /// read is docx_read::units.
    pub(crate) read: Object,
    /// places are the places of the addresses in document order: a section
    /// before its paragraphs, a table before its cells', the headers,
    /// footers and notes after the body.
    pub(crate) places: HashMap<String, usize>,
    /// grids are the body's tables, in document order: table:N is N - 1.
    pub(crate) grids: Vec<Grid>,
}

/// Grid is where a table's paragraphs are.
#[derive(Clone, Debug, Default)]
pub(crate) struct Grid {
    pub(crate) rows: Vec<Vec<Cell>>,
    /// The number of its grid columns.
    pub(crate) columns: usize,
    /// inside is the table and row this one is in.
    pub(crate) inside: Option<(usize, usize)>,
}

/// Cell is a cell of a grid: its first grid column, how many it covers and
/// the addresses of its paragraphs, those of a table in it left out.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cell {
    column: usize,
    span: usize,
    paragraphs: Vec<String>,
}

/// Counter gives addresses their places.
#[derive(Default)]
struct Counter(HashMap<String, usize>);

impl Counter {
    /// place gives id the next place, if it has none.
    fn place(&mut self, id: String) {
        let next = self.0.len();
        self.0.entry(id).or_insert(next);
    }
}

/// things reads the things of d.
pub fn things(d: &Rc<docx_model::Document>) -> Things {
    let read = docx_read::units(d);
    let index = d.para_ids();
    let tables = docx_view::tables(&d.xml);
    let numbers: HashMap<Node, usize> = tables.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let mut grids: Vec<Grid> = tables.iter().map(|t| grid(*t)).collect();
    // The cell each w:tc of a table is.
    let mut cells = HashMap::new();
    for (i, t) in tables.iter().enumerate() {
        for (r, row) in docx_view::children_w(*t, "tr").into_iter().enumerate() {
            for (c, cell) in docx_view::children_w(row, "tc").into_iter().enumerate() {
                cells.insert(cell, (i, r, c));
            }
        }
    }
    let around = |n: Node| {
        std::iter::successors(n.parent(), |n| n.parent()).find_map(|n| cells.get(&n).copied())
    };
    let mut sections = section_starts(&read).into_iter().peekable();
    let mut places = Counter::default();
    let mut seen = 0;
    let body = d.xml.body();
    for n in body.map_or_else(Vec::new, |b| {
        docx_model::descendants(b, &mut |n| {
            docx_model::is_w(n, "p") || docx_model::is_w(n, "tbl")
        })
    }) {
        while let Some((_, id)) = sections.next_if(|(start, _)| *start <= seen) {
            places.place(id);
        }
        if let Some(&i) = numbers.get(&n) {
            grids[i].inside = around(n).map(|(t, r, _)| (t, r));
            places.place(format!("table:{}", i + 1));
            continue;
        }
        seen += 1;
        if let Some(id) = index.ids.get(&n) {
            places.place(id.id.clone());
            if let Some((t, r, c)) = around(n) {
                grids[t].rows[r][c].paragraphs.push(id.id.clone());
            }
        }
    }
    sections.for_each(|(_, id)| places.place(id));
    for p in docx_view::story_paragraphs(d) {
        places.place(p.id);
    }
    Things {
        read,
        places: places.0,
        grids,
    }
}

/// section_starts are the sections' addresses, each with how many of the
/// body's paragraphs are before it.
fn section_starts(read: &Object) -> Vec<(i64, String)> {
    let start = |o: &Object| int(o, "paragraph_start").unwrap_or(0);
    let sections = entries(read, "sections").iter().filter_map(object);
    sections
        .filter_map(|o| Some((start(o), address(o)?)))
        .collect()
}

/// grid is the grid of table t, without its paragraphs.
fn grid(t: Node) -> Grid {
    let mut out = Grid::default();
    for row in docx_view::children_w(t, "tr") {
        let mut column = docx_view::grid_before(row) as usize;
        let mut cells = Vec::new();
        for cell in docx_view::children_w(row, "tc") {
            let span = docx_model::child_w(cell, "tcPr")
                .and_then(|pr| docx_model::child_w(pr, "gridSpan"))
                .and_then(|n| docx_model::parse_u32(&docx_model::attr_or(n, "val")))
                .map_or(1, |n| (n as usize).clamp(1, 1 << 16));
            cells.push(Cell {
                column,
                span,
                paragraphs: Vec::new(),
            });
            column += span;
        }
        out.columns = out.columns.max(column);
        out.rows.push(cells);
    }
    out
}

impl Grid {
    /// paragraphs are the addresses of the table's own paragraphs.
    fn paragraphs(&self) -> impl Iterator<Item = &String> {
        self.rows.iter().flatten().flat_map(|c| &c.paragraphs)
    }

    /// removed_columns are the grid columns, from 1, whose cells in the rows
    /// that stayed all went with their paragraphs, gone, where the table now
    /// has fewer columns.
    fn removed_columns(&self, now: &Grid, went: &HashSet<usize>, gone: &Gone) -> Vec<usize> {
        if now.columns >= self.columns {
            return Vec::new();
        }
        let stayed = |r: &usize| !went.contains(r);
        let mut left = vec![0usize; self.columns];
        for r in (0..self.rows.len()).filter(stayed) {
            for c in &self.rows[r] {
                match (c.span, gone.all(&c.paragraphs)) {
                    (1, true) => left[c.column] += 1,
                    (1, false) => left[c.column] = usize::MAX / 2,
                    _ => {}
                }
            }
        }
        let went = left.iter().enumerate();
        went.filter(|(_, n)| (1..usize::MAX / 2).contains(*n))
            .map(|(c, _)| c + 1)
            .collect()
    }
}

/// Gone are the addresses of the paragraphs a document lost.
struct Gone<'a>(HashSet<&'a str>);

impl Gone<'_> {
    /// all reports whether paragraphs, at least one, are all gone.
    fn all(&self, paragraphs: &[String]) -> bool {
        !paragraphs.is_empty() && paragraphs.iter().all(|p| self.0.contains(p.as_str()))
    }
}

/// tables_of is the table of before each of now's was, both by index: the
/// one that had a paragraph of its own that it still has.
pub(crate) fn tables_of(before: &Things, now: &Things) -> HashMap<usize, usize> {
    let mut had = HashMap::new();
    for (i, g) in before.grids.iter().enumerate() {
        had.extend(g.paragraphs().map(|p| (p.as_str(), i)));
    }
    let mut out = HashMap::new();
    let mut taken = HashSet::new();
    for (j, g) in now.grids.iter().enumerate() {
        let was = g.paragraphs().filter_map(|p| had.get(p.as_str()));
        if let Some(i) = was.copied().find(|i| !taken.contains(i)) {
            taken.insert(i);
            out.insert(j, i);
        }
    }
    out
}

/// removals are the addresses before had for what is gone: tables, rows and
/// columns, each for all it held, and the other paragraphs of gone. tables is
/// tables_of.
pub(crate) fn removals(
    before: &Things,
    now: &Things,
    tables: &HashMap<usize, usize>,
    gone: &[String],
) -> Vec<String> {
    let set = Gone(gone.iter().map(String::as_str).collect());
    let after: HashMap<usize, usize> = tables.iter().map(|(j, i)| (*i, *j)).collect();
    let mut out = Vec::new();
    let mut held: HashSet<&str> = HashSet::new();
    // The rows that went, and with None the tables, by the table's index.
    let mut went: Vec<Option<HashSet<usize>>> = Vec::with_capacity(before.grids.len());
    for (i, g) in before.grids.iter().enumerate() {
        let inside = g.inside.is_some_and(|(t, r)| {
            // An outer table comes before the ones in it.
            went[t].as_ref().is_none_or(|rows| rows.contains(&r))
        });
        let Some(now) = after.get(&i).map(|j| &now.grids[*j]) else {
            let lost = g.paragraphs().all(|p| set.0.contains(p.as_str()));
            went.push(if lost { None } else { Some(HashSet::new()) });
            if lost {
                held.extend(g.paragraphs().map(String::as_str));
                if !inside {
                    out.push(format!("table:{}", i + 1));
                }
            }
            continue;
        };
        let lost = |row: &Vec<Cell>| {
            row.iter().any(|c| !c.paragraphs.is_empty())
                && row
                    .iter()
                    .all(|c| c.paragraphs.is_empty() || set.all(&c.paragraphs))
        };
        let mut rows = HashSet::new();
        for (r, row) in g.rows.iter().enumerate().filter(|(_, row)| lost(row)) {
            rows.insert(r);
            out.push(format!("table:{}/row:{}", i + 1, r + 1));
            held.extend(row.iter().flat_map(|c| &c.paragraphs).map(String::as_str));
        }
        for c in g.removed_columns(now, &rows, &set) {
            out.push(format!("table:{}/column:{c}", i + 1));
            for (_, row) in g.rows.iter().enumerate().filter(|(r, _)| !rows.contains(r)) {
                let at = row
                    .iter()
                    .filter(|cell| cell.span == 1 && cell.column + 1 == c);
                held.extend(at.flat_map(|cell| &cell.paragraphs).map(String::as_str));
            }
        }
        went.push(Some(rows));
    }
    out.extend(gone.iter().filter(|p| !held.contains(p.as_str())).cloned());
    out
}

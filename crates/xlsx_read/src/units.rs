use crate::*;
use gostd::json::ToJson;
use xlsx_sheet::SheetBox;

/// The unit lists of a cell read, which --limit counts with the cells
/// (ruling B53): each entry is counted once, at the row of its first
/// cell, and listed on every page whose rows it meets.
pub(crate) const LIST_MERGES: usize = 0;

pub(crate) const LIST_HYPERLINKS: usize = 1;

pub(crate) const LIST_VALIDATIONS: usize = 2;

pub(crate) const LIST_COND_FORMATS: usize = 3;

pub(crate) const N_LISTS: usize = 4;

/// listNames are the lists as the truncation note names them.
pub(crate) static LIST_NAMES: [&str; N_LISTS] =
    ["merges", "hyperlinks", "validations", "conditional formats"];

/// unitGeo is one list entry's areas, the first and last rows and the
/// columns they span, and an upper estimate of its encoded size.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct UnitGeo {
    /// boxes is empty for a lone area, which the bounds below are.
    pub(crate) boxes: Vec<SheetBox>,
    pub(crate) first: i64,
    pub(crate) last: i64,
    pub(crate) left: i64,
    pub(crate) right: i64,
    pub(crate) size: i64,
}

/// newUnitGeo returns the geometry of an entry with areas boxes (at
/// least one) and encoded size size.
pub(crate) fn new_unit_geo(boxes: &[SheetBox], size: i64) -> UnitGeo {
    let Some((b, rest)) = boxes.split_first() else {
        return UnitGeo::default();
    };
    let mut g = UnitGeo {
        boxes: Vec::new(),
        first: b.r1,
        last: b.r2,
        left: b.c1,
        right: b.c2,
        size,
    };
    if !rest.is_empty() {
        g.boxes = boxes.to_vec();
    }
    for b in rest {
        (g.first, g.last) = (g.first.min(b.r1), g.last.max(b.r2));
        (g.left, g.right) = (g.left.min(b.c1), g.right.max(b.c2));
    }
    g
}

impl UnitGeo {
    /// meets reports whether one of the entry's areas meets rect.
    pub(crate) fn meets(&self, rect: SheetBox) -> bool {
        if self.boxes.is_empty() {
            return meets(
                &[SheetBox {
                    r1: self.first,
                    c1: self.left,
                    r2: self.last,
                    c2: self.right,
                }],
                rect,
            );
        }
        meets(&self.boxes, rect)
    }
}

/// jsonSize is the encoded size of v through cli.Marshal (cli.Size, which
/// counts without building the output; an estimate of a list entry's
/// share of the output), or a fixed 256 when it does not encode.
pub(crate) fn json_size<T: ToJson + ?Sized>(v: &T) -> i64 {
    cli::size(v).map_or(256, |n| n + 1)
}

/// pageUnits are a read's unit lists over its whole rectangle, before
/// the cut: the entries and, per list, each entry's geometry.
#[derive(Clone, Default)]
pub(crate) struct PageUnits {
    pub(crate) merges: Vec<String>,
    pub(crate) hyperlinks: Vec<HyperlinkEntry>,
    pub(crate) validations: Vec<ValidationEntry>,
    pub(crate) cond_formats: Vec<CondFormatEntry>,
    pub(crate) geo: [Vec<UnitGeo>; N_LISTS],
}

/// rowLoad is what one row adds to a read: its entries (cells and the
/// units that begin in it) and their estimated bytes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RowLoad {
    pub(crate) row: i64,
    pub(crate) n: i64,
    pub(crate) bytes: i64,
}

impl PageUnits {
    /// startLoads returns, in row order, the units that begin in rows from..to
    /// (first row of their areas), summed per row: one pass over the lists
    /// and one sort, never a search per row.
    pub(crate) fn start_loads(&self, from: i64, to: i64) -> Vec<RowLoad> {
        row_loads(
            self.geo
                .iter()
                .flatten()
                .filter(|g| g.first >= from && g.first <= to),
        )
    }

    /// reach returns the last row and the columns spanned by the units that
    /// reach row from or later; ok is false when none does.
    pub(crate) fn reach(&self, from: i64) -> Option<(i64, i64, i64)> {
        reach_of(self.geo.iter().flatten(), from)
    }

    /// keep narrows every list to the entries that meet rect and returns how
    /// many of how many each list kept.
    pub(crate) fn keep(&mut self, rect: SheetBox) -> ([usize; N_LISTS], [usize; N_LISTS]) {
        let (mut kept, mut total) = ([0; N_LISTS], [0; N_LISTS]);
        for (k, geo) in self.geo.iter_mut().enumerate() {
            total[k] = geo.len();
            let mask: Vec<bool> = geo.iter().map(|g| g.meets(rect)).collect();
            match k {
                LIST_MERGES => filter_by(&mut self.merges, &mask),
                LIST_HYPERLINKS => filter_by(&mut self.hyperlinks, &mask),
                LIST_VALIDATIONS => filter_by(&mut self.validations, &mask),
                _ => filter_by(&mut self.cond_formats, &mask),
            }
            filter_by(geo, &mask);
            kept[k] = geo.len();
        }
        (kept, total)
    }
}

/// row_loads returns, in row order, the units geo summed per first row.
pub(crate) fn row_loads<'a>(geo: impl Iterator<Item = &'a UnitGeo>) -> Vec<RowLoad> {
    let mut loads: Vec<RowLoad> = geo
        .map(|g| RowLoad {
            row: g.first,
            n: 1,
            bytes: g.size,
        })
        .collect();
    loads.sort_unstable_by_key(|l| l.row);
    loads.dedup_by(|l, sum| {
        let same = l.row == sum.row;
        if same {
            sum.n += l.n;
            sum.bytes += l.bytes;
        }
        same
    });
    loads
}

/// reach_of is PageUnits::reach of the units geo.
pub(crate) fn reach_of<'a>(
    geo: impl Iterator<Item = &'a UnitGeo>,
    from: i64,
) -> Option<(i64, i64, i64)> {
    geo.filter(|g| g.last >= from)
        .map(|g| (g.last, g.left, g.right))
        .reduce(|(last, left, right), (l, a, b)| (last.max(l), left.min(a), right.max(b)))
}

/// filterBy returns the elements of s whose mask entry is true, in order,
/// reusing s's array.
pub(crate) fn filter_by<T>(s: &mut Vec<T>, mask: &[bool]) {
    let mut keep = mask.iter();
    s.retain(|_| keep.next().copied().unwrap_or_default());
}

/// pageCut is where a read stops when cells and unit list entries count
/// together against the limit and the output budget.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PageCut {
    /// row is the first row not returned (0: not cut); sizeCut says the
    /// output budget cut it, not --limit.
    pub(crate) row: i64,
    pub(crate) size_cut: bool,
    /// overRow is a first row whose entries alone pass --limit (it is
    /// read whole), and overN its entries; 0 when there is none.
    pub(crate) over_row: i64,
    pub(crate) over_n: i64,
}

/// cutRows walks the rows the scan returned (marks, cumulative, in row
/// order) together with the rows units begin in (starts) and returns the
/// first row at which the entries would pass limit (when limit > 0) or
/// the bytes maxBytes, once something was taken: a first row is always
/// taken whole. scanCut is the row the scan itself stopped at (0: none);
/// the cut is never after it.
pub(crate) fn cut_rows(
    marks: &[RowMark],
    starts: &[RowLoad],
    limit: i64,
    max_bytes: i64,
    scan_cut: i64,
    scan_size: bool,
) -> PageCut {
    let mut c = PageCut::default();
    let (mut count, mut bytes) = (0, 0);
    let (mut prev_n, mut prev_b) = (0, 0);
    let mut marks = marks.iter().peekable();
    let mut starts = starts.iter().peekable();
    loop {
        let row = match (marks.peek(), starts.peek()) {
            (None, None) => break,
            (Some(m), None) => m.row as i64,
            (None, Some(s)) => s.row,
            (Some(m), Some(s)) => s.row.min(m.row as i64),
        };
        if scan_cut > 0 && row >= scan_cut {
            break;
        }
        let (mut n, mut b) = (0, 0);
        if let Some(m) = marks.next_if(|m| m.row as i64 == row) {
            (n, b) = (m.count as i64 - prev_n, m.bytes as i64 - prev_b);
            (prev_n, prev_b) = (m.count as i64, m.bytes as i64);
        }
        if let Some(s) = starts.next_if(|s| s.row == row) {
            (n, b) = (n + s.n, b + s.bytes);
        }
        if count > 0 && limit > 0 && count + n > limit {
            c.row = row;
            return c;
        }
        if count > 0 && bytes + b > max_bytes {
            (c.row, c.size_cut) = (row, true);
            return c;
        }
        if count == 0 && limit > 0 && n > limit {
            (c.over_row, c.over_n) = (row, n);
        }
        (count, bytes) = (count + n, bytes + b);
    }
    (c.row, c.size_cut) = (scan_cut, scan_cut > 0 && scan_size);
    c
}

/// listedNote is the part of the truncation note that says how many of
/// each list that was cut a read gave: "9400 of 50000 merges listed", or
/// "" when no list was cut.
pub(crate) fn listed_note(kept: [usize; N_LISTS], total: [usize; N_LISTS]) -> String {
    let parts: Vec<String> = (0..N_LISTS)
        .filter(|&k| kept[k] < total[k])
        .map(|k| format!("{} of {} {}", kept[k], total[k], LIST_NAMES[k]))
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    parts.join(", ") + " listed"
}

impl Book {
    /// units builds the read's unit lists over page, a rectangle of sheet sh
    /// (text its part, ix its Index): the merges that meet it, and the
    /// hyperlinks, validations and conditional formats as their builders
    /// give them, each entry with its geometry.
    pub(crate) fn units(
        &self,
        sh: &SheetInfo,
        text: &str,
        ix: &xlsx_sheet::Index,
        page: SheetBox,
    ) -> PageUnits {
        // Each list and its geometry is sized once, to the entries that meet
        // the page: no regrowth and no list of areas per merge.
        let merges = ix.merges();
        let n = merges.iter().filter(|&&m| merge_box(m).meets(page)).count();
        let mut u = PageUnits {
            merges: Vec::with_capacity(n),
            ..PageUnits::default()
        };
        let mut geo = Vec::with_capacity(n);
        for &m in merges.iter() {
            let b = merge_box(m);
            if !b.meets(page) {
                continue;
            }
            let at = xlsx_model::qualified(&sh.name, m);
            geo.push(new_unit_geo(&[b], at.len() as i64 + 3));
            u.merges.push(at);
        }
        u.geo[LIST_MERGES] = geo;
        let SheetBox { r1, c1, r2, c2 } = page;
        let boxes;
        (u.hyperlinks, boxes) = self.hyperlinks(sh, &ix.hyperlinks(), r1, c1, r2, c2);
        u.geo[LIST_HYPERLINKS] = list_geo(&u.hyperlinks, &boxes);
        let boxes;
        (u.validations, boxes) = self.validations(sh, text, ix, r1, c1, r2, c2);
        u.geo[LIST_VALIDATIONS] = list_geo(&u.validations, &boxes);
        let boxes;
        (u.cond_formats, boxes) = self.cond_formats(sh, text, ix, r1, c1, r2, c2);
        u.geo[LIST_COND_FORMATS] = list_geo(&u.cond_formats, &boxes);
        u
    }
}

/// mergeBox returns the cells merge m covers as a box.
pub(crate) fn merge_box(m: xlsx_formula::Range) -> SheetBox {
    let (r1, c1, r2, c2) = m.bounds();
    SheetBox { r1, c1, r2, c2 }
}

/// list_geo is the geometry of a list's entries, whose areas are boxes.
fn list_geo<T: ToJson>(entries: &[T], boxes: &[Vec<SheetBox>]) -> Vec<UnitGeo> {
    entries
        .iter()
        .zip(boxes)
        .map(|(e, b)| new_unit_geo(b, json_size(e)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// units_of is a list of merges at the rectangles r1, c1, r2, c2.
    fn units_of(areas: &[[i64; 4]]) -> PageUnits {
        let mut u = PageUnits::default();
        for &[r1, c1, r2, c2] in areas {
            u.merges.push(format!("{r1},{c1},{r2},{c2}"));
            u.geo[LIST_MERGES].push(new_unit_geo(&[SheetBox { r1, c1, r2, c2 }], 10));
        }
        u
    }

    /// marks_of is the marks of a scan of rows 1..rows with one cell each.
    fn marks_of(rows: i32) -> Vec<RowMark> {
        (1..=rows)
            .map(|r| RowMark {
                row: r,
                count: r,
                buf: r * 8,
                cells: r,
                bytes: r * 49,
            })
            .collect()
    }

    const NO_BUDGET: i64 = DEFAULT_MAX_OUTPUT;

    #[test]
    fn limit_counts_cells_and_units() {
        // Rows 1..10: a cell and a merge each (20); rows 11..90: a merge
        // each (80); row 91 would pass 100.
        let mut u = units_of(&(1..=300).map(|r| [r, 1, r, 2]).collect::<Vec<_>>());
        let starts = u.start_loads(1, 300);
        assert_eq!(starts.len(), 300);
        let cut = cut_rows(&marks_of(10), &starts, 100, NO_BUDGET, 0, false);
        assert_eq!(
            cut,
            PageCut {
                row: 91,
                ..PageCut::default()
            }
        );
        assert_eq!(u.reach(91), Some((300, 1, 2)));
        let (kept, total) = u.keep(SheetBox {
            r1: 1,
            c1: 1,
            r2: 90,
            c2: 16384,
        });
        assert_eq!(listed_note(kept, total), "90 of 300 merges listed");
        assert_eq!((u.merges.len(), u.merges[89].as_str()), (90, "90,1,90,2"));
        // No limit.
        assert_eq!(
            cut_rows(&marks_of(10), &starts, 0, NO_BUDGET, 0, false),
            PageCut::default()
        );
    }

    #[test]
    fn unit_spanning_the_cut() {
        let u = units_of(&[[5, 1, 8, 1]]);
        // Rows 1..4: 4; row 5: a cell and the merge (6); row 6 passes 6.
        assert_eq!(
            cut_rows(
                &marks_of(10),
                &u.start_loads(1, 1048576),
                6,
                NO_BUDGET,
                0,
                false
            )
            .row,
            6
        );
        assert_eq!(u.reach(6), Some((8, 1, 1)));
        assert_eq!(u.reach(9), None);
        // The next page does not count it again.
        assert!(u.start_loads(6, 10).is_empty());
    }

    #[test]
    fn first_row_past_the_limit() {
        let mut areas = vec![[1, 2, 5, 2]; 300];
        areas.push([3, 1, 3, 1]);
        let starts = units_of(&areas).start_loads(1, 1048576);
        assert_eq!(
            starts,
            [
                RowLoad {
                    row: 1,
                    n: 300,
                    bytes: 3000
                },
                RowLoad {
                    row: 3,
                    n: 1,
                    bytes: 10
                }
            ]
        );
        assert_eq!(
            cut_rows(&marks_of(3), &starts, 100, NO_BUDGET, 0, false),
            PageCut {
                row: 2,
                size_cut: false,
                over_row: 1,
                over_n: 301
            }
        );
    }

    #[test]
    fn budget_and_scan_cuts() {
        let starts = units_of(&[[2, 1, 2, 1], [50, 1, 50, 2]]).start_loads(1, 1048576);
        assert_eq!(
            cut_rows(&marks_of(4), &starts, 0, 120, 0, false),
            PageCut {
                row: 3,
                size_cut: true,
                ..PageCut::default()
            }
        );
        // The cut is never after the scan's.
        assert_eq!(
            cut_rows(&marks_of(4), &starts, 0, NO_BUDGET, 5, true),
            PageCut {
                row: 5,
                size_cut: true,
                ..PageCut::default()
            }
        );
        assert_eq!(
            cut_rows(&marks_of(4), &starts, 5, NO_BUDGET, 5, false),
            PageCut {
                row: 5,
                ..PageCut::default()
            }
        );
        assert_eq!(cut_rows(&[], &[], 1, 1, 0, false), PageCut::default());
    }

    #[test]
    fn several_areas() {
        let boxes = [
            SheetBox {
                r1: 4,
                c1: 4,
                r2: 5,
                c2: 4,
            },
            SheetBox {
                r1: 1,
                c1: 2,
                r2: 1,
                c2: 9,
            },
        ];
        let g = new_unit_geo(&boxes, 7);
        assert_eq!((g.first, g.last, g.left, g.right, g.size), (1, 5, 2, 9, 7));
        // Inside the bounds, but in neither area.
        assert!(!g.meets(SheetBox {
            r1: 2,
            c1: 2,
            r2: 3,
            c2: 9
        }));
        assert!(g.meets(SheetBox {
            r1: 5,
            c1: 1,
            r2: 9,
            c2: 4
        }));
    }
}

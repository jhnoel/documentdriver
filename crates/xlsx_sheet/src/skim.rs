use crate::*;
use ooxml_xmlscan as xmlscan;
use ooxml_xmlscan::{Kind, Token};
use std::rc::Rc;
use xlsx_formula::{MAX_COLS, MAX_ROWS};

impl Scanner<'_, '_> {
    /// skim finishes a SkimAfterBand scan that the tokenizer left at the
    /// first row after the band (s.skimAt): it lexes the rest of sheetData
    /// for the cells that widen the used range, by the rules startRow,
    /// startCell and endCell apply, then tokenizes the root's start tag and
    /// everything after sheetData's end tag for the units, and returns the
    /// index. It is None when a tag in the lexed rows declares a namespace,
    /// which the lexer does not resolve: the caller scans the whole part
    /// again.
    pub(crate) fn skim(self, src: &str) -> std::result::Result<Option<Rc<Index>>, gostd::Error> {
        let (end, again) = self.skim_rows(src)?;
        if again {
            return Ok(None);
        }
        let root = xmlscan::next(src, self.root_at)?;
        let head = sub(src, root.start, root.end);
        let tail = [head, &src[end as usize..]].concat();
        let mut s = self; // which may now borrow from tail
        s.shift = end - head.len() as i64;
        s.frames.clear();
        s.ns = ooxml_tree::ScanStack::default();
        s.skip = 0;
        (s.row_open, s.cell_open, s.into, s.stopped) = (false, false, Collect::CNone, true);
        ooxml_tree::scan_borrowed(&tail, &mut s)?;
        s.finish().map(Some)
    }

    /// skimRows lexes sheetData from s.skimAt to its end tag, adding each
    /// cell that holds a value, an inline string or a formula to the used
    /// range, and returns the offset just past sheetData's end tag. A row or
    /// cell the tokenized pass would skip is skipped (its order, grid and
    /// address rules), as is every element not in the main namespace.
    pub(crate) fn skim_rows(&self, src: &str) -> std::result::Result<(i64, bool), gostd::Error> {
        let mut depth = 0; // elements open inside sheetData
        let (mut row_ok, mut cell_ok, mut cell_has) = (false, false, false);
        let (mut last_row, mut last_col, mut row, mut col) = (self.last_row, 0, 0, 0);
        // No tag here declares a namespace, so the default one stays.
        let default_main = self.ns.lookup("").is_some_and(xlsx_sml::is_main);
        let mut i = self.skim_at;
        loop {
            let t = xmlscan::next(src, i)?;
            i = t.end;
            match t.kind {
                Kind::StartTag | Kind::EmptyTag => {
                    if sub(src, t.start, t.end).contains("xmlns") {
                        return Ok((0, true));
                    }
                    depth += 1;
                    if depth == 1 {
                        row_ok = false;
                        if self.lex_main(src, t, default_main, "row")
                            && let Some(r) = skim_row(src, t, last_row)
                        {
                            (row, row_ok, last_row, last_col) = (r, true, r, 0);
                        }
                    } else if depth == 2 && row_ok {
                        cell_ok = false;
                        if self.lex_main(src, t, default_main, "c")
                            && let Some(c) = skim_cell(src, t, row, last_col)
                        {
                            (col, cell_ok, last_col, cell_has) = (c, true, c, false);
                        }
                    } else if depth == 3
                        && cell_ok
                        && (self.lex_main(src, t, default_main, "v")
                            || self.lex_main(src, t, default_main, "is")
                            || self.lex_main(src, t, default_main, "f"))
                    {
                        cell_has = true;
                    }
                    if t.kind == Kind::EmptyTag {
                        self.skim_close(depth, row_ok, &mut cell_ok, cell_has, row, col);
                        depth -= 1;
                    }
                }
                Kind::EndTag => {
                    if depth == 0 {
                        return Ok((t.end, false));
                    }
                    self.skim_close(depth, row_ok, &mut cell_ok, cell_has, row, col);
                    depth -= 1;
                }
                _ => {}
            }
        }
    }

    /// skimClose ends the element at depth inside sheetData for skimRows: a
    /// cell that held a value, an inline string or a formula widens the
    /// used range, as endCell does.
    pub(crate) fn skim_close(
        &self,
        depth: i64,
        row_ok: bool,
        cell_ok: &mut bool,
        cell_has: bool,
        row: i64,
        col: i64,
    ) {
        if depth == 2 && row_ok && *cell_ok {
            if cell_has {
                self.ix.use_cell(row, col);
            }
            *cell_ok = false;
        }
    }

    /// lexMain reports whether the lexed start tag t is the main-namespace
    /// element local, its prefix resolved in the scope the tokenized pass
    /// left (a tag that declares a namespace never reaches here), or by
    /// default_main when it has none.
    pub(crate) fn lex_main(&self, src: &str, t: Token, default_main: bool, local: &str) -> bool {
        if t.local(src) != local {
            return false;
        }
        match t
            .name(src)
            .strip_suffix(local)
            .and_then(|p| p.strip_suffix(':'))
        {
            None | Some("") => default_main,
            Some(prefix) => self.ns.lookup(prefix).is_some_and(xlsx_sml::is_main),
        }
    }
}

/// skimRow returns the number of the lexed row tag t after the row
/// lastRow, and false when startRow would skip it (r that does not parse
/// or is off the grid, or a number not after lastRow).
pub(crate) fn skim_row(src: &str, t: Token, last_row: i64) -> Option<i64> {
    let mut num = last_row + 1;
    if let Some(a) = xmlscan::find_attr(src, t, "r") {
        num = xlsx_sml::parse_index(&a.value(src)).filter(|r| (1..=MAX_ROWS).contains(r))?;
    }
    (num <= MAX_ROWS && num > last_row).then_some(num)
}

/// skimCell returns the column of the lexed cell tag t in row after
/// column lastCol, and false when startCell would skip it (r that does
/// not parse or names another row, a column off the grid or not after
/// lastCol).
pub(crate) fn skim_cell(src: &str, t: Token, row: i64, last_col: i64) -> Option<i64> {
    let mut col = last_col + 1;
    if let Some(a) = xmlscan::find_attr(src, t, "r") {
        col = xlsx_formula::parse_cell(&a.value(src))
            .filter(|r| r.row == row)?
            .col;
    }
    ((1..=MAX_COLS).contains(&col) && col > last_col).then_some(col)
}

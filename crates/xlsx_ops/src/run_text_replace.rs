use crate::*;
use gostd::strconv;
use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;
use xlsx_edit::{Content, ContentKind};

/// TextReplace is text.replace.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextReplace {
    #[tag(
        json = "at",
        doc = "A range (Budget!A1:D10), a sheet (sheet:Budget) or \"document\", every worksheet."
    )]
    pub at: TextScope,
    #[tag(
        json = "select",
        doc = "Exact text to find: case-sensitive, no normalisation."
    )]
    pub select: String,
    #[tag(json = "with", doc = "The replacement text.")]
    pub with: String,
    #[tag(
        json = "occurrence",
        doc = "1-based: which match, counting every match of every cell in row-major order, the sheets in tab order.",
        default_ = "null"
    )]
    pub occurrence: Option<u32>,
    #[tag(
        json = "all,omitzero",
        doc = "Replace every match. Not with `occurrence`.",
        default_ = "false"
    )]
    pub all: bool,
}

impl Spec for TextReplace {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        TextReplace::run(self, env)
    }
}

/// opTextReplace is text.replace's entry in the operation table.
pub(crate) fn op_text_replace() -> OpDef {
    let op = new_op::<TextReplace>(
        "text.replace",
        "Replaces exact text inside text cells of a range, a whole sheet or the whole workbook. A cell matches when its text contains select; occurrence picks the n-th match in row-major order, all replaces every match. Formulas, numbers and other values are not searched.",
    );
    OpDef {
        rules: text_replace_rules(),
        refuses: vec![
            no("a select no text in at holds")
                .code(cli::CODE_NOT_FOUND)
                .at("select"),
            no("an occurrence past the last match")
                .code(cli::CODE_NOT_FOUND)
                .at("occurrence"),
            no("several matches without occurrence or all")
                .code(cli::CODE_AMBIGUOUS)
                .at("select")
                .detail("none; matches is their number"),
            no("a match in an array formula, a dynamic-array spill or a data table")
                .detail("an array or data table at B2:B5"),
            no("a match in a table's header row").detail("the header of table Sales"),
            no("a match in a cell with rich text (several formats in one cell)").detail("the cell"),
            no("a text over 32,767 UTF-16 units")
                .at("with")
                .detail("the cell"),
        ],
        ..op
    }
}

impl TextReplace {
    /// Run (chunk G4) reads the cells of the scope (Sheet.Each) whose value
    /// is text: shared strings (through the workspace's SST, decoded and
    /// _xHHHH_-unescaped), inline strings and t="str" formula results are
    /// not searched (a formula cell is never a match). Matches are counted
    /// per occurrence of select in a cell's text, cells in row-major order.
    ///
    ///   - Without occurrence or all: one match is replaced; none is
    ///     not_found (path select); more is ambiguous with Matches (path
    ///     select).
    ///   - occurrence n with fewer matches: not_found (path occurrence).
    ///   - A rich-text cell (a shared string with runs <r>, or an inline
    ///     string with runs) that would change is operation_failed (path
    ///     at): its runs cannot be kept.
    ///   - A changed cell is written as an inline string (Sheet.RenderCell
    ///     with its s kept); the shared strings are never changed (decision
    ///     11).
    ///   - A cell in a table's header row that would change is
    ///     operation_failed (decision 13).
    ///   - A cell whose text would be longer than model.MaxText is
    ///     operation_failed (path with), known from the lengths before the
    ///     text is built.
    ///   - Changed: each changed cell, as a one-cell range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let at = |e| from_edit(e, "at");
        let area = &self.at.range_address;
        if self.select.is_empty() || self.occurrence.is_some_and(|n| n == 0 || self.all) {
            return Err(refuse(
                cli::CODE_INVALID_OPERATION,
                "select",
                "invalid text selection",
            )
            .into());
        }
        let names = if self.at.document {
            (env.ws.sheets().into_iter())
                .filter(|r| r.kind == xlsx_edit::SheetKind::KindWorksheet)
                .map(|r| r.name)
                .collect()
        } else {
            vec![area.sheet.clone()]
        };
        // The cells with a match, by sheet.
        let mut found = Vec::new();
        let mut sst = None;
        let mut matches = 0;
        // The matches of a shared string, by index.
        let mut counts = HashMap::new();
        for name in names {
            let s = env.sheet(&name, "at")?;
            let mut candidates = Vec::new();
            let unreadable = |row, col, detail: String| {
                gostd::Error::of(xlsx_edit::Unreadable {
                    target: xlsx_model::cell(&s.name(), row, col),
                    detail,
                })
            };
            s.each(area.r1, area.c1, area.r2, area.c2, &mut |c| {
                let raw = &c.raw;
                if raw.f.present {
                    return Ok(());
                }
                let select = self.select.as_str();
                let (text, count) = match raw.t.as_str() {
                    "inlineStr" if raw.has_is => {
                        let text = xlsx_sml::unescape_x(&raw.is).into_owned();
                        let count = text.matches(select).count();
                        (TextOf::Inline(text, raw.rich), count)
                    }
                    "s" if raw.has_v => {
                        let index = strconv::atoi(&raw.v).ok().filter(|i| *i >= 0);
                        let index = index.ok_or_else(|| {
                            unreadable(c.row, c.col, "invalid shared string index".into())
                        })?;
                        if sst.is_none() {
                            sst = env.ws.sst()?;
                        }
                        let table = sst.as_ref().ok_or_else(|| {
                            unreadable(c.row, c.col, "shared strings are missing".into())
                        })?;
                        let count = match counts.entry(index) {
                            Entry::Occupied(n) => *n.get(),
                            Entry::Vacant(n) => {
                                let text = table
                                    .text(index)
                                    .map_err(|e| unreadable(c.row, c.col, e.to_string()))?;
                                *n.insert(text.matches(select).count())
                            }
                        };
                        (TextOf::Shared(index), count)
                    }
                    _ => return Ok(()),
                };
                if count > 0 {
                    let style = raw.sok.then_some(raw.s);
                    candidates.push(Candidate {
                        row: c.row,
                        col: c.col,
                        style,
                        text,
                        first: matches,
                        count,
                    });
                    matches += count;
                }
                Ok(())
            })
            .map_err(at)?;
            if candidates.is_empty() {
                env.ws.release(&name);
            } else {
                found.push((name, candidates));
            }
        }
        if self.occurrence.is_some_and(|n| n as usize > matches) {
            return Err(refuse(cli::CODE_NOT_FOUND, "occurrence", "occurrence not found").into());
        }
        if matches == 0 {
            return Err(refuse(cli::CODE_NOT_FOUND, "select", "text not found").into());
        }
        if !self.all && self.occurrence.is_none() && matches > 1 {
            let r = refuse(cli::CODE_AMBIGUOUS, "select", "text selection is ambiguous");
            return Err(Rejection {
                matches: matches as i64,
                ..r
            }
            .into());
        }
        let refused = |msg: &str, detail| {
            Err(Rejection {
                detail,
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into())
        };
        let units = |s: &str| xlsx_model::text_len(s, i64::MAX - 1);
        let (selected, with) = (units(&self.select), units(&self.with));
        let nth = self.occurrence.unwrap_or(1) as usize;
        for (name, candidates) in &found {
            let s = env.sheet(name, "at")?;
            let tables = env.ws.tables(name).map_err(at)?;
            for c in candidates {
                if !self.all && (nth <= c.first || nth > c.first + c.count) {
                    continue;
                }
                let was = match (&c.text, &sst) {
                    (TextOf::Inline(text, _), _) => Cow::Borrowed(text.as_str()),
                    (TextOf::Shared(index), Some(sst)) => Cow::Owned(sst.text(*index).map_err(at)?),
                    (TextOf::Shared(_), None) => continue,
                };
                let n = if self.all { c.count as i64 } else { 1 };
                if self.with != self.select
                    && units(&was) + n * (with - selected) > xlsx_model::MAX_TEXT
                {
                    let cell = xlsx_model::cell(&s.name(), c.row, c.col);
                    return Err(Rejection {
                        detail: format!("over {} UTF-16 units at {cell}", xlsx_model::MAX_TEXT),
                        ..refuse(
                            cli::CODE_OPERATION_FAILED,
                            "with",
                            "the text would be longer than a cell holds",
                        )
                    }
                    .into());
                }
                let text = if self.all {
                    was.replace(&self.select, &self.with)
                } else {
                    let mut found = was.match_indices(self.select.as_str());
                    let Some((pos, found)) = found.nth(nth - c.first - 1) else {
                        continue;
                    };
                    format!("{}{}{}", &was[..pos], self.with, &was[pos + found.len()..])
                };
                if text == was {
                    continue;
                }
                if let Some(a) = s.array_at(c.row, c.col) {
                    return refused(
                        "cannot replace inside an array or data table",
                        format!("an array or data table at {}", a.ref_.string()),
                    );
                }
                for t in tables.iter() {
                    let (r1, ..) = t.ref_.bounds();
                    if t.ref_.contains(c.row, c.col) && c.row - r1 < t.header_rows {
                        return refused(
                            "cannot replace a table header",
                            format!("the header of table {}", t.name),
                        );
                    }
                }
                let rich = match (&c.text, &sst) {
                    (TextOf::Shared(index), Some(sst)) => sst.rich(*index).map_err(at)?,
                    (TextOf::Inline(_, rich), _) => *rich,
                    (TextOf::Shared(_), None) => false,
                };
                if rich {
                    return refused(
                        "cannot replace rich text",
                        format!("rich text at {}", xlsx_model::cell(&s.name(), c.row, c.col)),
                    );
                }
                let Some(style) = c.style else {
                    return Err(gostd::Error::of(xlsx_edit::Unreadable {
                        target: xlsx_model::cell(&s.name(), c.row, c.col),
                        detail: "invalid cell style".into(),
                    }));
                };
                let content = Content {
                    kind: ContentKind::ContentString,
                    text,
                    ..Content::default()
                };
                let x = xlsx_edit::render_cell(&s.prefix(), c.row, c.col, style, &content);
                let x = x.map_err(|e| gostd::errorf!(wrap e; "render replacement: {e}"))?;
                s.set_cell(c.row, c.col, &x).map_err(at)?;
                env.changed_range(&s.name(), c.row, c.col, c.row, c.col);
            }
        }
        Ok(())
    }
}

/// TextOf is where a cell's text is: an inline string's text and whether it
/// has runs, or the index
/// of a shared string, which is decoded again when the cell changes, as one
/// long string can stand in many cells.
enum TextOf {
    Inline(String, bool),
    Shared(i64),
}

/// Candidate is a text cell that holds the selection.
struct Candidate {
    row: i64,
    col: i64,
    /// The cell's s, None when it does not parse.
    style: Option<i64>,
    text: TextOf,
    /// The matches of the cells before it, and its own.
    first: usize,
    count: usize,
}

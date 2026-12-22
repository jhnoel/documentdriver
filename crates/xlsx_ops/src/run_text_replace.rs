use crate::*;
use gostd::strconv;
use ooxml_tree::ScanNode;
use std::rc::Rc;
use xlsx_edit::{Content, ContentKind};

/// TextReplace is text.replace.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextReplace {
    #[tag(
        json = "at",
        doc = "A range (Budget!A1:D10) or a sheet (sheet:Budget)."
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
        doc = "1-based: which match, counting every match of every cell in row-major order.",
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
        "Replaces exact text inside text cells of a range or a whole sheet. A cell matches when its text contains select; occurrence picks the n-th match in row-major order, all replaces every match. Formulas, numbers and other values are not searched.",
    );
    OpDef {
        rules: text_replace_rules(),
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
    ///   - Changed: each changed cell, as a one-cell range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let at = |e| from_edit(e, "at");
        let area = &self.at.range_address;
        let s = env.sheet(&area.sheet, "at")?;
        if self.select.is_empty() || self.occurrence.is_some_and(|n| n == 0 || self.all) {
            return Err(refuse(
                cli::CODE_INVALID_OPERATION,
                "select",
                "invalid text selection",
            )
            .into());
        }
        let unreadable = |row, col, detail: String| {
            gostd::Error::of(xlsx_edit::Unreadable {
                target: xlsx_model::cell(&s.name(), row, col),
                detail,
            })
        };
        let mut candidates = Vec::new();
        let mut sst = None;
        let mut matches = 0;
        s.each(area.r1, area.c1, area.r2, area.c2, &mut |c| {
            let raw = &c.raw;
            if raw.f.present {
                return Ok(());
            }
            let (text, shared) = match raw.t.as_str() {
                "inlineStr" if raw.has_is => (xlsx_sml::unescape_x(&raw.is).into_owned(), None),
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
                    (
                        table
                            .text(index)
                            .map_err(|e| unreadable(c.row, c.col, e.to_string()))?,
                        Some(index),
                    )
                }
                _ => return Ok(()),
            };
            let count = text.matches(self.select.as_str()).count();
            if count > 0 {
                let style = raw.sok.then_some(raw.s);
                candidates.push(Candidate {
                    row: c.row,
                    col: c.col,
                    style,
                    text,
                    first: matches,
                    count,
                    shared,
                });
                matches += count;
            }
            Ok(())
        })
        .map_err(at)?;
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
        let tables = env.ws.tables(&s.name()).map_err(at)?;
        let anchors = s.index().map(|ix| ix.anchors()).unwrap_or_default();
        let refused = |msg: &str, detail| {
            Err(Rejection {
                detail,
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into())
        };
        let mut changes = Vec::new();
        for c in &candidates {
            let text = if self.all {
                c.text.replace(&self.select, &self.with)
            } else {
                let n = self.occurrence.unwrap_or(1) as usize;
                if n <= c.first || n > c.first + c.count {
                    continue;
                }
                let Some((pos, found)) = c
                    .text
                    .match_indices(self.select.as_str())
                    .nth(n - c.first - 1)
                else {
                    continue;
                };
                format!(
                    "{}{}{}",
                    &c.text[..pos],
                    self.with,
                    &c.text[pos + found.len()..]
                )
            };
            if text == c.text {
                continue;
            }
            if xlsx_model::text_len(&text, xlsx_model::MAX_TEXT) > xlsx_model::MAX_TEXT {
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
            for a in anchors.iter() {
                let (r1, c1, r2, c2) = a.ref_.bounds();
                if (r1 != r2 || c1 != c2) && a.ref_.contains(c.row, c.col) {
                    return refused(
                        "cannot replace inside an array or data table",
                        format!("an array or data table at {}", a.ref_.string()),
                    );
                }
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
            let rich = match (c.shared, &sst) {
                (Some(index), Some(sst)) => sst.rich(index).map_err(at)?,
                _ => {
                    // The cell is scanned inside a wrapper carrying the
                    // worksheet root's declarations, so that a prefixed main
                    // namespace (x:c) resolves.
                    let cell = s.cell(c.row, c.col).map_err(at)?;
                    let mut v = InlineRuns {
                        prefix: s.prefix().to_string(),
                        ..InlineRuns::default()
                    };
                    let src = format!("<w{}>{}</w>", s.root_declarations(), cell.xml);
                    ooxml_tree::scan_borrowed(&src, &mut v).map_err(at)?;
                    v.rich
                }
            };
            if rich {
                return refused(
                    "cannot replace rich text",
                    format!("rich text at {}", xlsx_model::cell(&s.name(), c.row, c.col)),
                );
            }
            let Some(style) = c.style else {
                return Err(unreadable(c.row, c.col, "invalid cell style".into()));
            };
            let content = Content {
                kind: ContentKind::ContentString,
                text,
                ..Content::default()
            };
            let x = xlsx_edit::render_cell(&s.prefix(), c.row, c.col, style, &content);
            changes.push((
                c.row,
                c.col,
                x.map_err(|e| gostd::errorf!(wrap e; "render replacement: {e}"))?,
            ));
        }
        for (row, col, xml) in changes {
            s.set_cell(row, col, &xml).map_err(at)?;
            env.changed_range(&s.name(), row, col, row, col);
        }
        Ok(())
    }
}

/// Candidate is a text cell that holds the selection.
struct Candidate {
    row: i64,
    col: i64,
    /// The cell's s, None when it does not parse.
    style: Option<i64>,
    text: String,
    /// The matches of the cells before it, and its own.
    first: usize,
    count: usize,
    /// The index of its shared string, None for an inline string.
    shared: Option<i64>,
}

/// inlineRuns detects direct run children of the inline string without
/// building a tree. It scans a cell inside a wrapper element (depth 1), so
/// the cell is at depth 2 and its inline string at depth 3.
#[derive(Default)]
struct InlineRuns {
    prefix: String,
    depth: i64,
    is_depth: i64,
    rich: bool,
}

impl<'n> ooxml_tree::ScanVisitor<'n> for InlineRuns {
    /// Start tracks nesting and marks rich inline strings with direct run children.
    fn start(&mut self, n: ScanNode<'n>) -> std::result::Result<(), gostd::Error> {
        self.depth += 1;
        let local = n.name().strip_prefix(self.prefix.as_str());
        if self.depth == 3 && local == Some("is") {
            self.is_depth = self.depth;
        }
        if self.is_depth > 0 && self.depth == self.is_depth + 1 && local == Some("r") {
            self.rich = true;
        }
        Ok(())
    }

    /// End unwinds nesting and clears the inline-string depth when its element closes.
    fn end(&mut self, _: ScanNode<'n>) -> std::result::Result<(), gostd::Error> {
        if self.depth == self.is_depth {
            self.is_depth = 0;
        }
        self.depth -= 1;
        Ok(())
    }

    /// Leaf does nothing, as inlineRuns only tracks element nesting.
    fn leaf(&mut self, _: ScanNode<'n>) -> std::result::Result<(), gostd::Error> {
        Ok(())
    }
}

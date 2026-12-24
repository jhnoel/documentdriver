use crate::*;
use gostd::strconv::atoi;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use xlsx_edit::{AttrEdit, EditCell};
use xlsx_formula::RangeKind;
use xlsx_model::Shows;

/// RangeFormat is range.format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeFormat {
    #[tag(
        json = "at",
        doc = "The range: Budget!A1:D10 (whole rows or columns format their row or column style)."
    )]
    pub at: RangeAddress,
    #[tag(
        json = "number_format",
        doc = "An Excel format code: 0.00, #,##0, yyyy-mm-dd, @; General in any case is the built-in General.",
        chars = "xml"
    )]
    pub number_format: Option<String>,
    #[tag(json = "bold", doc = "Bold on or off.")]
    pub bold: Option<bool>,
    #[tag(json = "italic", doc = "Italic on or off.")]
    pub italic: Option<bool>,
    #[tag(json = "underline", doc = "Single underline.")]
    pub underline: Option<bool>,
    #[tag(json = "color", doc = "Font colour: #RRGGBB, RRGGBB or #RGB.")]
    pub color: Option<cli::Rgb>,
    #[tag(json = "fill", doc = "Solid fill colour: #RRGGBB, RRGGBB or #RGB.")]
    pub fill: Option<cli::Rgb>,
    #[tag(
        json = "align",
        enum_ = "general,left,center,right,fill,justify,center_continuous,distributed",
        doc = "Where the content stands, left to right."
    )]
    pub align: Option<Align>,
    #[tag(
        json = "valign",
        enum_ = "top,center,bottom,justify,distributed",
        doc = "Where the content stands, top to bottom."
    )]
    pub valign: Option<Valign>,
    #[tag(json = "wrap", doc = "Wrap text.")]
    pub wrap: Option<bool>,
    #[tag(
        json = "border",
        doc = "Every edge of every cell (Excel's All Borders): thin, medium, thick, double, dashed, dotted, hair, the other Excel line styles, or none to remove them.",
        enum_ = "none,thin,medium,dashed,dotted,thick,double,hair,medium_dashed,dash_dot,medium_dash_dot,dash_dot_dot,medium_dash_dot_dot,slant_dash_dot"
    )]
    pub border: Option<Border>,
    #[tag(
        json = "border_color",
        doc = "The border colour, #RRGGBB, RRGGBB or #RGB; with a border other than none (default: automatic)."
    )]
    pub border_color: Option<cli::Rgb>,
}

/// opRangeFormat is range.format's entry in the operation table.
pub(crate) fn op_range_format() -> OpDef {
    let op = new_op::<RangeFormat>(
        "range.format",
        "Changes the format of every cell in a range: number format, bold, italic, underline, font colour, fill, alignment, wrapping and borders. Content and diagonal borders are unchanged. A workbook without styles gets a styles part.",
    );
    OpDef {
        rules: range_format_rules(),
        refuses: vec![
            no("a range of more than 100,000 cells (format whole rows or columns)"),
            no("columns, when every row has a format of its own"),
            no("a style that cannot be read, or a Strict workbook without styles").unreadable(),
        ],
        ..op
    }
}

impl Spec for RangeFormat {
    /// Run (chunk G8): for each cell of an area (existing or not), its s
    /// becomes Styles.WithFormat(s, format) (Sheet.SetCellStyle; a missing
    /// cell takes Sheet.DefaultStyle first). Whole rows set the row's s and
    /// customFormat="1" and restyle the row's existing cells; whole columns
    /// set the col runs' style (split as column.format does) and restyle
    /// existing cells in them. A row or column that already has the fields
    /// keeps its bytes: a row with customFormat whose style holds them, a row
    /// without one when style 0 and every col run's style hold them
    /// (columnsHold), and col runs whose style holds them (SetColumns keeps
    /// them whole and adds no empty col). An area over more than 100,000 cells is
    /// operation_failed (use whole rows or columns; approver ruling, V
    /// measures it). Changed: the range
    /// (an area only).
    fn run(&self, env: &Rc<Env>) -> gostd::Result<()> {
        let a = &self.at;
        if a.kind == RangeKind::Cells && (a.r2 - a.r1 + 1) * (a.c2 - a.c1 + 1) > 100_000 {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "at",
                "range exceeds 100,000 cells; use whole rows or columns",
            )
            .into());
        }
        let at = |err| from_edit(err, "at");
        let s = env.sheet(&a.sheet, "at")?;
        let st = env.ws.styles().map_err(|err| {
            if err.is(&xlsx_edit::err_no_styles()) {
                return unreadable_style("the workbook has no styles part", &err.to_string());
            }
            at(err)
        })?;
        let f = self.format();
        // WithFormat interns: the same base gives the same style, so it is
        // asked once per distinct base, not once per cell.
        let memo = RefCell::new(HashMap::new());
        let format = |base: i64| -> gostd::Result<i64> {
            let known = memo.borrow().get(&base).copied();
            if let Some(n) = known {
                return Ok(n);
            }
            let n = st.with_format(base, &f)?;
            memo.borrow_mut().insert(base, n);
            Ok(n)
        };
        let mut cell = |c: &EditCell| -> gostd::Result<()> {
            if c.exists && !c.raw.sok {
                return Err(unreadable_style(
                    "cell style cannot be read",
                    "invalid cell style",
                ));
            }
            let base = if c.exists {
                c.raw.s
            } else {
                s.default_style(c.row, c.col)?
            };
            let n = format(base)?;
            if c.exists && n == base {
                return Ok(()); // the cell has this format: its bytes stay as they are
            }
            s.set_cell_style(c.row, c.col, n)
        };
        match a.kind {
            RangeKind::Cells => {
                for r in a.r1..=a.r2 {
                    for c in a.c1..=a.c2 {
                        s.cell(r, c).and_then(|v| cell(&v)).map_err(at)?;
                    }
                }
                env.changed_facts(&a.sheet, [a.r1, a.c1, a.r2, a.c2], Shows::STYLES);
            }
            RangeKind::Rows => {
                // Restyle cells before changing the inherited row styles.
                s.each(a.r1, a.c1, a.r2, a.c2, &mut cell).map_err(at)?;
                // A row without a format of its own shows the column styles (and
                // 0 where no column has one): it has the format when they all do.
                let mut plain_held = None;
                for r in a.r1..=a.r2 {
                    let (mut base, mut custom) = (0, false);
                    for v in s.row_attrs(r).map_err(at)?.unwrap_or_default() {
                        match v.name.as_str() {
                            "s" => {
                                let style = atoi(&v.value).ok().filter(|n| *n >= 0);
                                base = style.ok_or_else(|| {
                                    unreadable_style(
                                        "row style cannot be read",
                                        "invalid row style",
                                    )
                                })?;
                            }
                            "customFormat" => custom = xlsx_sml::is_true(&v.value),
                            _ => {}
                        }
                    }
                    if !custom {
                        base = 0; // an s without customFormat is not in effect
                        // Asked before format, which would intern a style the
                        // row then does not use.
                        let held = match plain_held {
                            Some(held) => held,
                            None => columns_hold(&s, &st, &f).map_err(at)?,
                        };
                        plain_held = Some(held);
                        if held {
                            continue;
                        }
                    }
                    let n = format(base).map_err(at)?;
                    if custom && n == base {
                        continue; // the row has this format: its tag stays as it is
                    }
                    let set = |name: &str, value: String| AttrEdit {
                        name: name.into(),
                        value,
                        ..AttrEdit::default()
                    };
                    s.set_row_attrs(
                        r,
                        &[set("s", n.to_string()), set("customFormat", "1".into())],
                    )
                    .map_err(at)?;
                }
                let shows = Shows::CELLS.or(Shows::STYLES);
                env.changed_lines(&a.sheet, Lines::Rows, [a.r1, a.r2], shows);
            }
            RangeKind::Cols => {
                s.each(a.r1, a.c1, a.r2, a.c2, &mut cell).map_err(at)?;
                // Find a row without a row-level override to query column defaults.
                let mut row = 1;
                while row <= xlsx_formula::MAX_ROWS {
                    let attrs = s.row_attrs(row).map_err(at)?.unwrap_or_default();
                    if !attrs.iter().any(|v| {
                        v.name == "customFormat" && matches!(v.value.as_str(), "1" | "true")
                    }) {
                        break;
                    }
                    row += 1;
                }
                if row > xlsx_formula::MAX_ROWS {
                    return Err(refuse(
                        cli::CODE_OPERATION_FAILED,
                        "at",
                        "cannot determine column styles beneath row overrides",
                    )
                    .into());
                }
                let orig = s.element("cols").map_err(at)?.unwrap_or_default();
                let mut cols = orig.clone();
                // Compute all defaults against the original cols, then apply runs.
                let bases = (a.c1..=a.c2)
                    .map(|c| s.default_style(row, c))
                    .collect::<gostd::Result<Vec<i64>>>()
                    .map_err(at)?;
                let mut c = a.c1;
                for run in bases.chunk_by(|x, y| x == y) {
                    let end = c + run.len() as i64 - 1;
                    let n = format(run[0]).map_err(at)?;
                    cols = set_columns(&cols, &s.prefix(), c, end, None, None, Some(n))
                        .map_err(|err| cols_refusal(&s, err))?;
                    c = end + 1;
                }
                if cols != orig {
                    s.set_element("cols", &cols).map_err(at)?;
                }
                let shows = Shows::CELLS.or(Shows::STYLES);
                env.changed_lines(&a.sheet, Lines::Columns, [a.c1, a.c2], shows);
            }
        }
        Ok(())
    }
}

impl RangeFormat {
    /// format is the format o sets, as the edit layer takes it.
    fn format(&self) -> xlsx_edit::CellFormat {
        // General in any case is the built-in format 0 (ECMA-376 Part 1
        // section 18.8.30), never a custom format.
        let number = |code: &String| match xlsx_numfmt::is_general(code) {
            true => xlsx_numfmt::built_in(0).unwrap_or_default(),
            false => code.clone(),
        };
        xlsx_edit::CellFormat {
            number_format: self.number_format.as_ref().map(number),
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            color: rgb(&self.color),
            fill: rgb(&self.fill),
            align: self.align.as_ref().map(|a| a.stored().into()),
            valign: self.valign.as_ref().map(|a| a.stored().into()),
            wrap: self.wrap,
            border: self.border.as_ref().map(|b| b.stored().into()),
            border_color: rgb(&self.border_color),
        }
    }
}

/// rgb is the digits of a colour field, as the edit layer takes them.
pub(crate) fn rgb(c: &Option<cli::Rgb>) -> Option<String> {
    c.as_ref().map(|c| c.digits().into())
}

/// unreadable_style is the unreadable_target at at for a style the
/// operation cannot build on.
fn unreadable_style(msg: &str, detail: &str) -> gostd::Error {
    Rejection {
        detail: detail.into(),
        ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
    }
    .into()
}

/// columnsHold reports whether a row without a format of its own already
/// has f's fields: style 0 (columns without a style) and the style of
/// every styled col run hold them (Styles.Holds, which adds nothing to
/// the styles part). The sheet's cols are read as the plan has left
/// them; a run whose style does not parse does not hold.
pub(crate) fn columns_hold(
    s: &xlsx_edit::Sheet,
    st: &xlsx_edit::Styles,
    f: &xlsx_edit::CellFormat,
) -> gostd::Result<bool> {
    if !st.holds(0, f) {
        return Ok(false);
    }
    let Some(cols) = s.element("cols")? else {
        return Ok(true);
    };
    let Ok((_, runs)) = xlsx_sheet::col_runs(&cols) else {
        return Ok(false); // unreadable cols do not hold: the row is written as before
    };
    Ok(runs.iter().all(
        |run| match ooxml_xmlscan::find_attr(&cols, run.tag, "style") {
            None => st.holds(0, f),
            // A style that does not parse does not hold.
            Some(a) => atoi(&a.value(&cols)).is_ok_and(|n| st.holds(n, f)),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_in_any_case_is_the_built_in() {
        for (code, want) in [
            ("general", "General"),
            ("GENERAL", "General"),
            ("0.00", "0.00"),
        ] {
            let o = RangeFormat {
                number_format: Some(code.into()),
                ..Default::default()
            };
            assert_eq!(o.format().number_format.as_deref(), Some(want));
        }
        assert_eq!(RangeFormat::default().format(), Default::default());
    }
}

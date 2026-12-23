use crate::*;
use xlsx_edit::{Content, ContentKind};
use xlsx_numfmt::Kind;
use xlsx_sheet::FormulaType;

/// CellFacts is what the writer knows of a target cell before a write.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellFacts {
    pub row: i64,
    pub col: i64,
    /// Exists and Raw are the cell as it stands (edit.Cell).
    pub exists: bool,
    pub raw: xlsx_sheet::RawCell,
    /// Style is the s the write starts from: the cell's own, or
    /// Sheet.DefaultStyle for a new cell; NumFmt the kind of its number
    /// format (numfmt.Classify; General when the format is unknown);
    /// HasStyles whether a style can be added (false only for a Strict
    /// workbook with no styles part: edit.ErrNoStyles; a transitional one
    /// plans against edit.DefaultStyles).
    pub style: i64,
    pub num_fmt: xlsx_numfmt::Kind,
    pub has_styles: bool,
    /// Date1904 is the workbook's date system.
    pub date1904: bool,
    /// Anchors are the sheet's array and data-table anchors
    /// (edit.Sheet.Anchors); Tables its tables.
    pub anchors: xlsx_edit::Anchors,
    pub tables: Vec<xlsx_edit::TableRef>,
}

/// CellWrite is what to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellWrite {
    /// Clear empties the cell's content (an Empty value): Sheet.ClearCell.
    pub clear: bool,
    /// Content is the new content, for edit.RenderCell with Style.
    pub content: xlsx_edit::Content,
    /// Style is the s to write; DateFormat, when not 0, is the built-in
    /// numFmt id (14, 22 or 21) Style must take first
    /// (Styles.WithNumFmt): a date or time into a cell whose format is not
    /// a date or time format (decision 9).
    pub style: i64,
    pub date_format: i64,
    /// Unshare says the cell is a shared formula's master (Raw.F shared
    /// with text): its group is unshared before the write.
    pub unshare: bool,
}

/// PlanCell plans writing v into the cell f describes. Refusals are
/// Rejections with Field "" (the glue sets the field):
///
///   - operation_failed: the cell is inside the ref of a multi-cell array
///     formula, dynamic-array spill or data table (anchor or member),
///     detail "an array formula at Budget!A1:A3"-style text without the
///     sheet (the glue qualifies it); the cell is in a table's header row
///     (rows Ref.From.Row .. +HeaderRows-1), detail "the header of table
///     T" (decision 13).
///   - unreadable_target: a date or time when !HasStyles.
///
/// Content: numbers, strings (including ""), booleans and errors as
/// they are; a date or time is its serial (numfmt.ToSerial with
/// Date1904) as a number; a formula is formula.Store of its text (the
/// decoder validated it). DateFormat: 14 for Date, 22 for DateTime, 21
/// for Time when NumFmt is not Date, DateTime or Time.
pub fn plan_cell(f: &CellFacts, v: &CellValue) -> std::result::Result<CellWrite, gostd::Error> {
    let refused = |detail: String| Rejection {
        detail: detail.clone(),
        ..refuse(
            cli::CODE_OPERATION_FAILED,
            "",
            format!("cannot write inside {detail}"),
        )
    };
    for a in f.anchors.iter() {
        let (r1, c1, r2, c2) = a.ref_.bounds();
        if (r1 != r2 || c1 != c2) && a.ref_.contains(f.row, f.col) {
            let kind = if a.type_ == FormulaType::DataTable {
                "a data table"
            } else {
                "an array formula"
            };
            return Err(refused(format!("{kind} at {}", a.ref_.string())).into());
        }
    }
    for t in &f.tables {
        let (r1, ..) = t.ref_.bounds();
        if t.ref_.contains(f.row, f.col) && f.row - r1 < t.header_rows {
            return Err(refused(format!("the header of table {}", t.name)).into());
        }
    }
    let raw = &f.raw.f;
    let unshare =
        f.exists && raw.present && raw.type_ == FormulaType::Shared && !raw.text.is_empty();
    let mut w = CellWrite {
        style: f.style,
        unshare,
        ..CellWrite::default()
    };
    match v.kind {
        ValueKind::Empty => w.clear = true,
        ValueKind::Number => {
            w.content = Content {
                kind: ContentKind::ContentNumber,
                num: v.num,
                ..Content::default()
            }
        }
        ValueKind::String => {
            w.content = Content {
                kind: ContentKind::ContentString,
                text: v.text.clone(),
                ..Content::default()
            }
        }
        ValueKind::Bool => {
            w.content = Content {
                kind: ContentKind::ContentBool,
                bool: v.bool,
                ..Content::default()
            }
        }
        ValueKind::Error => {
            w.content = Content {
                kind: ContentKind::ContentError,
                text: v.text.clone(),
                ..Content::default()
            }
        }
        ValueKind::Date | ValueKind::DateTime | ValueKind::Time => {
            if !f.has_styles {
                let r = refuse(
                    cli::CODE_UNREADABLE_TARGET,
                    "",
                    "cannot write a date or time without styles",
                );
                return Err(Rejection {
                    detail: "the workbook has no styles part".into(),
                    ..r
                }
                .into());
            }
            let Some(serial) = xlsx_numfmt::to_serial(&v.text, f.date1904) else {
                if f.date1904 && v.kind != ValueKind::Time {
                    let msg = "the date is before the workbook's date system (1904)";
                    return Err(refuse(cli::CODE_INVALID_OPERATION, "", msg).into());
                }
                gostd::bail!("invalid date or time {}", gostd::fmt::q(&v.text));
            };
            w.content = Content {
                kind: ContentKind::ContentNumber,
                num: serial,
                ..Content::default()
            };
            if !matches!(f.num_fmt, Kind::Date | Kind::DateTime | Kind::Time) {
                w.date_format = match v.kind {
                    ValueKind::Date => 14,
                    ValueKind::DateTime => 22,
                    _ => 21,
                };
            }
        }
        ValueKind::Formula => {
            let formula = xlsx_formula::store(&v.text)
                .map_err(|e| gostd::errorf!(wrap e; "store formula: {e}"))?;
            w.content = Content {
                kind: ContentKind::ContentFormula,
                formula,
                ..Content::default()
            };
        }
    }
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::{FormulaCell, Range};

    fn area(r1: i64, c1: i64, r2: i64, c2: i64) -> Range {
        let at = |row, col| FormulaCell {
            row,
            col,
            ..Default::default()
        };
        Range {
            from: at(r1, c1),
            to: at(r2, c2),
            ..Default::default()
        }
    }

    fn base() -> CellFacts {
        CellFacts {
            row: 2,
            col: 2,
            style: 3,
            has_styles: true,
            ..CellFacts::default()
        }
    }

    /// A date before the 1904 date system's first day is refused in a workbook
    /// that uses it, and written from that day on.
    #[test]
    fn date_before_1904() {
        let facts = CellFacts {
            date1904: true,
            ..base()
        };
        let err = plan_cell(&facts, &date_of("1903-12-31")).unwrap_err();
        assert!(err.with_as(|r: &Rejection| r.code == cli::CODE_INVALID_OPERATION) == Some(true));
        let w = plan_cell(&facts, &date_of("1904-01-02")).unwrap();
        assert_eq!(w.content.num, 1.0);
    }

    #[test]
    fn contents() {
        let number = |n| Content {
            kind: ContentKind::ContentNumber,
            num: n,
            ..Content::default()
        };
        let text = |kind, s: &str| Content {
            kind,
            text: s.into(),
            ..Content::default()
        };
        let write = |date_format, content| CellWrite {
            style: 3,
            date_format,
            content,
            ..CellWrite::default()
        };
        let dated = CellFacts {
            num_fmt: Kind::DateTime,
            ..base()
        };
        let mac = CellFacts {
            date1904: true,
            ..base()
        };
        let concat = Content {
            kind: ContentKind::ContentFormula,
            formula: "_xlfn.concat(A1,B1)".into(),
            ..Content::default()
        };
        for (f, v, want) in [
            (base(), num(2.0), write(0, number(2.0))),
            (
                base(),
                str(""),
                write(0, text(ContentKind::ContentString, "")),
            ),
            (
                base(),
                err("#N/A"),
                write(0, text(ContentKind::ContentError, "#N/A")),
            ),
            (
                base(),
                boolean(true),
                write(
                    0,
                    Content {
                        kind: ContentKind::ContentBool,
                        bool: true,
                        ..Content::default()
                    },
                ),
            ),
            (
                base(),
                null(),
                CellWrite {
                    clear: true,
                    style: 3,
                    ..CellWrite::default()
                },
            ),
            (base(), date_of("2024-03-01"), write(14, number(45352.0))),
            (
                base(),
                date_of("2024-03-01T12:00:00"),
                write(22, number(45352.5)),
            ),
            (base(), time_of("06:00:00"), write(21, number(0.25))),
            (dated, date_of("2024-03-01"), write(0, number(45352.0))),
            (mac, date_of("1904-01-02"), write(14, number(1.0))),
            (base(), fx("concat(A1,B1)"), write(0, concat)),
        ] {
            assert_eq!(plan_cell(&f, &v).unwrap(), want, "{v:?}");
        }
    }

    #[test]
    fn shared_masters_are_unshared() {
        let mut f = CellFacts {
            exists: true,
            ..base()
        };
        f.raw.f = xlsx_sheet::Formula {
            present: true,
            type_: FormulaType::Shared,
            text: "A2".into(),
            siok: true,
            ..Default::default()
        };
        assert!(plan_cell(&f, &num(1.0)).unwrap().unshare);
    }

    #[test]
    fn refusals() {
        let refused = |f: &CellFacts, v: &CellValue| {
            let r = plan_cell(f, v)
                .unwrap_err()
                .downcast_ref::<Rejection>()
                .unwrap()
                .clone();
            assert_eq!(r.field, "");
            (r.code, r.detail)
        };
        let anchor = |type_| {
            let one = [xlsx_sheet::Anchor {
                row: 1,
                col: 2,
                ref_: area(1, 2, 3, 2),
                type_,
                ..Default::default()
            }];
            std::rc::Rc::new(one.into())
        };
        let table = |ref_| {
            vec![xlsx_edit::TableRef {
                name: "T".into(),
                ref_,
                header_rows: 1,
                ..Default::default()
            }]
        };
        let failed = |detail: &str| (cli::CODE_OPERATION_FAILED.to_string(), detail.to_string());
        let f = CellFacts {
            anchors: anchor(FormulaType::Array),
            ..base()
        };
        assert_eq!(refused(&f, &num(1.0)), failed("an array formula at B1:B3"));
        let f = CellFacts {
            anchors: anchor(FormulaType::DataTable),
            ..base()
        };
        assert_eq!(refused(&f, &null()), failed("a data table at B1:B3"));
        let f = CellFacts {
            tables: table(area(2, 1, 5, 3)),
            ..base()
        };
        assert_eq!(refused(&f, &num(1.0)), failed("the header of table T"));
        let f = CellFacts {
            tables: table(area(1, 1, 5, 3)),
            ..base()
        };
        assert!(plan_cell(&f, &num(1.0)).is_ok());
        let f = CellFacts {
            has_styles: false,
            ..base()
        };
        assert_eq!(
            refused(&f, &date_of("2024-03-01")).0,
            cli::CODE_UNREADABLE_TARGET
        );
    }
}

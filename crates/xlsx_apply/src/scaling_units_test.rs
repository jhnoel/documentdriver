//! The scaling gate of the operations on what a sheet holds beside its
//! cells: filters, notes, conditional formats, links, tables, validations.
use crate::scaling_test::{
    Run, UNIT_ROWS, budget, built, dry_run, scales, sheet, sst, time_scales,
};
use crate::testbook::{Book, NS_MAIN, Part, Sheet, grid};
use ooxml_ctypes as ctypes;
use std::fmt::Write as _;
use xlsx_model::area;
use xlsx_ops::{
    BEFORE, CondDxf, CondRule, Position, at_cell, at_cols, at_range, at_sqref, at_table, at_text,
};

/// each is the concatenation of what one writes for 1 to n.
fn each(n: usize, one: impl Fn(&mut String, usize) -> std::fmt::Result) -> String {
    let mut s = String::new();
    for i in 1..=n {
        one(&mut s, i).unwrap();
    }
    s
}

/// auto_filter_book is a sheet of rows rows of 10 columns with a filter
/// over all of them whose every column has a button setting (no criteria),
/// and rows defined names besides its _xlnm._FilterDatabase.
fn auto_filter_book(rows: usize) -> Book {
    let columns = each(10, |s, c| {
        write!(s, r#"<filterColumn colId="{}" hiddenButton="1"/>"#, c - 1)
    });
    let tail = format!(
        r#"<autoFilter ref="A1:J{rows}">{columns}<sortState ref="A2:J{rows}"><sortCondition ref="B2:B{rows}"/></sortState></autoFilter>"#
    );
    let names = each(rows, |s, r| {
        write!(s, r#"<definedName name="n{r}">Budget!$A${r}</definedName>"#)
    });
    let defined_names = format!(
        r#"{names}<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$J${rows}</definedName>"#
    );
    Book {
        defined_names,
        ..budget(rows, 10, tail)
    }
}

/// range.set_auto_filter moving the filter (its element and the name
/// rewritten) and range.delete_auto_filter are linear in the sheet and the
/// workbook's defined names (units of UNIT_ROWS rows and as many names);
/// and so is a column insert through the filter (its columns and sort state shifted).
#[test]
fn scaling_auto_filter() {
    let test = "scaling_units_test::scaling_auto_filter";
    let set = |n: usize| -> Run {
        let at = at_range(&area("Budget", 1, 1, (n * UNIT_ROWS) as i64, 5));
        dry_run(
            || auto_filter_book(n * UNIT_ROWS),
            vec![Box::new(xlsx_ops::RangeSetAutoFilter {
                at,
                ..Default::default()
            })],
        )
    };
    scales(test, "range.set_auto_filter, many rows and names", &set);
    time_scales(
        "scaling_units_test::scaling_auto_filter",
        "range.set_auto_filter, many rows and names",
        &set,
    );
    scales(
        test,
        "range.delete_auto_filter, many rows and names",
        &|n| {
            dry_run(
                || auto_filter_book(n * UNIT_ROWS),
                vec![Box::new(xlsx_ops::RangeDeleteAutoFilter {
                    at: at_text("sheet:Budget"),
                })],
            )
        },
    );
    scales(
        test,
        "column.insert through a filter, many rows and names",
        &|n| {
            let insert = xlsx_ops::ColumnInsert {
                at: at_cols("Budget!C:C"),
                position: Position(BEFORE.into()),
                ..Default::default()
            };
            dry_run(|| auto_filter_book(n * UNIT_ROWS), vec![Box::new(insert)])
        },
    );
}

/// note_shape is a note's VML shape on column A of row r (1-based).
fn note_shape(s: &mut String, r: usize) -> std::fmt::Result {
    write!(
        s,
        r##"<v:shape id="_x0000_s{}" type="#_x0000_t202" style='position:absolute;
  margin-left:59.25pt;margin-top:1.5pt;width:96pt;height:55.5pt;z-index:1;
  visibility:hidden' fillcolor="#ffffe1" o:insetmode="auto">
  <v:fill color2="#ffffe1"/>
  <v:textbox style='mso-direction-alt:auto'>
   <div style='text-align:left'></div>
  </v:textbox>
  <x:ClientData ObjectType="Note">
   <x:MoveWithCells/>
   <x:SizeWithCells/>
   <x:Anchor>
    1, 15, 0, 2, 3, 15, 4, 5</x:Anchor>
   <x:AutoFill>False</x:AutoFill>
   <x:Row>{}</x:Row>
   <x:Column>0</x:Column>
  </x:ClientData>
 </v:shape>"##,
        1024 + r,
        r - 1
    )
}

/// note_book is a sheet of rows rows of 10 columns with a note on column A
/// of every row: the comments part and the VML drawing hold one comment
/// and one shape per row, the drawing's id blocks ("1,2,...", as Excel
/// lists several) enough for them all and one more.
fn note_book(rows: usize) -> Book {
    let list = each(rows, |s, r| {
        write!(
            s,
            r#"<comment ref="A{r}" authorId="0"><text><t>note {r}</t></text></comment>"#
        )
    });
    let blocks: Vec<String> = (1..=rows / 1024 + 1).map(|b| b.to_string()).collect();
    let drawing = format!(
        r#"<xml xmlns:v="urn:schemas-microsoft-com:vml"
 xmlns:o="urn:schemas-microsoft-com:office:office"
 xmlns:x="urn:schemas-microsoft-com:office:excel">
 <o:shapelayout v:ext="edit">
  <o:idmap v:ext="edit" data="{}"/>
 </o:shapelayout><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202"
  path="m,l,21600r21600,l21600,xe">
  <v:stroke joinstyle="miter"/>
  <v:path gradientshapeok="t" o:connecttype="rect"/>
 </v:shapetype>{}</xml>"#,
        blocks.join(","),
        each(rows, note_shape)
    );
    let rels = vec![
        format!(
            r#"<Relationship Id="rIdC1" Type="{}" Target="../comments1.xml"/>"#,
            ctypes::REL_COMMENTS
        ),
        format!(
            r#"<Relationship Id="rIdV1" Type="{}" Target="../drawings/vmlDrawing1.vml"/>"#,
            ctypes::REL_VML_DRAWING
        ),
    ];
    let comments = format!(
        r#"<comments xmlns="{NS_MAIN}"><authors><author>Ada</author></authors><commentList>{list}</commentList></comments>"#
    );
    Book {
        sst: sst(),
        sheets: vec![Sheet {
            end: r#"<legacyDrawing r:id="rIdV1"/>"#.into(),
            rels,
            ..sheet("Budget", grid(rows, 10))
        }],
        parts: vec![
            Part {
                name: "xl/comments1.xml".into(),
                content_type: ctypes::CT_SPREADSHEETML_COMMENTS.into(),
                body: comments,
            },
            Part {
                name: "xl/drawings/vmlDrawing1.vml".into(),
                content_type: ctypes::CT_VML_DRAWING.into(),
                body: drawing,
            },
        ],
        ..Book::default()
    }
}

/// comment.add, comment.set and comment.delete, and read --kind comments,
/// are linear in the sheet and its notes (a unit is a row with a note).
#[test]
fn scaling_comments() {
    let test = "scaling_units_test::scaling_comments";
    scales(test, "comment.add, many notes", &|n| {
        dry_run(
            || note_book(n),
            vec![Box::new(xlsx_ops::CommentAdd {
                at: at_cell("Budget!B2"),
                text: "new".into(),
                author: "Bob".into(),
            })],
        )
    });
    scales(test, "comment.set, many notes", &|n| {
        dry_run(
            || note_book(n),
            vec![Box::new(xlsx_ops::CommentSet {
                at: at_cell("Budget!A2"),
                text: "changed".into(),
            })],
        )
    });
    scales(test, "comment.delete, many notes", &|n| {
        dry_run(
            || note_book(n),
            vec![Box::new(xlsx_ops::CommentDelete {
                at: at_cell("Budget!A2"),
            })],
        )
    });
    laws::scales(test, "xlsx read --kind comments, many notes", &|n| {
        let data = std::rc::Rc::new(built(|| note_book(n)));
        Ok(Box::new(move || {
            xlsx_read::comments(&data, "", &xlsx_read::Options::default()).map(drop)
        }))
    });
}

/// DXFS are two differential formats: Excel's "light red fill with dark
/// red text", and a bold, not italic, thin-bordered one.
const DXFS: [&str; 2] = [
    r#"<dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf>"#,
    r#"<dxf><font><b/><i val="0"/></font><border><left style="thin"><color auto="1"/></left><right style="thin"><color auto="1"/></right><top style="thin"><color auto="1"/></top><bottom style="thin"><color auto="1"/></bottom></border></dxf>"#,
];

/// cond_format_book is a sheet of rows rows of 10 columns with a cellIs
/// rule on column A of every row, each naming one of two dxfs.
fn cond_format_book(rows: usize) -> Book {
    let tail = each(rows, |s, r| {
        write!(
            s,
            r#"<conditionalFormatting sqref="A{r}"><cfRule type="cellIs" dxfId="{}" priority="{r}" operator="greaterThan"><formula>B{r}</formula></cfRule></conditionalFormatting>"#,
            r % 2
        )
    });
    Book {
        dxfs: DXFS.map(String::from).into(),
        ..budget(rows, 10, tail)
    }
}

/// range.set_conditional_format replacing one block (with a new dxf) and
/// range.delete_conditional_format removing every one are linear in the
/// sheet and its conditional formats (units of UNIT_ROWS rows, each with one),
/// and the set in time too (a splice of one empty replacement per touching
/// element was quadratic in time only).
#[test]
fn scaling_cond_formats() {
    let test = "scaling_units_test::scaling_cond_formats";
    let set = |n: usize, rule: CondRule| {
        dry_run(
            || cond_format_book(n * UNIT_ROWS),
            vec![Box::new(xlsx_ops::RangeSetConditionalFormat {
                at: at_sqref("Budget!A2"),
                rules: vec![rule],
            })],
        )
    };
    scales(
        test,
        "range.set_conditional_format, many conditional formats",
        &|n| {
            let dxf = Some(CondDxf {
                fill: Some("00FF00".into()),
                ..Default::default()
            });
            set(
                n,
                CondRule {
                    type_: "cell_is".into(),
                    operator: Some("less_than".into()),
                    formulas: vec!["=0".into()],
                    dxf,
                    ..Default::default()
                },
            )
        },
    );
    time_scales(
        "scaling_units_test::scaling_cond_formats",
        "range.set_conditional_format, many conditional formats",
        &|n| {
            set(
                n,
                CondRule {
                    type_: "unique_values".into(),
                    ..Default::default()
                },
            )
        },
    );
    scales(
        test,
        "range.delete_conditional_format, every conditional format",
        &|n| {
            let at = at_sqref(&area("Budget", 1, 1, (n * UNIT_ROWS) as i64, 10));
            dry_run(
                || cond_format_book(n * UNIT_ROWS),
                vec![Box::new(xlsx_ops::RangeDeleteConditionalFormat { at })],
            )
        },
    );
}

/// A plan with one dxfs append scans every sheet once for references past
/// the list's end: linear in the sheets (units of 50 sheets per 1000),
/// each of 20 rows with a conditional format naming dxfs entry 0, so that
/// the scan tokenizes every one.
#[test]
fn scaling_dxf_scan() {
    scales(
        "scaling_units_test::scaling_dxf_scan",
        "range.set_conditional_format, a new dxf, many sheets",
        &|n| {
            let tail = r#"<conditionalFormatting sqref="A1:A20"><cfRule type="cellIs" dxfId="0" priority="1" operator="greaterThan"><formula>0</formula></cfRule></conditionalFormatting>"#;
            let one = |i| Sheet {
                tail: tail.into(),
                ..sheet(&format!("Sheet{i}"), grid(20, 10))
            };
            let book = || Book {
                sst: sst(),
                dxfs: DXFS.map(String::from).into(),
                sheets: (1..=n / 50).map(one).collect(),
                ..Book::default()
            };
            let dxf = Some(CondDxf {
                bold: Some(true),
                fill: Some("123457".into()),
                ..Default::default()
            });
            let rules = vec![CondRule {
                type_: "cell_is".into(),
                operator: Some("greater_than".into()),
                formulas: vec!["=100".into()],
                dxf,
                ..Default::default()
            }];
            dry_run(
                book,
                vec![Box::new(xlsx_ops::RangeSetConditionalFormat {
                    at: at_sqref("Sheet1!J1:J5"),
                    rules,
                })],
            )
        },
    );
}

/// link_book is a sheet of rows rows of 10 columns with a URL hyperlink on
/// column A of every row, each with a relationship of its own.
fn link_book(rows: usize) -> Book {
    let mut book = budget(
        rows,
        10,
        format!(
            "<hyperlinks>{}</hyperlinks>",
            each(rows, |s, r| write!(
                s,
                r#"<hyperlink ref="A{r}" r:id="rIdH{r}"/>"#
            ))
        ),
    );
    let rel = |r| {
        format!(
            r#"<Relationship Id="rIdH{r}" Type="{}" Target="https://example.com/{r}" TargetMode="External"/>"#,
            ctypes::REL_HYPERLINK
        )
    };
    book.sheets[0].rels = (1..=rows).map(rel).collect();
    book
}

/// range.set_hyperlink replacing one link and range.delete_hyperlink
/// removing every link (and relationship) are linear in the sheet and its
/// links (units of UNIT_ROWS rows, each with a link).
#[test]
fn scaling_hyperlinks() {
    let test = "scaling_units_test::scaling_hyperlinks";
    scales(test, "range.set_hyperlink, many links", &|n| {
        let set = xlsx_ops::RangeSetHyperlink {
            at: at_range("Budget!A2"),
            url: Some("https://example.com/new".into()),
            tooltip: Some("t".into()),
            ..Default::default()
        };
        dry_run(|| link_book(n * UNIT_ROWS), vec![Box::new(set)])
    });
    scales(test, "range.delete_hyperlink, every link", &|n| {
        let at = at_range(&area("Budget", 1, 1, (n * UNIT_ROWS) as i64, 10));
        dry_run(
            || link_book(n * UNIT_ROWS),
            vec![Box::new(xlsx_ops::RangeDeleteHyperlink { at })],
        )
    });
}

/// TABLE_STYLE ends each table here.
const TABLE_STYLE: &str = r#"<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/>"#;

/// table_book is a workbook of rows data rows under a header row of ten
/// text cells on Budget (with the table Sales over them when table), rows
/// formula cells on Calc that name the table Sales2 (so that the reference
/// scan of a delete of Sales lexes each), and rows defined names.
fn table_book(rows: usize, table: bool) -> Book {
    let last = rows + 1;
    let cell = |r, c: usize| xlsx_model::cell_key(r as i64, c as i64);
    let header = each(10, |s, c| {
        write!(
            s,
            r#"<c r="{}" t="inlineStr"><is><t>Col {c}</t></is></c>"#,
            cell(1, c)
        )
    });
    let data = each(rows, |s, i| {
        let r = i + 1;
        write!(
            s,
            r#"<row r="{r}">{}</row>"#,
            each(10, |s, c| write!(
                s,
                r#"<c r="{}"><v>{}</v></c>"#,
                cell(r, c),
                r * 100 + c
            ))
        )
    });
    let calc = each(rows, |s, i| {
        write!(
            s,
            r#"<row r="{0}"><c r="A{0}"><f>SUM(Sales2[a])+Budget!A{0}</f><v>1</v></c></row>"#,
            i + 1
        )
    });
    let defined_names = each(rows, |s, i| {
        write!(
            s,
            r#"<definedName name="n{0}">Budget!$A${0}</definedName>"#,
            i + 1
        )
    });
    let mut tables = Vec::new();
    if table {
        let columns = each(10, |s, c| {
            write!(s, r#"<tableColumn id="{c}" name="Col {c}"/>"#)
        });
        tables.push(format!(
            r#"<table id="2" name="Sales" displayName="Sales" ref="A1:J{last}" totalsRowShown="0"><autoFilter ref="A1:J{last}"/><tableColumns count="10">{columns}</tableColumns>{TABLE_STYLE}</table>"#
        ));
    }
    let sales2 = format!(
        r#"<table id="1" name="Sales2" displayName="Sales2" ref="A1:A2" totalsRowShown="0"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="a"/></tableColumns>{TABLE_STYLE}</table>"#
    );
    let other = r#"<row r="1"><c r="A1" t="inlineStr"><is><t>a</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>"#;
    let sheets = vec![
        Sheet {
            tables,
            ..sheet("Budget", format!(r#"<row r="1">{header}</row>{data}"#))
        },
        sheet("Calc", calc),
        Sheet {
            tables: vec![sales2],
            ..sheet("Other", other.into())
        },
    ];
    Book {
        defined_names,
        sheets,
        ..Book::default()
    }
}

/// table.add over every row of a sheet and table.delete, whose reference
/// scan reads every formula cell and defined name of the workbook, are
/// linear in the workbook (units of UNIT_ROWS rows, formulas and names).
#[test]
fn scaling_tables() {
    let test = "scaling_units_test::scaling_tables";
    scales(test, "table.add, many rows and names", &|n| {
        let at = at_range(&format!("Budget!A1:J{}", n * UNIT_ROWS + 1));
        dry_run(
            || table_book(n * UNIT_ROWS, false),
            vec![Box::new(xlsx_ops::TableAdd {
                at,
                name: "Sales".into(),
                ..Default::default()
            })],
        )
    });
    let delete = |n: usize| {
        dry_run(
            || table_book(n * UNIT_ROWS, true),
            vec![Box::new(xlsx_ops::TableDelete {
                at: at_table("table:Sales"),
            })],
        )
    };
    scales(test, "table.delete, many formulas and names", &delete);
    time_scales(
        "scaling_units_test::scaling_tables",
        "table.delete, many formulas and names",
        &delete,
    );
}

/// validation_book is a sheet of rows rows of 10 columns with a whole
/// number validation on column A of every row.
fn validation_book(rows: usize) -> Book {
    let list = each(rows, |s, r| {
        write!(
            s,
            r#"<dataValidation type="whole" operator="greaterThan" showErrorMessage="1" sqref="A{r}"><formula1>B{r}</formula1></dataValidation>"#
        )
    });
    budget(
        rows,
        10,
        format!(r#"<dataValidations count="{rows}">{list}</dataValidations>"#),
    )
}

/// range.set_validation replacing one validation and
/// range.delete_validation removing every one are linear in the sheet and
/// its validations (units of UNIT_ROWS rows, each with one).
#[test]
fn scaling_validations() {
    let test = "scaling_units_test::scaling_validations";
    scales(test, "range.set_validation, many validations", &|n| {
        let items = Some(vec!["a".into(), "b".into()]);
        let set = xlsx_ops::RangeSetValidation {
            at: at_sqref("Budget!A2"),
            type_: "list".into(),
            items,
            show_error_message: Some(true),
            ..Default::default()
        };
        dry_run(|| validation_book(n * UNIT_ROWS), vec![Box::new(set)])
    });
    scales(test, "range.delete_validation, every validation", &|n| {
        let at = at_sqref(&area("Budget", 1, 1, (n * UNIT_ROWS) as i64, 10));
        dry_run(
            || validation_book(n * UNIT_ROWS),
            vec![Box::new(xlsx_ops::RangeDeleteValidation { at })],
        )
    });
}

/// Writing a column of cells after an array formula was overwritten, and
/// overwriting a column of array formulas, are linear in the memory and the
/// time on a sheet of many array formulas, of one cell or of two (the live
/// list of anchors is kept, never copied, rebuilt or walked per cell).
#[test]
fn scaling_many_anchors() {
    let test = "scaling_units_test::scaling_many_anchors";
    let over = |first: &'static str, to: &'static str, last: &'static str| {
        move |n: usize| -> Run {
            let n = n * UNIT_ROWS;
            let rows = move || {
                each(n, |s, r| {
                    write!(
                        s,
                        r#"<row r="{r}"><c r="A{r}"><f t="array" ref="A{r}:{last}{r}">1+1</f><v>2</v></c></row>"#
                    )
                })
            };
            let values = (0..n).map(|i| vec![xlsx_ops::num(i as f64)]).collect();
            dry_run(
                move || Book {
                    sheets: vec![sheet("S", rows())],
                    ..Default::default()
                },
                vec![
                    Box::new(xlsx_ops::CellSet {
                        at: at_cell(first),
                        value: xlsx_ops::num(-7.0),
                    }),
                    Box::new(xlsx_ops::RangeSet {
                        at: at_range(to),
                        values: xlsx_ops::Grid(values),
                    }),
                ],
            )
        }
    };
    let beside = "range.set beside many array formulas";
    scales(test, beside, &over("S!A1", "S!B1", "A"));
    time_scales(test, beside, &over("S!A1", "S!B1", "A"));
    let wide = "range.set beside many array formulas of two cells";
    scales(test, wide, &over("S!D1", "S!C1", "B"));
    time_scales(test, wide, &over("S!D1", "S!C1", "B"));
    let on = "range.set over many array formulas";
    scales(test, on, &over("S!A1", "S!A1", "A"));
    time_scales(test, on, &over("S!A1", "S!A1", "A"));
}

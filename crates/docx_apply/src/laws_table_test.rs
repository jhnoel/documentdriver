//! The table operations' laws: the five write laws for one property of
//! each format operation, and the change-mode law of every table
//! operation, on the authored fixtures.
use crate::laws_test::*;
use docx_model as model;
use gostd::Result;
use gostd::json::Value;
use gostd::rand::Rand;
use laws::{ModeClass, ModeSuite, Private, Report, Suite, Target, private};
use ooxml_tree::Node;

/// TABLE_BODY is a 2x3 table: a header row, a vertical merge in column 2
/// and a row another author inserted.
const TABLE_BODY: &str = concat!(
    r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr>"#,
    r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>"#,
    r#"<w:tr><w:tc><w:p w14:paraId="00000011"><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p w14:paraId="00000012"/></w:tc><w:tc><w:p w14:paraId="00000013"/></w:tc></w:tr>"#,
    r#"<w:tr><w:trPr><w:ins w:id="5" w:author="Bob" w:date="2020-01-01T00:00:00Z"/></w:trPr><w:tc><w:p w14:paraId="00000021"/></w:tc><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000022"/></w:tc><w:tc><w:p w14:paraId="00000023"/></w:tc></w:tr>"#,
    r#"</w:tbl><w:p w14:paraId="0000000A"/>"#,
);

/// GRID_BODY is a plain 2x2 table between two paragraphs.
const GRID_BODY: &str = concat!(
    r#"<w:p w14:paraId="0000000A"/><w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr>"#,
    r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="3000"/></w:tblGrid>"#,
    r#"<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p w14:paraId="00000011"><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000012"><w:r><w:t>B1</w:t></w:r></w:p></w:tc></w:tr>"#,
    r#"<w:tr><w:tc><w:p w14:paraId="00000021"><w:r><w:t>A2</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000022"><w:r><w:t>B2</w:t></w:r></w:p></w:tc></w:tr>"#,
    r#"</w:tbl><w:p w14:paraId="0000000B"/>"#,
);

/// BOX_TABLE holds a table inside a text box, which read shows as a
/// placeholder and does not list. Before a body table that read lists, the
/// laws exercise the second and never the first, which the table
/// operations refuse.
const BOX_TABLE: &str = concat!(
    r#"<w:p w14:paraId="0000000B"><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent>"#,
    r#"<w:tbl><w:tblPr><w:tblW w:w="2000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:trPr><w:trHeight w:val="400"/></w:trPr><w:tc><w:tcPr><w:shd w:val="clear" w:fill="ABCDEF"/></w:tcPr><w:p w14:paraId="0000000C"><w:r><w:t>in a box</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    r#"</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"#,
);

/// each_table_input runs f on every law input with a table in its body,
/// with its place in the list.
fn each_table_input(mut f: impl FnMut(&str, u64)) {
    let made = [
        GRID_BODY.to_string(),
        TABLE_BODY.to_string(),
        format!("{BOX_TABLE}{TABLE_BODY}"),
    ]
    .map(|body| write_docx(&body));
    let [rich, mixed, sections] = law_inputs();
    let files = [mixed, sections, rich];
    for (i, path) in files
        .iter()
        .chain(made.iter().map(|(_, path)| path))
        .enumerate()
    {
        f(path, i as u64);
    }
}

/// Unit is one table, row or cell a law writes: its address and node.
type Unit = (String, Node);

/// elements_w are n's child elements w:local.
fn elements_w(n: Node, local: &str) -> Vec<Node> {
    n.elements()
        .into_iter()
        .filter(|&c| model::is_w(c, local))
        .collect()
}

/// children_at are the child elements w:local of a unit, addressed as its
/// kind 1, 2, ....
fn children_at((at, n): &Unit, local: &str, kind: &str) -> Vec<Unit> {
    elements_w(*n, local)
        .into_iter()
        .enumerate()
        .map(|(i, c)| (format!("{at}/{kind}:{}", i + 1), c))
        .collect()
}

/// body_tables are the tables of a body, by address.
fn body_tables(body: Node) -> Vec<Unit> {
    let tables = model::descendants(body, &mut |n| model::is_w(n, "tbl"));
    tables
        .into_iter()
        .enumerate()
        .map(|(i, t)| (format!("table:{}", i + 1), t))
        .collect()
}

/// shown_tables returns the body tables read lists in the document at
/// path, by address, and the main part's name. A table read does not list
/// (one inside a text box) is left out: the table operations refuse it. A
/// listed table that is no body table's address is a broken law.
fn shown_tables(path: &str) -> Result<(Vec<Unit>, String)> {
    let d = model::open_document(&read_file(path))?;
    let listed: Vec<String> = listing(path, "document", "tables")?
        .iter()
        .filter_map(|t| t.get("id").and_then(Value::as_str).map(String::from))
        .collect();
    let mut shown = d.xml.body().map(body_tables).unwrap_or_default();
    shown.retain(|(at, _)| listed.contains(at));
    assert_eq!(
        shown.len(),
        listed.len(),
        "{path}: a table read lists is not a law target"
    );
    Ok((shown, d.pkg.document_part_name()))
}

/// TableUnits is every table, row and logical cell of the shown tables.
#[derive(Default)]
struct TableUnits {
    tables: Vec<Unit>,
    rows: Vec<Unit>,
    cells: Vec<Unit>,
}

/// table_units lists the units of the shown tables, without the merged
/// cells (their own law is the grid's).
fn table_units(shown: &[Unit]) -> TableUnits {
    let merged = |tc: Node| {
        model::child_w(tc, "tcPr").is_some_and(|pr| {
            ["vMerge", "hMerge"]
                .iter()
                .any(|m| model::child_w(pr, m).is_some())
        })
    };
    let rows: Vec<Unit> = shown
        .iter()
        .flat_map(|t| children_at(t, "tr", "row"))
        .collect();
    let cells = rows
        .iter()
        .flat_map(|r| children_at(r, "tc", "cell"))
        .filter(|(_, tc)| !merged(*tc))
        .collect();
    TableUnits {
        tables: shown.to_vec(),
        rows,
        cells,
    }
}

/// input_units is table_units of a law input: none when the document
/// cannot be read.
fn input_units(path: &str) -> TableUnits {
    shown_tables(path)
        .map(|(shown, _)| table_units(&shown))
        .unwrap_or_default()
}

/// unit_address is the address of a table, row or cell unit e in its
/// document.
fn unit_address(e: Node) -> Option<String> {
    let root = std::iter::successors(Some(e), |n| n.parent()).last()?;
    let body = *model::descendants(root, &mut |n| model::is_w(n, "body")).first()?;
    let tables = body_tables(body);
    let rows: Vec<Unit> = tables
        .iter()
        .flat_map(|t| children_at(t, "tr", "row"))
        .collect();
    let cells: Vec<Unit> = rows
        .iter()
        .flat_map(|r| children_at(r, "tc", "cell"))
        .collect();
    [tables, rows, cells]
        .into_iter()
        .flatten()
        .find(|(_, n)| *n == e)
        .map(|(at, _)| at)
}

/// FormatLaw is one property of a format operation under the five laws.
struct FormatLaw {
    /// op and key name the operation and the property in its format.
    op: &'static str,
    key: &'static str,
    /// pick selects the targets of the op's kind.
    pick: fn(TableUnits) -> Vec<Unit>,
    /// read returns the property's value ("" when unset), None when the op
    /// cannot write it back exactly (the target is then left out).
    read: fn(Node) -> Option<String>,
    /// json is a value as the plan gives it.
    json: fn(&str) -> String,
    /// vary returns another value.
    vary: fn(&mut Rand) -> String,
}

/// prop_child returns the child w:tag of n's property container.
fn prop_child(n: Node, container: &str, tag: &str) -> Option<Node> {
    model::child_w(n, container).and_then(|c| model::child_w(c, tag))
}

/// whole_points is a measure in twentieths of a point as points, None when
/// it is not a whole number of them.
fn whole_points(twentieths: &str) -> Option<String> {
    model::parse_u32(twentieths)
        .filter(|v| v % 20 == 0)
        .map(|v| (v / 20).to_string())
}

/// read_fill is a cell's fill.
fn read_fill(n: Node) -> Option<String> {
    if prop_child(n, "tcPr", "tcPrChange").is_some() {
        return None;
    }
    let Some(shd) = prop_child(n, "tcPr", "shd") else {
        return Some(String::new());
    };
    let fill = model::attr(shd, "fill")?;
    let themed = ["themeFill", "themeFillTint", "themeFillShade"]
        .iter()
        .any(|a| model::attr(shd, a).is_some());
    let exact =
        fill.len() == 6 && fill.to_uppercase() == fill && !model::attr_or(shd, "val").is_empty();
    (exact && !themed).then(|| format!("#{fill}"))
}

/// read_height is a row's height in points.
fn read_height(n: Node) -> Option<String> {
    if model::row_revision(n).is_some() || prop_child(n, "trPr", "trPrChange").is_some() {
        return None;
    }
    let Some(h) = prop_child(n, "trPr", "trHeight") else {
        return Some(String::new());
    };
    whole_points(&model::attr_or(h, "val"))
}

/// read_width is a table's width in points, or auto.
fn read_width(n: Node) -> Option<String> {
    if prop_child(n, "tblPr", "tblPrChange").is_some() {
        return None;
    }
    let Some(w) = prop_child(n, "tblPr", "tblW") else {
        return Some(String::new());
    };
    match (&*model::attr_or(w, "type"), &*model::attr_or(w, "w")) {
        ("auto", "0") => Some("auto".into()),
        ("dxa", v) => whole_points(v),
        _ => None,
    }
}

/// FORMAT_LAWS is one property of each format operation.
const FORMAT_LAWS: [FormatLaw; 3] = [
    FormatLaw {
        op: "cell.format",
        key: "fill",
        pick: |u| u.cells,
        read: read_fill,
        json: |v| format!(r#""{v}""#),
        vary: |rng| format!("#{:06X}", rng.int_n(1 << 24)),
    },
    FormatLaw {
        op: "row.format",
        key: "height",
        pick: |u| u.rows,
        read: read_height,
        json: |v| v.into(),
        vary: |rng| (6 + rng.int_n(60)).to_string(),
    },
    FormatLaw {
        op: "table.format",
        key: "width",
        pick: |u| u.tables,
        read: read_width,
        json: |v| {
            if v == "auto" {
                r#""auto""#.into()
            } else {
                v.to_string()
            }
        },
        vary: |rng| (100 + rng.int_n(300)).to_string(),
    },
];

impl FormatLaw {
    /// set is the op that gives the unit at the value v.
    fn set(&self, at: &str, v: &str) -> String {
        let (op, key) = (self.op, self.key);
        let format = if v.is_empty() {
            format!(r#""clear":["{key}"]"#)
        } else {
            format!(r#""{key}":{}"#, (self.json)(v))
        };
        format!(r#"{{"op":"{op}","at":"{at}",{format}}}"#)
    }

    /// suite is the property's value suite.
    fn suite(&self) -> Suite<'_, String, String> {
        Suite {
            name: format!("{} {}", self.op, self.key),
            read: Box::new(|path| {
                let (shown, part) = shown_tables(path)?;
                let units = (self.pick)(table_units(&shown)).into_iter();
                Ok(units
                    .filter_map(|(addr, n)| {
                        Some((
                            Target {
                                part: part.clone(),
                                addr,
                            },
                            (self.read)(n)?,
                        ))
                    })
                    .collect())
            }),
            show: Box::new(String::clone),
            set: Box::new(|t, v| self.set(&t.addr, v)),
            vary: Box::new(|rng, _, cur| {
                loop {
                    let v = (self.vary)(rng);
                    if v != *cur {
                        return v;
                    }
                }
            }),
            apply: Box::new(|src, dst, ops| {
                run_plan(src, dst, laws::DIRECT, &format!("[{}]", ops.join(",")))
            }),
            refused: Box::new(refused),
            units: docx_edit::units(),
            owns: Box::new(|t, e| unit_address(e).is_some_and(|at| at == t.addr)),
            fail: Box::new(|| {
                r##"{"op":"cell.format","at":"table:9999/row:1/cell:1","fill":"#000000"}"##.into()
            }),
            undo: None,
            sticky: None,
            budget: 6,
        }
    }
}

/// stored_table_ids returns a copy of input that a first save has given its
/// stored paragraph ids (any write stores the ids the tool assigned, the
/// one change outside an op's targets), so that the untargeted law sees
/// only what an op changes: a direct format of the first unit that takes
/// one, or input as it is when none does.
fn stored_table_ids(input: &str) -> Private {
    let units = input_units(input);
    let format = |op: &str, units: &[Unit], json: &str| -> Vec<String> {
        units
            .iter()
            .map(|(at, _)| format!(r#"[{{"op":"{op}","at":"{at}",{json}}}]"#))
            .collect()
    };
    let tries = [
        format("cell.format", &units.cells, r##""fill":"#123456""##),
        format("row.format", &units.rows, r#""height":17"#),
        format("table.format", &units.tables, r#""layout":"fixed""#),
    ];
    let doc = private(input);
    let _saved = tries
        .iter()
        .flatten()
        .any(|ops| run_plan(&doc.path, &doc.path, laws::DIRECT, ops).is_ok());
    doc
}

/// The five write laws of a property of each format operation.
#[test]
fn table_format_laws() {
    let mut reports = FORMAT_LAWS.map(|_| Vec::<Report>::new());
    each_table_input(|input, i| {
        let doc = stored_table_ids(input);
        for (law, reports) in FORMAT_LAWS.iter().zip(&mut reports) {
            reports.push(law.suite().check(&doc.path, i + 1));
        }
    });
    for (law, reports) in FORMAT_LAWS.iter().zip(&reports) {
        let sum = |count: fn(&Report) -> usize| reports.iter().map(count).sum::<usize>();
        let name = format!("{} {}", law.op, law.key);
        assert_eq!(sum(|r| r.unreadable), 0, "{name}");
        assert!(
            sum(|r| r.identity_plans) > 0
                && sum(|r| r.inverse_ok) > 0
                && sum(|r| r.atomic_stages) > 0,
            "{name}: {reports:?}"
        );
    }
}

/// table_suite is a table operation's change-mode law for one plan.
fn table_suite<'a>(name: &str, class: ModeClass, ops: &[String]) -> ModeSuite<'a> {
    ModeSuite {
        class,
        ..same_modes(name, format!("[{}]", ops.join(",")))
    }
}

/// The change-mode law of the three format operations on the first table,
/// row and cell of every table law input.
#[test]
fn table_format_mode_laws() {
    each_table_input(|input, _| {
        let units = input_units(input);
        for (op, units, format) in [
            (
                "table.format",
                &units.tables,
                r##""width":"80%","alignment":"center","borders":{"top":{"style":"single","color":"#FF0000","width":1.5}},"padding":{"left":4}"##,
            ),
            (
                "row.format",
                &units.rows,
                r#""height":24,"height_rule":"at_least","repeating_header":true,"allow_split":false"#,
            ),
            (
                "cell.format",
                &units.cells,
                r##""fill":"#DDEEFF","vertical_alignment":"center","borders":{"bottom":{"style":"double","width":0.75}},"width":90"##,
            ),
        ] {
            if let Some((at, _)) = units.first() {
                table_suite(
                    op,
                    ModeClass::AcceptAuthored,
                    &[format!(r#"{{"op":"{op}","at":"{at}",{format}}}"#)],
                )
                .check(input);
            }
        }
    });
}

/// first_merged returns the address of the first merged logical cell (a
/// gridSpan above one or a vertical merge's restart) of the shown tables.
fn first_merged(shown: &[Unit]) -> Option<String> {
    let merged = |tc: Node| {
        prop_child(tc, "tcPr", "gridSpan").is_some_and(|gs| model::attr_or(gs, "val") != "1")
            || prop_child(tc, "tcPr", "vMerge")
                .is_some_and(|vm| model::attr_or(vm, "val") == "restart")
    };
    let rows = shown.iter().flat_map(|t| children_at(t, "tr", "row"));
    rows.flat_map(|r| children_at(&r, "tc", "cell"))
        .find(|(_, tc)| merged(*tc))
        .map(|(at, _)| at)
}

/// The change-mode law of every structural table operation on the first
/// table of every table law input: the row edits and table.delete are
/// tracked (direct is accept-all of the tracked output), the column, merge
/// and split edits direct only.
#[test]
fn table_structure_mode_laws() {
    let mut split = 0;
    each_table_input(|input, _| {
        let Ok((shown, _)) = shown_tables(input) else {
            return;
        };
        let Some((tb, _)) = shown.first() else { return };
        let mut suites = vec![
            (
                "row.insert",
                ModeClass::AcceptAuthored,
                vec![format!(
                    r#"{{"op":"row.insert","at":"{tb}/row:1","position":"after","count":2,"as":"r"}}"#
                )],
            ),
            (
                "row.insert with cells",
                ModeClass::AcceptAuthored,
                vec![
                    format!(
                        r#"{{"op":"row.insert","at":"{tb}/row:1","position":"after","count":1,"cells":["<b>new</b> text"],"as":"r"}}"#
                    ),
                    r#"{"op":"text.replace","at":"$r/row:1/cell:1","select":"text","with":"word"}"#
                        .into(),
                ],
            ),
            (
                "row.delete",
                ModeClass::AcceptAuthored,
                vec![format!(
                    r#"{{"op":"row.delete","at":"{tb}/row:1","count":1}}"#
                )],
            ),
            (
                "row.insert then row.delete",
                ModeClass::AcceptAuthored,
                vec![
                    format!(
                        r#"{{"op":"row.insert","at":"{tb}/row:1","position":"before","count":1}}"#
                    ),
                    format!(r#"{{"op":"row.delete","at":"{tb}/row:1","count":1}}"#),
                ],
            ),
            (
                "table.delete",
                ModeClass::AcceptAuthored,
                vec![format!(r#"{{"op":"table.delete","at":"{tb}"}}"#)],
            ),
            (
                "column.insert",
                ModeClass::OnlyDirect,
                vec![format!(
                    r#"{{"op":"column.insert","at":"{tb}/column:1","position":"after","count":1,"as":"c"}}"#
                )],
            ),
            (
                "column.insert with cells",
                ModeClass::OnlyDirect,
                vec![
                    format!(
                        r#"{{"op":"column.insert","at":"{tb}/column:1","position":"after","count":1,"cells":["<b>new</b> text"],"as":"c"}}"#
                    ),
                    r#"{"op":"text.replace","at":"$c/row:1/cell:1","select":"text","with":"word"}"#
                        .into(),
                ],
            ),
            (
                "column.delete",
                ModeClass::OnlyDirect,
                vec![format!(
                    r#"{{"op":"column.delete","at":"{tb}/column:1","count":1}}"#
                )],
            ),
            (
                "cell.merge",
                ModeClass::OnlyDirect,
                vec![format!(
                    r#"{{"op":"cell.merge","at":"{tb}/row:1/cell:1","row_span":2,"column_span":2}}"#
                )],
            ),
        ];
        if let Some(at) = first_merged(&shown) {
            split += 1;
            suites.push((
                "cell.split",
                ModeClass::OnlyDirect,
                vec![format!(r#"{{"op":"cell.split","at":"{at}"}}"#)],
            ));
        }
        for (name, class, ops) in suites {
            table_suite(name, class, &ops).check(input);
        }
    });
    assert!(split > 0, "no input has a merged cell");
}

/// The sequencing law of the insertions: rows or columns inserted and
/// deleted again in one plan write nothing.
#[test]
fn table_structure_inverse() {
    let mut checked = 0;
    each_table_input(|input, _| {
        let units = input_units(input);
        let Some((tb, _)) = units.tables.first() else {
            return;
        };
        let rows = format!(
            r#"[{{"op":"row.insert","at":"{tb}/row:1","position":"after","count":2}},{{"op":"row.delete","at":"{tb}/row:2","count":2}}]"#
        );
        let columns = format!(
            r#"[{{"op":"column.insert","at":"{tb}/column:1","position":"before","count":1}},{{"op":"column.delete","at":"{tb}/column:1","count":1}}]"#
        );
        for (mode, ops) in [
            (laws::TRACK, &rows),
            (laws::DIRECT, &rows),
            (laws::DIRECT, &columns),
        ] {
            let doc = private(input);
            match run_plan(&doc.path, &doc.path, mode, ops) {
                Err(e) if refusal(&e).is_some() => continue,
                r => r.unwrap_or_else(|e| panic!("{input} {mode}: {e}")),
            }
            checked += 1;
            assert!(
                read_file(&doc.path) == read_file(input),
                "{input} {mode}: {ops} wrote the file"
            );
        }
    });
    assert!(checked > 0, "every inverse plan was refused");
}

/// table.insert's change-mode law (direct is accept-all of the tracked
/// output, reject-all leaves the input) after the first and before the last
/// body paragraph of every law input, with cell content and a later
/// operation on a cell alias.
#[test]
fn insert_table_mode_laws() {
    each_table_input(|input, _| {
        let ids = body_paragraph_ids(input);
        let (Some(first), Some(last)) = (ids.first(), ids.last()) else {
            return;
        };
        let after = [
            format!(
                r#"{{"op":"table.insert","at":"{first}","position":"after","rows":2,"columns":3,"cells":[["one","<b>two</b>"],["","","<i>six</i>"]],"as":"t"}}"#
            ),
            r#"{"op":"paragraph.format","at":"$t/row:1/cell:2","alignment":"center"}"#.to_string(),
        ];
        table_suite("table.insert", ModeClass::AcceptAuthored, &after).check(input);
        let before = [format!(
            r#"{{"op":"table.insert","at":"{last}","position":"before","rows":1,"columns":1}}"#
        )];
        table_suite("table.insert before", ModeClass::AcceptAuthored, &before).check(input);
        let header = [format!(
            r#"{{"op":"table.insert","at":"{first}","position":"after","cells":[["one","two"],["three"]],"column_widths":[72,144.5],"header":true}}"#
        )];
        table_suite("table.insert header", ModeClass::AcceptAuthored, &header).check(input);
    });
}

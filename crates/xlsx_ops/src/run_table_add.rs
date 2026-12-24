use crate::*;
use gostd::strings::equal_fold;
use std::collections::BTreeMap;
use std::rc::Rc;
use xlsx_edit::{EditCell, SheetKind, TableRef};
use xlsx_sheet::SheetBox;

/// TableAdd is table.add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TableAdd {
    #[tag(
        json = "at",
        doc = "The table's range, its header row first: Budget!A1:D10."
    )]
    pub at: RangeAddress,
    #[tag(
        json = "name",
        doc = "The table's name, unique in the workbook among tables and defined names (ignoring case): starts with a letter, _ or \\; letters, digits, _ and . after; not a cell reference; at most 255 characters."
    )]
    pub name: String,
    #[tag(
        json = "header",
        doc = "The first row holds the column names (default true): each header cell holds text, not empty, no two the same ignoring case. false: the table has no header row and no filter, and its columns are named Column1, Column2, ..."
    )]
    pub header: Option<bool>,
    #[tag(
        json = "style",
        doc = "The table style's name: the workbook's default table style, one of its own table styles, or one another table of the workbook uses (the built-in styles are not listed in the tool yet). Left out: the workbook's default table style, or none when the workbook names none."
    )]
    pub style: Option<String>,
    #[tag(
        json = "columns",
        doc = "The column names, as read lists them. With a header row they are the texts of its cells, and must be those; without one they name the columns, left out Column1, Column2, ..."
    )]
    pub columns: Option<Vec<String>>,
    #[tag(
        json = "id",
        doc = "The table's address, as read lists it: table: and the name. It adds nothing."
    )]
    pub id: Option<String>,
}

/// opTableAdd is table.add's entry in the operation table.
pub(crate) fn op_table_add() -> OpDef {
    OpDef {
        rules: table_add_rules(),
        refuses: vec![
        no("a name another table or a defined name has, ignoring case").at("name").detail("table Sales or name Sales"),
        no("a range that overlaps a table, merged cells, the sheet's filter, an array formula, a data table or a pivot table").detail("what it overlaps, such as merged cells Budget!A1:B2"),
        no("a header cell that is empty, holds a number, a boolean, an error, a date or a formula, or repeats another's name (ignoring case)").detail("header Budget!B1"),
        no("a style the workbook does not name (its default table style, its own table styles and those its tables use; the message lists them)").at("style").detail("style Name"),
        no("columns that are not the names in the header cells or, without a header row, are not one name a column, each its own").at("columns").detail("columns Item, Total"),
        no("a sheet other than a worksheet, or a Strict workbook"),
        no("merges, tables, pivot tables or table styles that cannot be read").unreadable(),
        CONTENT_TYPES,
    ],
        ..new_op::<TableAdd>(
            "table.add",
            "Makes a range an Excel table (a ListObject) with a header row of column names and a filter on it, as Excel's Format as Table does. The cells' values and formats are not changed. The table has no totals row. A table of that name at that range, with the same header and style, writes nothing.",
        )
    }
}

/// failed is an operation_failed at field with a detail.
fn failed(field: &str, msg: String, detail: String) -> gostd::Error {
    Rejection {
        detail,
        ..refuse(cli::CODE_OPERATION_FAILED, field, msg)
    }
    .into()
}

/// not_safe is the unreadable_target at at of a sheet with a fault the
/// checks cannot read past.
fn not_safe(s: &xlsx_edit::Sheet, detail: String) -> gostd::Error {
    let msg = format!(
        "{} cannot be edited safely",
        xlsx_model::sheet_id(&s.name())
    );
    Rejection {
        detail,
        ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
    }
    .into()
}

/// box_of is the cells of a range.
pub(crate) fn box_of(r: xlsx_formula::Range) -> SheetBox {
    let (r1, c1, r2, c2) = r.bounds();
    SheetBox { r1, c1, r2, c2 }
}

/// area_of is the address of b on sheet.
fn area_of(sheet: &str, b: SheetBox) -> String {
    xlsx_model::area(sheet, b.r1, b.c1, b.r2, b.c2)
}

impl TableAdd {
    /// check_columns is operation_failed at columns when they are given and
    /// not those the table has.
    fn check_columns(&self, have: &[String]) -> gostd::Result<()> {
        if self.columns.as_deref().is_none_or(|c| c == have) {
            return Ok(());
        }
        let list = have.join(", ");
        let msg = format!("the table's columns are named by its header cells: {list}");
        Err(failed("columns", msg, format!("columns {list}")))
    }
}

impl Spec for TableAdd {
    /// Run adds the table. A table with the name (ignoring case) at the same
    /// range of the same sheet, with the same header setting (and the same
    /// style when one is given) is already there: nothing is written. Then,
    /// before anything is written:
    ///
    ///   - not_found: the sheet; operation_failed at at: a sheet that is
    ///     not a worksheet, a Strict workbook, a range meeting another table
    ///     (detail the table), merged cells (detail "merged cells A1:B2"),
    ///     the sheet's filter (detail "auto_filter Budget!A1:C10"), a
    ///     multi-cell array formula or data table, or a pivot table's
    ///     location; a header cell CheckHeaders refuses (detail
    ///     "header Budget!B1"); operation_failed at name: another table or
    ///     a defined name with the name, ignoring case (detail "table T" or
    ///     "name T"); operation_failed at style: a style tableStyleNames
    ///     does not list; unreadable_target at at: a mergeCells, autoFilter
    ///     or pivot table the checks cannot read.
    ///   - The table part (TableXML; its id one past the largest id of the
    ///     package's table parts) is added beside the sheet with its
    ///     relationship (Sheet.AddTablePart), and the sheet's tableParts
    ///     gets its tablePart (TablePartsAdd).
    ///   - Changed: the table, as read lists it.
    fn run(&self, env: &Rc<Env>) -> gostd::Result<()> {
        let a = &self.at;
        let header = self.header.unwrap_or(true);
        let Some(ref_) = env.ws.sheet_ref(&a.sheet) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("the workbook has no sheet {}", a.sheet),
            )
            .into());
        };
        if ref_.kind != SheetKind::KindWorksheet {
            let msg = format!(
                "{} is not a worksheet; tables are on worksheets",
                xlsx_model::sheet_id(&ref_.name)
            );
            return Err(refuse(cli::CODE_OPERATION_FAILED, "at", msg).into());
        }
        let s = env.sheet(&ref_.name, "at")?;
        let box_ = SheetBox {
            r1: a.r1,
            c1: a.c1,
            r2: a.r2,
            c2: a.c2,
        };
        let book = survey_tables(env)?;
        if let Some(t) = book.tables.iter().find(|t| equal_fold(&t.name, &self.name)) {
            let at = box_of(t.ref_);
            let style = || book.styles.get(&t.part).map_or("", String::as_str);
            if equal_fold(&t.sheet, &ref_.name)
                && at == box_
                && (t.header_rows == 1) == header
                && self.style.as_deref().is_none_or(|s| s == style())
            {
                self.check_columns(&t.columns)?;
                return Ok(());
            }
            let msg = format!(
                "a table named {} exists ({}); table names are unique in the workbook, ignoring case",
                t.name,
                area_of(&t.sheet, at)
            );
            return Err(failed("name", msg, format!("table {}", t.name)));
        }
        let names = env
            .ws
            .defined_names()
            .map_err(|err| from_edit(err, "name"))?;
        if let Some(n) = names.iter().find(|n| equal_fold(&n.name, &self.name)) {
            let id = xlsx_model::name_id(&n.sheet, &n.name);
            let msg = format!(
                "the defined name {id} has the name; a table's name is unique among defined names, ignoring case"
            );
            return Err(failed("name", msg, format!("name {}", n.name)));
        }
        if s.strict() {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "at",
                "the tool does not add table parts to a Strict workbook",
            )
            .into());
        }
        table_room(env, &s, box_, &book)?;
        let (allowed, def) = table_style_names(env, &book)?;
        let style = match &self.style {
            None => def,
            Some(want) => match allowed.iter().find(|n| equal_fold(n, want)) {
                Some(n) => n.clone(),
                None => {
                    let list = if allowed.is_empty() {
                        "none".into()
                    } else {
                        allowed.join(", ")
                    };
                    let msg = format!(
                        "the workbook does not name the table style {want}; the styles it names: {list}"
                    );
                    return Err(failed("style", msg, format!("style {want}")));
                }
            },
        };
        let columns = if header {
            header_names(env, &s, box_)?
        } else {
            let width = box_.c2 - box_.c1 + 1;
            match &self.columns {
                Some(names) => given_columns(names, width)
                    .map_err(|(msg, detail)| failed("columns", msg, detail))?,
                None => generated_columns(width),
            }
        };
        self.check_columns(&columns)?;
        let spec = TableSpec {
            ns: s.namespace(),
            id: book.max_id.wrapping_add(1),
            name: self.name.clone(),
            box_,
            header,
            columns,
            style,
        };
        let text = table_xml(&spec).map_err(|err| {
            refuse(
                cli::CODE_OPERATION_FAILED,
                "at",
                format!("the table cannot be written: {err}"),
            )
        })?;
        let (_, rid) = s.add_table_part(&text)?;
        let cur = s
            .element("tableParts")
            .map_err(|err| from_edit(err, "at"))?
            .unwrap_or_default();
        let root = format!("<w{}>", s.root_declarations());
        let out = table_parts_add(&cur, &s.prefix(), &root, &rid)
            .map_err(|err| not_safe(&s, format!("its tableParts cannot be read: {err}")))?;
        s.set_element("tableParts", &out)?;
        env.changed_table(&s.name(), &self.name);
        Ok(())
    }
}

/// bookTables is what table.add and table.delete read of the workbook's
/// tables: every table of every worksheet (edit.Workspace.Tables), the
/// largest table@id of the package's table parts (0 for none), and each
/// table part's tableStyleInfo@name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BookTables {
    pub(crate) tables: Vec<TableRef>,
    pub(crate) max_id: i64,
    pub(crate) styles: BTreeMap<String, String>,
}

/// surveyTables reads the workbook's tables. A worksheet whose
/// relationships cannot be read is unreadable_target at at (a table on
/// it could have the name); a table part that does not parse is left
/// out (contract section 10: its id and name are the input's defect).
pub(crate) fn survey_tables(env: &Env) -> gostd::Result<BookTables> {
    let mut b = BookTables::default();
    for sr in env.ws.sheets() {
        if sr.kind == SheetKind::KindWorksheet && !sr.part.is_empty() {
            b.tables.extend(
                env.ws
                    .tables(&sr.name)
                    .map_err(|err| from_edit(err, "at"))?,
            );
        }
    }
    for p in env.ws.parts_of_type(TABLE_CONTENT_TYPE)? {
        let Some(root) = env.ws.small_tree(&p).ok().and_then(|doc| doc.root()) else {
            continue;
        };
        if let Some(n) = root.attr("id").and_then(|v| xlsx_sml::parse_index(&v)) {
            b.max_id = b.max_id.max(n);
        }
        if let Some(v) = root
            .child(root.space(), "tableStyleInfo")
            .and_then(|si| si.attr("name"))
        {
            b.styles.insert(p, v.into_owned());
        }
    }
    Ok(b)
}

/// tableRoom refuses a new table on s at box when the range meets
/// another table of the sheet, merged cells, the sheet's filter, a
/// multi-cell array formula or data table, or a pivot table's location.
pub(crate) fn table_room(
    env: &Env,
    s: &xlsx_edit::Sheet,
    box_: SheetBox,
    book: &BookTables,
) -> gostd::Result<()> {
    let refused =
        |msg: String, detail: String| Err(failed("at", format!("the range {msg}"), detail));
    let name = s.name();
    if let Some(t) = book
        .tables
        .iter()
        .find(|t| equal_fold(&t.sheet, &name) && box_.meets(box_of(t.ref_)))
    {
        return refused(
            format!("overlaps the table {}", t.name),
            format!("table {}", t.name),
        );
    }
    if let Some(xml) = s
        .element("mergeCells")
        .map_err(|err| from_edit(err, "at"))?
    {
        let list = xlsx_sheet::merges(&xml)
            .map_err(|err| not_safe(s, format!("its mergeCells cannot be read: {err}")))?;
        if let Some(m) = list
            .cells
            .iter()
            .map(|m| box_of(m.area))
            .find(|m| box_.meets(*m))
        {
            let at = area_of(&name, m);
            return refused(
                format!("overlaps merged cells {at}; a table has none"),
                format!("merged cells {at}"),
            );
        }
    }
    if let Some((_, f)) = sheet_auto_filter(s)?
        && (!f.ref_ok || box_.meets(f.box_))
    {
        let at = filter_at(&name, &f);
        let msg = format!(
            "overlaps the sheet's filter at {at}; a table has a filter of its own (range.delete_auto_filter removes the sheet's)"
        );
        return refused(msg, format!("auto_filter {at}"));
    }
    for an in s.anchors().iter() {
        let b = box_of(an.ref_);
        if (b.r1 != b.r2 || b.c1 != b.c2) && box_.meets(b) {
            let kind = if an.type_ == xlsx_sheet::FormulaType::DataTable {
                "a data table"
            } else {
                "an array formula"
            };
            let at = area_of(&name, b);
            return refused(format!("overlaps {kind} at {at}"), format!("{kind} {at}"));
        }
    }
    let pivots = s
        .rel_parts(PIVOT_TABLE_REL)
        .map_err(|err| not_safe(s, format!("its relationships cannot be read: {err}")))?;
    for p in pivots {
        let loc = pivot_location(env, &p.part).map_err(|err| {
            let msg = format!("the pivot table {} on the sheet cannot be read", p.part);
            Rejection {
                detail: err.to_string(),
                ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
            }
        })?;
        if box_.meets(loc) {
            let at = area_of(&name, loc);
            return refused(
                format!("overlaps a pivot table at {at}"),
                format!("pivot table {at}"),
            );
        }
    }
    Ok(())
}

/// pivotLocation reads a pivot table part's location@ref.
pub(crate) fn pivot_location(env: &Env, part: &str) -> gostd::Result<SheetBox> {
    let loc = env
        .ws
        .small_tree(part)?
        .root()
        .and_then(|root| root.child(root.space(), "location"));
    let area = loc
        .and_then(|loc| loc.attr("ref"))
        .and_then(|v| xlsx_formula::parse_area(&v));
    area.map(box_of).ok_or_else(err_no_location)
}

/// headerNames reads the header row of a new table at box on s (one
/// scan of the row, Sheet.Each) and returns its column names
/// (CheckHeaders). A shared string that cannot be read is
/// unreadable_target at at.
pub(crate) fn header_names(
    env: &Env,
    s: &xlsx_edit::Sheet,
    box_: SheetBox,
) -> gostd::Result<Vec<String>> {
    let mut cells = BTreeMap::new();
    let mut sst = None;
    let name = s.name();
    let mut read = |c: &EditCell| {
        let unreadable = |detail: String| {
            gostd::Error::of(xlsx_edit::Unreadable {
                target: xlsx_model::cell(&name, c.row, c.col),
                detail,
            })
        };
        let r = &c.raw;
        let content: std::result::Result<String, &str> = match r.t.as_str() {
            _ if r.f.present => Err("a formula"),
            "s" if r.has_v => {
                let i = gostd::strconv::atoi(&r.v)
                    .ok()
                    .filter(|i| *i >= 0)
                    .ok_or_else(|| unreadable("invalid shared string index".into()))?;
                if sst.is_none() {
                    sst = env.ws.sst()?;
                }
                let sst = sst
                    .as_ref()
                    .ok_or_else(|| unreadable("shared strings are missing".into()))?;
                Ok(sst.text(i).map_err(|err| unreadable(err.to_string()))?)
            }
            "inlineStr" if r.has_is => Ok(xlsx_sml::unescape_x(&r.is).into_owned()),
            "str" if r.has_v => Ok(xlsx_sml::unescape_x(&r.v).into_owned()),
            "s" | "inlineStr" | "str" => Err("empty"),
            _ if !r.has_v => Err("empty"),
            "b" => Err("a boolean"),
            "e" => Err("an error"),
            "d" => Err("a date"),
            _ => Err("a number"),
        };
        let h = match content {
            Ok(text) => HeaderCell {
                col: c.col,
                text,
                ok: true,
                kind: String::new(),
            },
            Err(kind) => HeaderCell {
                col: c.col,
                kind: kind.into(),
                ..Default::default()
            },
        };
        cells.insert(c.col, h);
        Ok(())
    };
    s.each(box_.r1, box_.c1, box_.r1, box_.c2, &mut read)
        .map_err(|err| from_edit(err, "at"))?;
    check_headers(&name, box_.r1, box_.c1, box_.c2, &cells)
}

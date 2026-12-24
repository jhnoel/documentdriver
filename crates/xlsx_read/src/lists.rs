use crate::*;
use gostd::{Result, strings};

/// NamesResult is `xlsx read <file> --kind names`: the defined names, as the
/// workbook summary lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct NamesResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "names")]
    pub names: Vec<NameEntry>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

/// TablesResult is `xlsx read <file> --kind tables`: the tables, as the
/// workbook summary lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct TablesResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "tables")]
    pub tables: Vec<TableEntry>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

/// StylesResult is `xlsx read <file> --kind styles`: what `--detail styles`
/// adds to a sheet's cells, for every worksheet.
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub struct StylesResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "styles")]
    pub styles: Vec<StyleRegion>,
    #[tag(json = "columns")]
    pub columns: Vec<ColumnEntry>,
    #[tag(json = "rows")]
    pub rows: Vec<RowEntry>,
    /// Truncated is what of a sheet is left to read (with --detail styles)
    /// when the limit cut the read; the sheets after it are not read.
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<cli::Truncated>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

impl TableEntry {
    /// of is the entry of t.
    pub(crate) fn of(t: Table) -> TableEntry {
        TableEntry {
            id: xlsx_model::table_id(&t.name),
            at: xlsx_model::qualified(&t.sheet, t.ref_),
            name: t.name,
            header: t.header_rows > 0,
            style: t.style,
            columns: t.columns,
        }
    }
}

impl Book {
    /// name_entry is the entry of the defined name n; one whose sheet scope
    /// does not exist has a note.
    pub(crate) fn name_entry(&self, n: &DefinedName) -> NameEntry {
        let mut e = NameEntry {
            name: n.name.clone(),
            refers_to: format!("={}", xlsx_formula::display(&n.text)),
            hidden: n.hidden,
            ..NameEntry::default()
        };
        match n.local {
            -1 => {
                e.id = xlsx_model::name_id("", &n.name);
                e.scope = "workbook".into();
            }
            -2 => self.notes.add(
                xlsx_model::NOTE_NAME,
                &format!("name:{}", n.name),
                "the name's sheet scope does not exist",
            ),
            _ => {
                e.scope = self.sheet_of(n);
                let sheet = e.scope.strip_prefix("sheet:").unwrap_or_default();
                e.id = xlsx_model::name_id(sheet, &n.name);
            }
        }
        e
    }

    /// only is the sheets a list narrowed to the sheet named name ("" for
    /// all) reads; an unknown one is not_found at --sheet.
    fn only(&self, name: &str) -> Result<Vec<&SheetInfo>> {
        let found: Vec<&SheetInfo> = (self.sheets.iter())
            .filter(|sh| name.is_empty() || strings::equal_fold(&sh.name, name))
            .collect();
        if found.is_empty() && !name.is_empty() {
            return Err(not_found("--sheet", &format!("sheet {name}")));
        }
        Ok(found)
    }
}

/// names is `--kind names`: every defined name, hidden ones too, in stored
/// order; with sheet, those scoped to it.
pub fn names(
    input: &(impl opc::Input + ?Sized),
    sheet: &str,
    opt: &Options,
) -> Result<NamesResult> {
    let b = open_book(&input.shared(), opt)?;
    let read = || {
        let only = b.only(sheet)?;
        let scopes: Vec<String> = only
            .iter()
            .map(|sh| xlsx_model::sheet_id(&sh.name))
            .collect();
        let mut names: Vec<NameEntry> = b.names.iter().map(|n| b.name_entry(n)).collect();
        if !sheet.is_empty() {
            names.retain(|n| scopes.contains(&n.scope));
        }
        Ok(NamesResult {
            base: b.base.clone(),
            names,
            notes: b.notes.list(),
        })
    };
    let res = read();
    let limits = b.err().map_err(over_limit);
    b.close();
    limits.and(res)
}

/// tables is `--kind tables`: every table, or those of sheet, in sheet order.
pub fn tables(
    input: &(impl opc::Input + ?Sized),
    sheet: &str,
    opt: &Options,
) -> Result<TablesResult> {
    let b = open_book(&input.shared(), opt)?;
    let read = || {
        let tables = (b.only(sheet)?.into_iter())
            .flat_map(|sh| b.tables(Some(sh)))
            .map(TableEntry::of)
            .collect();
        Ok(TablesResult {
            base: b.base.clone(),
            tables,
            notes: b.notes.list(),
        })
    };
    let res = read();
    let limits = b.err().map_err(over_limit);
    b.close();
    limits.and(res)
}

/// styles is `--kind styles`: the formats of the stored cells of every
/// worksheet, or of sheet, and the widths and heights set by hand, as
/// read_cells gives them with styles. It reads at most limit cells (0: no
/// limit). A sheet that cannot be read is left out with a note, but for one
/// asked for.
pub fn styles(
    input: &(impl opc::Input + ?Sized),
    sheet: &str,
    limit: i64,
    opt: &Options,
) -> Result<StylesResult> {
    let b = open_book(&input.shared(), opt)?;
    let read = || {
        let mut res = StylesResult {
            base: b.base.clone(),
            ..StylesResult::default()
        };
        let mut left = limit;
        for sh in b.only(sheet)? {
            if sh.kind != SheetKind::Worksheet {
                continue;
            }
            let id = xlsx_model::sheet_id(&sh.name);
            if limit > 0 && left == 0 {
                res.truncated = Some(cli::Truncated::next(&id));
                break;
            }
            let req = CellsRequest {
                sheet: id.clone(),
                view: xlsx_model::VIEW_VALUES,
                limit: left,
                styles: true,
                ..CellsRequest::default()
            };
            let read = match read_cells(&b, &req, opt) {
                Ok(read) => read,
                Err(err) if !sheet.is_empty() || b.err().is_err() => return Err(err),
                Err(_) => {
                    b.notes.add(
                        xlsx_model::NOTE_SHEET,
                        &id,
                        "the sheet cannot be read; its styles are left out",
                    );
                    continue;
                }
            };
            left = (left - read.cells.len() as i64).max(0);
            res.styles.extend(read.styles.unwrap_or_default());
            res.columns.extend(read.columns.unwrap_or_default());
            res.rows.extend(read.rows.unwrap_or_default());
            if read.truncated.is_some() {
                res.truncated = read.truncated;
                break;
            }
        }
        // What the cells hold is not shown, so what is wrong with it is not
        // told, nor where each sheet's own cut is.
        let told = [
            xlsx_model::NOTE_STYLE,
            xlsx_model::NOTE_SHEET,
            xlsx_model::NOTE_PART,
        ];
        res.notes = b.notes.list();
        res.notes.retain(|n| told.contains(&n.kind.as_str()));
        if let Some(cli::Truncated { next, .. }) = &res.truncated {
            res.notes.push(xlsx_model::Note {
                kind: xlsx_model::NOTE_TRUNCATED.into(),
                at: next.clone(),
                reason: "read stopped at --limit cells: the rest of this sheet and the sheets after it are not read; --kind styles --sheet reads one".into(),
            });
        }
        Ok(res)
    };
    let res = read();
    let limits = b.err().map_err(over_limit);
    b.close();
    limits.and(res)
}

use crate::*;
use casefold::simple;
use gostd::Result;
use gostd::json::RawMessage;
use gostd::strings::equal_fold;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use xlsx_model::{REF_NAME, REF_TABLE, Ref, parse_ref};
use xlsx_ops::{Unit, UnitKind};
use xlsx_read::{
    BookReader, CellsReader, CellsRequest, DEFAULT_LIMIT, NameEntry, Options as ReadOptions,
    RangesRequest, SheetEntry, TableEntry, WorkbookResult,
};

/// read_options are the options of apply's read-backs, which show no base.
fn read_options() -> ReadOptions {
    ReadOptions {
        skip_base: true,
        ..ReadOptions::default()
    }
}

/// finishUnits fills res.Changed from res.Units, read back from data (the
/// package as the plan leaves it): a range as {"id", "cells"} with cells
/// as read --range shows them in the cells view (at most read.DefaultLimit
/// cells; a cut range adds read's "truncated"); a sheet as {"id",
/// "formulas_adjusted"}; a name as {"id"} and read --kind names' entry
/// fields; a table as {"id"} and read's tables entry fields; with
/// res.ChangedIDs beside res.Changed as each unit's id.
/// A unit read cannot show (a range on a sheet the plan later
/// deleted, a name a later op deleted) is left out. The workbook is read
/// once for names and tables and once for the ranges (CellsReader::ranges:
/// one scan of each sheet for all its ranges, up to their last row, lexing
/// the rows after it, since the gate has scanned the output in full).
pub(crate) fn finish_units(res: &mut ApplyResult, data: &Rc<Vec<u8>>) -> Result<()> {
    res.changed = Vec::with_capacity(res.units.len());
    res.changed_ids = Vec::with_capacity(res.units.len());
    let read = OnceCell::new();
    let opt = read_options();
    let ranges = CellsReader::new(data, &opt);
    let book = || -> Result<&WorkbookResult> {
        if let Some(wb) = read.get() {
            return Ok(wb);
        }
        let wb = xlsx_read::workbook(data, &opt)?;
        Ok(read.get_or_init(|| wb))
    };
    let mut names = None;
    let mut shown_ranges: Vec<Option<RawMessage>> = vec![None; res.units.len()];
    let is_range = |&i: &usize| res.units[i].kind == UnitKind::UnitRange;
    let places: Vec<usize> = (0..res.units.len()).filter(is_range).collect();
    let ids: Vec<&str> = places.iter().map(|&i| res.units[i].id.as_str()).collect();
    ranges.ranges(
        &ids,
        RangesRequest {
            limit: DEFAULT_LIMIT,
            hyperlinks: false,
        },
        |i, read| {
            if let Ok(c) = read {
                let unit = RangeUnit {
                    id: ids[i].into(),
                    cells: c.cells,
                    truncated: c.truncated,
                };
                shown_ranges[places[i]] = Some(RawMessage(cli::marshal(&unit)?));
            }
            Ok(())
        },
    )?;
    drop(ranges);
    for (u, range) in res.units.iter().zip(shown_ranges) {
        let id = u.id.clone();
        let shown = match u.kind {
            UnitKind::UnitRange => {
                let Some(shown) = range else {
                    continue;
                };
                shown.0
            }
            UnitKind::UnitSheet => cli::marshal(&SheetUnit {
                id,
                formulas_adjusted: u.formulas_adjusted,
            })?,
            UnitKind::UnitName => {
                let names = match &mut names {
                    Some(names) => names,
                    none => none.insert(name_index(&book()?.names)),
                };
                let Some(e) = find_name(names, &u.id) else {
                    continue;
                };
                cli::marshal(&NameUnit {
                    id,
                    name_entry: e.clone(),
                })?
            }
            UnitKind::UnitTable => {
                let Some(t) = find_table(&book()?.tables, &u.id) else {
                    continue;
                };
                cli::marshal(&TableUnit {
                    id,
                    table_entry: t.clone(),
                })?
            }
        };
        res.changed.push(RawMessage(shown));
        res.changed_ids.push(u.id.clone());
    }
    Ok(())
}

#[derive(Clone, godrive::ToJson)]
pub(crate) struct RangeUnit {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "cells")]
    pub cells: Rc<xlsx_read::CellMap>,
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<xlsx_read::Truncated>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct SheetUnit {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "formulas_adjusted")]
    pub formulas_adjusted: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct TableUnit {
    #[tag(json = "id")]
    pub id: String,
    #[tag(embed)]
    pub table_entry: xlsx_read::TableEntry,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct NameUnit {
    #[tag(json = "id")]
    pub id: String,
    #[tag(embed)]
    pub name_entry: xlsx_read::NameEntry,
}

/// nameKey is a defined name's lookup key: the simple case folds of its
/// name and of its scope ("workbook" or a sheet address), equal exactly
/// when strings.EqualFold says both are.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NameKey {
    pub(crate) name: String,
    pub(crate) scope: String,
}

/// nameIndex maps the entries of names by nameKey, the first entry of a
/// key winning (as a scan in order finds it), so that each changed
/// name is one lookup, not a scan of every name.
pub(crate) fn name_index(names: &[NameEntry]) -> HashMap<NameKey, &NameEntry> {
    let mut m = HashMap::with_capacity(names.len());
    for n in names {
        m.entry(NameKey {
            name: simple(&n.name),
            scope: simple(&n.scope),
        })
        .or_insert(n);
    }
    m
}

/// findName finds the entry of name address id ("name:Tax" for workbook
/// scope, "name:Budget!Local" for sheet scope; names match ignoring
/// case) in names (nameIndex). The id is parsed with model.ParseRef,
/// which splits at the last "!" outside quotes, so a sheet name holding
/// a quoted "!" is read back as written.
pub(crate) fn find_name<'a>(
    names: &HashMap<NameKey, &'a NameEntry>,
    id: &str,
) -> Option<&'a NameEntry> {
    let r = parse_ref(id).ok().filter(|r| r.kind == REF_NAME)?;
    let scope = if r.sheet.is_empty() {
        "workbook".into()
    } else {
        xlsx_model::sheet_id(&r.sheet)
    };
    names
        .get(&NameKey {
            name: simple(&r.name),
            scope: simple(&scope),
        })
        .copied()
}

/// find_table finds the entry of table address id ("table:T1"; names
/// match ignoring case) in tables.
pub(crate) fn find_table<'a>(tables: &'a [TableEntry], id: &str) -> Option<&'a TableEntry> {
    tables
        .iter()
        .find(|t| equal_fold(&xlsx_model::table_id(&t.name), id))
}

/// keep_changed keeps the entries of res.changed (and res.changed_ids)
/// that keep holds of, given the id and the JSON of each.
fn keep_changed(
    res: &mut ApplyResult,
    mut keep: impl FnMut(&str, &[u8]) -> Result<bool>,
) -> Result<()> {
    let (ids, changed) = (
        std::mem::take(&mut res.changed_ids),
        std::mem::take(&mut res.changed),
    );
    for (id, shown) in ids.into_iter().zip(changed) {
        if keep(&id, &shown.0)? {
            res.changed_ids.push(id);
            res.changed.push(shown);
        }
    }
    Ok(())
}

/// dropUnread removes from res.Changed (and res.ChangedIDs) every table
/// and name the plan deleted and made again (remade, outputLacks's keys)
/// that read shows in input exactly as the output shows it (R1: changed
/// lists what the input lacked or reads differently). The input's
/// summary is read only when changed holds such a unit.
pub(crate) fn drop_unread(
    res: &mut ApplyResult,
    input: &Rc<Vec<u8>>,
    remade: &BTreeSet<String>,
) -> Result<()> {
    let key = |id: &str| -> Option<Ref> {
        let r = parse_ref(id).ok()?;
        ((r.kind == REF_TABLE || r.kind == REF_NAME)
            && remade.contains(&unit_key(r.kind, &r.sheet, &r.name)))
        .then_some(r)
    };
    if !res.changed_ids.iter().any(|id| key(id).is_some()) {
        return Ok(());
    }
    let wb = xlsx_read::workbook(input, &read_options())?;
    let names = name_index(&wb.names);
    keep_changed(res, |id, shown| {
        let was = match key(id) {
            Some(r) if r.kind == REF_TABLE => find_table(&wb.tables, id).map(|t| {
                cli::marshal(&TableUnit {
                    id: id.into(),
                    table_entry: t.clone(),
                })
            }),
            Some(_) => find_name(&names, id).map(|e| {
                cli::marshal(&NameUnit {
                    id: id.into(),
                    name_entry: e.clone(),
                })
            }),
            None => None,
        };
        Ok(was.transpose()?.is_none_or(|was| was != shown))
    })
}

/// withMoved returns remade (outputLacks's keys) with the key of every
/// table and name unit in units added, for dropUnread: in a plan that
/// shifts rows or columns or renames a sheet, a table or name an op
/// moved may read as the input did by the end (moved and moved back),
/// and R1 lists only what reads differently.
pub(crate) fn with_moved(mut remade: BTreeSet<String>, units: &[Unit]) -> BTreeSet<String> {
    let units = units
        .iter()
        .filter(|u| matches!(u.kind, UnitKind::UnitTable | UnitKind::UnitName));
    let refs = units
        .filter_map(|u| parse_ref(&u.id).ok())
        .filter(|r| r.kind == REF_TABLE || r.kind == REF_NAME);
    remade.extend(refs.map(|r| unit_key(r.kind, &r.sheet, &r.name)));
    remade
}

/// dropSameReads removes from res.Changed (and res.ChangedIDs) every unit
/// a later op of the plan may have put back that read shows in input
/// exactly as in output (R1: changed lists what the input lacked or reads
/// differently): a range listed only for a hyperlink location
/// (ops.Unit.Link), compared by its cells and hyperlinks (linkRange),
/// and a sheet, compared by everything read shows of it (sheetRead). A
/// sheet renamed there and back, or whose references to such a sheet
/// were rewritten there and back, reads as it did. Only those units are
/// read, each once in each package; a unit either package cannot show
/// reads differently.
pub(crate) fn drop_same_reads(
    res: &mut ApplyResult,
    input: &Rc<Vec<u8>>,
    output: &Rc<Vec<u8>>,
) -> Result<()> {
    let units = res
        .units
        .iter()
        .filter(|u| u.kind == UnitKind::UnitRange && u.link || u.kind == UnitKind::UnitSheet);
    let kinds: HashMap<String, UnitKind> = units.map(|u| (u.id.clone(), u.kind)).collect();
    if kinds.is_empty() {
        return Ok(());
    }
    let links: Vec<&str> = res
        .changed_ids
        .iter()
        .map(String::as_str)
        .filter(|id| kinds.get(*id) == Some(&UnitKind::UnitRange))
        .collect();
    let (was_links, now_links) = (shown_links(input, &links)?, shown_links(output, &links)?);
    let mut same_links = was_links
        .iter()
        .zip(&now_links)
        .map(|(a, b)| a.is_some() && a == b);
    let sheets: Vec<&str> = res
        .changed_ids
        .iter()
        .map(String::as_str)
        .filter(|id| kinds.get(*id) == Some(&UnitKind::UnitSheet))
        .collect();
    let (was, now) = (
        shown_sheets(input, &sheets)?,
        shown_sheets(output, &sheets)?,
    );
    let mut same_sheets = was.iter().zip(&now).map(|(a, b)| a.is_some() && a == b);
    keep_changed(res, |id, _| {
        Ok(match kinds.get(id) {
            None => true,
            Some(UnitKind::UnitRange) => !same_links.next().unwrap_or_default(),
            Some(_) => !same_sheets.next().unwrap_or_default(),
        })
    })
}

/// shown_links returns, for each range of ids, the hash of what read shows
/// in data of its cells and hyperlinks (linkRange), and None when it cannot
/// show it (a range on a sheet data lacks).
fn shown_links(data: &Rc<Vec<u8>>, ids: &[&str]) -> Result<Vec<Option<String>>> {
    let mut shown = vec![None; ids.len()];
    let opt = read_options();
    let req = RangesRequest {
        limit: DEFAULT_LIMIT,
        hyperlinks: true,
    };
    CellsReader::new(data, &opt).ranges(ids, req, |i, read| {
        if let Ok(c) = read {
            let range = LinkRange {
                cells: c.cells,
                truncated: c.truncated,
                hyperlinks: c.hyperlinks,
            };
            shown[i] = Some(cli::hash(&cli::marshal(&range)?));
        }
        Ok(())
    })?;
    Ok(shown)
}

/// shown_sheets returns, for each sheet of ids, the hash of what read shows
/// of it in data (sheetRead), and None when it cannot show it (a sheet data
/// lacks or cannot read). It opens the package once, beside its summary,
/// and holds one sheet of it at a time.
fn shown_sheets(data: &Rc<Vec<u8>>, ids: &[&str]) -> Result<Vec<Option<String>>> {
    let mut shown = vec![None; ids.len()];
    if ids.is_empty() {
        return Ok(shown);
    }
    let opt = read_options();
    let Ok(wb) = xlsx_read::workbook(data, &opt) else {
        return Ok(shown); // an unreadable package reads differently
    };
    let mut entries = HashMap::new();
    for e in &wb.sheets {
        entries.entry(e.id.as_str()).or_insert(e);
    }
    let mut book = BookReader::new(data, &opt);
    for (id, shown) in ids.iter().zip(&mut shown) {
        if let Some(sheet) = entries.get(id).and_then(|e| read_sheet(&mut book, e)) {
            *shown = Some(cli::hash(&cli::marshal(&sheet)?));
        }
    }
    Ok(shown)
}

/// read_sheet returns sheetRead of the sheet of summary entry e in book's
/// package, and None when it cannot be read.
fn read_sheet(book: &mut BookReader, e: &SheetEntry) -> Option<SheetRead> {
    let req = CellsRequest {
        sheet: e.id.clone(),
        styles: true,
        ..Default::default()
    };
    let mut cells = book.cells(&req).ok()?;
    cells.values_stale = false; // the package's, not the sheet's; so is base, which is not read
    let cm = book.comments(&e.name).ok()?;
    Some(SheetRead {
        entry: e.clone(),
        cells: Some(cells),
        comments: cm.comments,
        comment_notes: cm.notes,
    })
}

/// linkRange is what dropSameReads compares of a range listed for a
/// hyperlink location: what read --range shows of its cells and its
/// hyperlinks.
#[derive(Clone, godrive::ToJson)]
pub(crate) struct LinkRange {
    #[tag(json = "cells")]
    pub cells: Rc<xlsx_read::CellMap>,
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<xlsx_read::Truncated>,
    #[tag(json = "hyperlinks")]
    pub hyperlinks: Vec<xlsx_read::HyperlinkEntry>,
}

/// sheetRead is what dropSameReads compares of a sheet: its summary
/// entry, read --sheet with --detail styles and no limit (without the
/// package's base and values_stale), and read --kind comments --sheet.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct SheetRead {
    #[tag(json = "entry")]
    pub entry: xlsx_read::SheetEntry,
    #[tag(json = "cells")]
    pub cells: Option<xlsx_read::CellsResult>,
    #[tag(json = "comments")]
    pub comments: Vec<xlsx_read::CommentEntry>,
    #[tag(json = "comment_notes")]
    pub comment_notes: Vec<xlsx_model::Note>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: &str, scope: &str, refers_to: &str) -> NameEntry {
        NameEntry {
            name: name.into(),
            scope: scope.into(),
            refers_to: refers_to.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_name_is_found_by_its_address() {
        let names = [
            name("Tax", "workbook", "=1"),
            name("TAX", "workbook", "=2"),
            name("Local", "sheet:It's! here", "=3"),
        ];
        let index = name_index(&names);
        let refers = |id: &str| find_name(&index, id).map(|e| e.refers_to.as_str());
        assert_eq!(
            refers("name:tax"),
            Some("=1"),
            "the first entry of a key wins"
        );
        assert_eq!(refers("name:'It''s! HERE'!local"), Some("=3"));
        assert_eq!(refers("name:Budget!Tax"), None);
        assert_eq!(refers("table:Tax"), None);
    }

    #[test]
    fn units_are_encoded_flat() {
        let table = TableEntry {
            name: "T1".into(),
            sheet: "sheet:A".into(),
            ref_: "A1:A2".into(),
            columns: vec!["a".into()],
        };
        let got = cli::marshal(&TableUnit {
            id: "table:T1".into(),
            table_entry: table,
        })
        .unwrap();
        assert_eq!(
            String::from_utf8(got).unwrap(),
            r#"{"id":"table:T1","name":"T1","sheet":"sheet:A","ref":"A1:A2","columns":["a"]}"#
        );
        let got = cli::marshal(&NameUnit {
            id: "name:Tax".into(),
            name_entry: name("Tax", "workbook", "=1"),
        })
        .unwrap();
        assert_eq!(
            String::from_utf8(got).unwrap(),
            r#"{"id":"name:Tax","name":"Tax","scope":"workbook","refers_to":"=1"}"#
        );
    }

    #[test]
    fn moved_tables_and_names_are_compared() {
        let unit = |kind, id: &str| Unit {
            kind,
            id: id.into(),
            ..Unit::default()
        };
        let units = [
            unit(UnitKind::UnitTable, "table:T1"),
            unit(UnitKind::UnitName, "name:A!X"),
            unit(UnitKind::UnitSheet, "sheet:A"),
        ];
        let got = with_moved(["kept".to_string()].into(), &units);
        assert_eq!(
            got,
            [
                "kept".to_string(),
                unit_key(REF_TABLE, "", "T1"),
                unit_key(REF_NAME, "A", "X")
            ]
            .into()
        );
    }
}

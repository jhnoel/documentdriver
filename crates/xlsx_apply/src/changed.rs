use crate::*;
use casefold::simple;
use gostd::Result;
use gostd::json::RawMessage;
use gostd::strings::equal_fold;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use xlsx_model::{REF_NAME, REF_TABLE, Ref, Shows, parse_ref};
use xlsx_ops::{Lines, Unit, UnitKind};
use xlsx_read::{
    BookReader, CellsReader, CellsRequest, CommentEntry, DEFAULT_LIMIT, NameEntry,
    Options as ReadOptions, RangeRead, RangeRequest, SheetEntry, TableEntry, WorkbookResult,
};

/// read_options are the options of apply's read-backs, which show no base.
pub(crate) fn read_options() -> ReadOptions {
    ReadOptions {
        skip_base: true,
        ..ReadOptions::default()
    }
}

/// finishUnits fills res.Changed from res.Units, read back from data (the
/// package as the plan leaves it): a range as {"id", "cells"} with cells
/// as read --range shows them in the cells view (at most read.DefaultLimit
/// cells; a cut range adds read's "truncated") and the lists of read --range
/// the operations changed (Unit.Shows); a sheet as {"id"}, its entry in
/// read's summary and "formulas_adjusted"; a name as {"id"} and read
/// --kind names' entry fields; a table as {"id"} and read's tables entry
/// fields; the workbook's properties as {"id":"document"} and those of
/// read's that input has otherwise; a sheet or scoped name a rename moved has also "was" (Origins::was);
/// with res.ChangedIDs beside res.Changed as each unit's id. A range
/// inside another is part of that one's entry (join_ranges), and the entries are
/// in the document's order (Places).
/// A unit read cannot show (a range on a sheet the plan later
/// deleted, a name a later op deleted) is left out. The workbook is read
/// once for names and tables and once for the ranges (CellsReader::ranges:
/// one scan of each sheet for all its ranges, up to their last row, lexing
/// the rows after it, since the gate has scanned the output in full).
pub(crate) fn finish_units(
    res: &mut ApplyResult,
    data: &Rc<Vec<u8>>,
    input: &Rc<Vec<u8>>,
    org: &Origins,
) -> Result<()> {
    join_ranges(&mut res.units);
    let read = OnceCell::new();
    let opt = read_options();
    let book = || -> Result<&WorkbookResult> {
        if let Some(wb) = read.get() {
            return Ok(wb);
        }
        let wb = xlsx_read::workbook(data, &opt)?;
        Ok(read.get_or_init(|| wb))
    };
    let first = res.units.first().map(|u| u.sheet.clone());
    let elsewhere = |u: &Unit| u.kind != UnitKind::UnitRange || Some(&u.sheet) != first.as_ref();
    if res.units.len() > 1 {
        let wb = if res.units.iter().any(elsewhere) {
            Some(book()?)
        } else {
            None
        };
        let places = Places::new(wb);
        res.units.sort_by_cached_key(|u| places.of(&u.id));
    }
    res.changed = Vec::with_capacity(res.units.len());
    res.changed_ids = Vec::with_capacity(res.units.len());
    let ranges = CellsReader::new(data, &opt);
    let mut names = None;
    let mut shown_ranges: Vec<Option<RawMessage>> = vec![None; res.units.len()];
    let is_range = |&i: &usize| res.units[i].kind == UnitKind::UnitRange;
    let places: Vec<usize> = (0..res.units.len()).filter(is_range).collect();
    let request = |&i: &usize| RangeRequest {
        at: &res.units[i].id,
        shows: res.units[i].shows,
    };
    let asked: Vec<RangeRequest> = places.iter().map(request).collect();
    let comments = Comments::read(data, &opt, &res.units);
    ranges.ranges(&asked, DEFAULT_LIMIT, |i, read| {
        if let Ok(read) = read {
            let unit = &res.units[places[i]];
            let shown = RangeUnit::new(unit, read, &comments)?;
            shown_ranges[places[i]] = Some(RawMessage(cli::marshal(&shown)?));
        }
        Ok(())
    })?;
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
            UnitKind::UnitSheet => {
                let Some(entry) = book()?.sheets.iter().find(|e| e.id == id) else {
                    continue;
                };
                cli::marshal(&SheetUnit {
                    sheet_entry: entry.clone(),
                    was: org.was(&id).unwrap_or_default(),
                    formulas_adjusted: u.formulas_adjusted,
                })?
            }
            UnitKind::UnitName => {
                let names = match &mut names {
                    Some(names) => names,
                    none => none.insert(name_index(&book()?.names)),
                };
                let Some(e) = find_name(names, &u.id) else {
                    continue;
                };
                cli::marshal(&NameUnit {
                    was: org.was(&id).unwrap_or_default(),
                    id,
                    name_entry: e.clone(),
                })?
            }
            UnitKind::UnitDocument => {
                let was = xlsx_read::workbook(input, &opt)?.properties;
                let mut properties = book()?.properties.clone();
                // The time of the save is every changing plan's, not a change of this one.
                properties.retain(|k, v| *k != "modified" && was.get(k) != Some(v));
                if properties.is_empty() {
                    continue;
                }
                cli::marshal(&DocumentUnit { id, properties })?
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

/// join_ranges leaves out of units every range that lies inside another one
/// whose cells its entry shows whole, and lists there what the one left out
/// shows: so a cell set twice, or set and formatted with its range, is listed
/// once. A range reported only for a link (Unit.Link) joins only its like.
/// Ranges that overlap without one holding the other stay.
fn join_ranges(units: &mut Vec<Unit>) {
    let mut order: Vec<usize> = (0..units.len())
        .filter(|&i| units[i].kind == UnitKind::UnitRange && units[i].shows.has(Shows::CELLS))
        .collect();
    let area = |u: &Unit| (u.r2 - u.r1 + 1) * (u.c2 - u.c1 + 1);
    // In this order a range comes after every one that holds it.
    order.sort_by_cached_key(|&i| {
        let u = &units[i];
        (u.sheet.clone(), u.link, u.r1, -area(u), u.c1)
    });
    let mut gone = vec![false; units.len()];
    // The ranges that can still hold one that comes.
    let mut open: Vec<usize> = Vec::new();
    for i in order {
        let u = units[i].clone();
        open.retain(|&k| {
            let o = &units[k];
            o.sheet == u.sheet && o.link == u.link && o.r2 >= u.r1
        });
        let holds = |&&k: &&usize| {
            let o = &units[k];
            o.c1 <= u.c1 && u.c2 <= o.c2 && u.r2 <= o.r2
        };
        match open.iter().find(holds).copied() {
            Some(k) => {
                units[k].shows = units[k].shows.or(u.shows);
                gone[i] = true;
            }
            None if area(&u) > 1 && area(&u) <= DEFAULT_LIMIT => open.push(i),
            None => {}
        }
    }
    let mut gone = gone.into_iter();
    units.retain(|_| !gone.next().unwrap_or_default());
}

/// Comments are the comments of the sheets on which an operation changed one.
#[derive(Default)]
struct Comments(HashMap<String, Vec<(i64, i64, CommentEntry)>>);

impl Comments {
    /// read reads from data those of the sheets of units that show comments.
    /// A sheet whose comments cannot be read has none here.
    fn read(data: &Rc<Vec<u8>>, opt: &ReadOptions, units: &[Unit]) -> Comments {
        let mut found = Comments::default();
        let mut book = BookReader::new(data, opt);
        for u in units.iter().filter(|u| u.shows.has(Shows::COMMENTS)) {
            if found.0.contains_key(&u.sheet) {
                continue;
            }
            let read = book.comments(&u.sheet).map(|c| c.comments);
            let placed = read.unwrap_or_default().into_iter().filter_map(|c| {
                let r = parse_ref(&c.at).ok()?;
                let (row, col, ..) = r.range.bounds();
                Some((row, col, c))
            });
            let mut placed: Vec<_> = placed.collect();
            placed.sort_by_key(|&(row, col, _)| (row, col));
            found.0.insert(u.sheet.clone(), placed);
        }
        found
    }

    /// within are those on the cells of u.
    fn within(&self, u: &Unit) -> Vec<CommentEntry> {
        let Some(all) = self.0.get(&u.sheet) else {
            return Vec::new();
        };
        let from = all.partition_point(|c| c.0 < u.r1);
        let to = all.partition_point(|c| c.0 <= u.r2);
        let inside = all[from..to].iter().filter(|c| u.c1 <= c.1 && c.1 <= u.c2);
        inside.map(|c| c.2.clone()).collect()
    }
}

/// RangeUnit is the entry of a range: what of read --range its operations
/// changed. A list that is there and empty says that the range has none now.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct RangeUnit {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "cells,omitempty")]
    pub cells: Option<Rc<xlsx_read::CellMap>>,
    #[tag(json = "merges,omitempty")]
    pub merges: Option<Vec<String>>,
    #[tag(json = "hyperlinks,omitempty")]
    pub hyperlinks: Option<Vec<xlsx_read::HyperlinkEntry>>,
    #[tag(json = "validations,omitempty")]
    pub validations: Option<Vec<xlsx_read::ValidationEntry>>,
    #[tag(json = "conditional_formats,omitempty")]
    pub conditional_formats: Option<Vec<xlsx_read::CondFormatEntry>>,
    #[tag(json = "auto_filter,omitempty")]
    pub auto_filter: Option<RawMessage>,
    #[tag(json = "comments,omitempty")]
    pub comments: Option<Vec<CommentEntry>>,
    #[tag(json = "styles,omitempty")]
    pub styles: Option<Vec<xlsx_read::StyleRegion>>,
    #[tag(json = "columns,omitempty")]
    pub columns: Option<Vec<xlsx_read::ColumnEntry>>,
    #[tag(json = "rows,omitempty")]
    pub rows: Option<Vec<xlsx_read::RowEntry>>,
    #[tag(json = "hidden,omitempty")]
    pub hidden: Option<Vec<String>>,
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<cli::Truncated>,
}

impl RangeUnit {
    /// new is the entry of u, which read and comments show. A sheet whose
    /// filter went has an empty one, as the lists that are empty.
    fn new(u: &Unit, read: RangeRead, comments: &Comments) -> Result<RangeUnit> {
        let has = |shows| u.shows.has(shows);
        let sizes = |lines| has(Shows::SIZES) && u.lines == lines;
        let auto_filter = match &read.auto_filter {
            _ if !has(Shows::AUTO_FILTER) => None,
            Some(filter) => Some(cli::marshal(filter)?),
            None => Some("{}".into()),
        };
        Ok(RangeUnit {
            id: u.id.clone(),
            cells: has(Shows::CELLS).then_some(read.cells),
            merges: has(Shows::MERGES).then_some(read.merges),
            hyperlinks: has(Shows::HYPERLINKS).then_some(read.hyperlinks),
            validations: has(Shows::VALIDATIONS).then_some(read.validations),
            conditional_formats: has(Shows::CONDITIONAL_FORMATS)
                .then_some(read.conditional_formats),
            auto_filter: auto_filter.map(RawMessage),
            comments: has(Shows::COMMENTS).then(|| comments.within(u)),
            styles: has(Shows::STYLES).then_some(read.styles),
            columns: sizes(Lines::Columns).then_some(read.columns),
            rows: sizes(Lines::Rows).then_some(read.rows),
            hidden: has(Shows::SIZES).then_some(read.hidden),
            truncated: read.truncated,
        })
    }
}

/// SheetUnit is the entry of a sheet: read's, and how many of its formulas
/// were adjusted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct SheetUnit {
    #[tag(embed)]
    pub sheet_entry: SheetEntry,
    /// Was is the address the input had it at, when a rename changed it.
    #[tag(json = "was,omitempty")]
    pub was: String,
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
    /// Was is the address the input had it at, when a rename of its sheet
    /// changed it.
    #[tag(json = "was,omitempty")]
    pub was: String,
    #[tag(embed)]
    pub name_entry: xlsx_read::NameEntry,
}

/// DocumentUnit is the entry of the workbook's own settings: those that
/// changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub(crate) struct DocumentUnit {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "properties")]
    pub properties: std::collections::BTreeMap<&'static str, String>,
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
                    ..NameUnit::default()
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
/// and a sheet, compared by everything read shows of it (sheetRead) and by
/// the sheet before it. A
/// sheet renamed there and back, or whose references to such a sheet
/// were rewritten there and back, reads as it did. One with another name than
/// in the input stays. Only those units are
/// read, each once in each package; a unit either package cannot show
/// reads differently.
pub(crate) fn drop_same_reads(
    res: &mut ApplyResult,
    input: &Rc<Vec<u8>>,
    output: &Rc<Vec<u8>>,
    org: &Origins,
) -> Result<()> {
    let units = res.units.iter().filter(|u| match u.kind {
        UnitKind::UnitRange => u.link,
        UnitKind::UnitSheet => org.was(&u.id).is_none(),
        _ => false,
    });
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
    let (was, before) = shown_sheets(input, &sheets)?;
    let (now, after) = shown_sheets(output, &sheets)?;
    // The sheet each one comes after, of those both have.
    let place = |order: &[String], other: &[String]| -> HashMap<String, String> {
        let other: BTreeSet<&String> = other.iter().collect();
        let mut last = String::new();
        let both = order.iter().filter(|id| other.contains(id));
        both.map(|id| (id.clone(), std::mem::replace(&mut last, id.clone())))
            .collect()
    };
    let (before, after) = (place(&before, &after), place(&after, &before));
    let same = |((a, b), id): ((&Option<String>, &Option<String>), &&str)| {
        a.is_some() && a == b && before.get(*id) == after.get(*id)
    };
    let same: Vec<bool> = was.iter().zip(&now).zip(&sheets).map(same).collect();
    let mut same_sheets = same.into_iter();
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
    let shows = Shows::CELLS.or(Shows::HYPERLINKS);
    let asked: Vec<_> = ids.iter().map(|&at| RangeRequest { at, shows }).collect();
    CellsReader::new(data, &opt).ranges(&asked, DEFAULT_LIMIT, |i, read| {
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
/// and holds one sheet of it at a time. With them come the addresses of all
/// sheets of data, in order.
fn shown_sheets(data: &Rc<Vec<u8>>, ids: &[&str]) -> Result<(Vec<Option<String>>, Vec<String>)> {
    let mut shown = vec![None; ids.len()];
    if ids.is_empty() {
        return Ok((shown, Vec::new()));
    }
    let opt = read_options();
    let Ok(wb) = xlsx_read::workbook(data, &opt) else {
        return Ok((shown, Vec::new())); // an unreadable package reads differently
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
    Ok((shown, wb.sheets.iter().map(|e| e.id.clone()).collect()))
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
    cells.hazards = Vec::new(); // the package's, not the sheet's; so is base, which is not read
    Some(SheetRead {
        entry: e.clone(),
        cells: Some(cells),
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
    pub truncated: Option<cli::Truncated>,
    #[tag(json = "hyperlinks")]
    pub hyperlinks: Vec<xlsx_read::HyperlinkEntry>,
}

/// sheetRead is what dropSameReads compares of a sheet: its summary
/// entry, read --sheet with --detail styles and no limit (without the
/// package's base and hazards).
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct SheetRead {
    #[tag(json = "entry")]
    pub entry: xlsx_read::SheetEntry,
    #[tag(json = "cells")]
    pub cells: Option<xlsx_read::CellsResult>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A range inside another is part of its entry, with what it shows;
    /// ranges that only overlap, one past the cells an entry shows, a run of
    /// columns without cells and one listed for a link stay.
    #[test]
    fn ranges_inside_others() {
        let range = |sheet: &str, r1, c1, r2, c2, shows| {
            let mut u = Unit {
                kind: UnitKind::UnitRange,
                sheet: sheet.into(),
                r1,
                c1,
                r2,
                c2,
                shows,
                ..Unit::default()
            };
            u.id = u.range_id();
            u
        };
        let cells = Shows::CELLS;
        let link = Unit {
            link: true,
            ..range("S", 1, 1, 1, 1, cells)
        };
        let sizes = Unit {
            lines: Lines::Columns,
            ..range("S", 1, 2, 1048576, 2, Shows::SIZES)
        };
        let mut units = vec![
            range("S", 2, 2, 2, 2, cells.or(Shows::COMMENTS)),
            range("S", 1, 1, 3, 3, cells),
            range("S", 3, 3, 4, 4, cells),
            range("T", 2, 2, 2, 2, cells),
            range("S", 1, 2, 3, 3, cells.or(Shows::STYLES)),
            range("U", 1, 1, 10001, 1, cells),
            range("U", 5, 1, 5, 1, cells),
            link,
            sizes,
        ];
        join_ranges(&mut units);
        let ids: Vec<&str> = units.iter().map(|u| u.id.as_str()).collect();
        let want = [
            "S!A1:C3",
            "S!C3:D4",
            "T!B2",
            "U!A1:A10001",
            "U!A5",
            "S!A1",
            "S!B1:B1048576",
        ];
        assert_eq!(ids, want);
        let shows = cells.or(Shows::COMMENTS).or(Shows::STYLES);
        assert_eq!(units[0].shows, shows);
    }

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
            ..NameUnit::default()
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

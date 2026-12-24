//! The order of the result's lists: a workbook's own, a sheet before what is
//! on it.
use casefold::simple;
use gostd::Result;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use xlsx_model::{REF_NAME, REF_RANGE, REF_SHEET, parse_ref};
use xlsx_read::WorkbookResult;

/// Place is where the thing at an address comes: its sheet, then the sheet
/// itself, its ranges by row and column (one that holds others first), its
/// tables and the names of its scope. The document comes before every sheet,
/// and the names of the workbook after them.
type Place = (i64, u8, i64, i64, i64);

/// Places are the places of the things of one workbook.
pub(crate) struct Places {
    /// The place of a sheet, table or name, by its address in one case.
    at: HashMap<String, Place>,
}

impl Places {
    /// new are the places of what wb lists; with None, of the ranges of one
    /// sheet.
    pub(crate) fn new(wb: Option<&WorkbookResult>) -> Places {
        let mut at = HashMap::new();
        let Some(wb) = wb else {
            return Places { at };
        };
        for (i, s) in wb.sheets.iter().enumerate() {
            at.insert(simple(&s.id), (i as i64, 0, 0, 0, 0));
        }
        let sheet = |at: &HashMap<String, Place>, id: &str| at.get(&simple(id)).map(|p| p.0);
        for (i, t) in wb.tables.iter().enumerate() {
            let on = parse_ref(&t.at)
                .ok()
                .and_then(|r| sheet(&at, &xlsx_model::sheet_id(&r.sheet)));
            let on = on.unwrap_or(i64::MAX);
            at.insert(simple(&t.id), (on, 2, i as i64, 0, 0));
        }
        for (i, n) in wb.names.iter().enumerate() {
            let scope = n.scope.strip_prefix("sheet:").unwrap_or_default();
            let on = sheet(&at, &n.scope).unwrap_or(i64::MAX);
            let id = simple(&xlsx_model::name_id(scope, &n.name));
            at.entry(id).or_insert((on, 3, i as i64, 0, 0));
        }
        Places { at }
    }

    /// of is the place of the thing at id; one the workbook does not list
    /// comes last.
    pub(crate) fn of(&self, id: &str) -> Place {
        let last = (i64::MAX, 4, 0, 0, 0);
        if id == plan::DOCUMENT {
            return (-1, 0, 0, 0, 0);
        }
        match parse_ref(id) {
            Ok(r) if r.kind == REF_RANGE => {
                let on = self.at.get(&simple(&xlsx_model::sheet_id(&r.sheet)));
                let (r1, c1, r2, c2) = r.range.bounds();
                let area = (r2 - r1 + 1) * (c2 - c1 + 1);
                (on.map_or(0, |p| p.0), 1, r1, c1, -area)
            }
            _ => self.at.get(&simple(id)).copied().unwrap_or(last),
        }
    }
}

/// deleted_in_order returns the addresses of input a plan deleted in the
/// order of input, without what was on a sheet that is one of them.
pub(crate) fn deleted_in_order(
    input: &Rc<Vec<u8>>,
    mut deleted: Vec<String>,
    opt: &xlsx_read::Options,
) -> Result<Vec<String>> {
    if deleted.len() < 2 {
        return Ok(deleted);
    }
    let wb = xlsx_read::workbook(input, opt)?;
    let places = Places::new(Some(&wb));
    let sheets = deleted.iter().filter_map(|id| parse_ref(id).ok());
    let gone: HashSet<i64> = sheets
        .filter(|r| r.kind == REF_SHEET)
        .map(|r| places.of(&xlsx_model::sheet_id(&r.sheet)).0)
        .collect();
    let held = |id: &String| {
        let place = places.of(id);
        let of_workbook = parse_ref(id).is_ok_and(|r| r.kind == REF_NAME && r.sheet.is_empty());
        place.1 > 0 && !of_workbook && gone.contains(&place.0)
    };
    deleted.retain(|id| !held(id));
    deleted.sort_by_cached_key(|id| places.of(id));
    Ok(deleted)
}

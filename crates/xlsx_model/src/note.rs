use crate::*;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

/// Note is one entry of a result's `notes` (contract §8, §10): what a
/// read could not derive or chose not to show, and where. It is the
/// shape docx and pptx print, {"at","reason"} (approved for xlsx).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Note {
    /// At is an address the agent can use: "document", "sheet:Budget", a
    /// sheet-qualified cell or range, "name:X", "table:T", or a part name
    /// ("/xl/styles.xml") when the note is about a part with no address.
    #[tag(json = "at")]
    pub at: String,
    /// Reason is one sentence. Wording may change (contract intro).
    #[tag(json = "reason")]
    pub reason: String,
    /// Kind is the machine class of the note, for the corpus counts and
    /// tests; it is not printed.
    #[tag(json = "-")]
    pub kind: NoteKind,
}

/// NoteKind classifies notes. Every note a reader adds has one of these
/// kinds; the corpus sweep counts notes by kind.
pub type NoteKind = String;

/// NotePackage: an opc leniency note (opc.Package.Notes).
pub const NOTE_PACKAGE: &str = "package";

/// NotePart: an auxiliary part (styles, shared strings, metadata, a
/// table, a sheet's relationships) is missing or unreadable; the facet
/// it carries is left out and the note says which.
pub const NOTE_PART: &str = "part";

/// NoteSheetKind: a chartsheet, dialogsheet or macrosheet: listed in
/// the summary, its cells are not read.
pub const NOTE_SHEET_KIND: &str = "sheet_kind";

/// NoteSheet: a worksheet the summary could not scan (dimension left
/// out), or a sheet entry whose relationship or part is missing.
pub const NOTE_SHEET: &str = "sheet";

/// NoteDuration: a number with a duration format ([h]:mm) shown as a
/// number (decision 9).
pub const NOTE_DURATION: &str = "duration";

/// NoteSerial: a number with a date or time format whose serial a
/// date cannot show (1900-system serials below 61, out of range,
/// negative): shown as a number (decision 9).
pub const NOTE_SERIAL: &str = "serial";

/// NoteValue: a cell whose stored value cannot be read (a number that
/// is not one, a bool other than 0/1, a shared string index out of
/// range, an unparsable t="d" date, an unknown t): left out, or for a
/// t="d" shown as its stored text.
pub const NOTE_VALUE: &str = "value";

/// NoteFormula: a formula that could not be written out (a shared
/// child whose master is missing or whose Translate refuses): its
/// cached value is shown without "f".
pub const NOTE_FORMULA: &str = "formula";

/// NoteDataTable: a data-table anchor; its formula is as stored, or
/// absent when the file stores none (brief: "show the formula as
/// stored with a note").
pub const NOTE_DATA_TABLE: &str = "data_table";

/// NoteArray: an array formula whose dynamic or CSE kind cannot be
/// derived (cm without readable metadata).
pub const NOTE_ARRAY: &str = "array";

/// NoteRichValue: a cell with value metadata (vm), such as a picture in
/// a cell or a linked data type; the stored fallback value is shown.
pub const NOTE_RICH_VALUE: &str = "rich_value";

/// NoteStyle: a cell format read --detail styles cannot show in
/// range.format's fields (a theme colour, a pattern fill, unequal
/// border edges, a row's or column's own format): the field is left
/// out and the note says which.
pub const NOTE_STYLE: &str = "style";

/// NoteOrder: a row or cell out of order or repeated: it is skipped.
pub const NOTE_ORDER: &str = "order";

/// NoteGrid: a row or cell outside the grid (row past 1,048,576,
/// column past XFD, or an unparsable r): it is skipped.
pub const NOTE_GRID: &str = "grid";

/// NoteTruncated: read or find stopped at --limit (decision 6).
pub const NOTE_TRUNCATED: &str = "truncated";

/// STALE_VALUES is the kind of the hazard, at the document, of a workbook
/// that asks Excel to recalculate when it opens (decision 7), and
/// STALE_VALUES_DETAIL its detail; read and apply say the same.
pub const STALE_VALUES: &str = "stale_values";

pub const STALE_VALUES_DETAIL: &str = "the workbook asks Excel to recalculate on open: stored values of formula cells may be out of date until then";

/// NoteName: a defined name whose scope cannot be resolved.
pub const NOTE_NAME: &str = "name";

/// NoteHyperlink: a hyperlink whose range does not parse or whose
/// relationship is missing, unreadable or not an external hyperlink:
/// left out of hyperlinks.
pub const NOTE_HYPERLINK: &str = "hyperlink";

/// NoteValidation: a data validation left out of validations: its
/// range does not parse, a value is outside its schema enumeration,
/// it holds markup the tool does not model, or it is stored in the
/// extension list (x14), which the tool reads and writes nowhere.
pub const NOTE_VALIDATION: &str = "validation";

/// NoteConditionalFormat: a conditional format left out of
/// conditional_formats (its range does not parse, it belongs to a
/// pivot table, it holds markup the tool does not model, a rule's type
/// is not a schema value), a rule shown in part or read-only, a rule's
/// dxf with what range.format's fields cannot show, or a conditional
/// format stored in the extension list (x14), which the tool reads and
/// writes nowhere.
pub const NOTE_CONDITIONAL_FORMAT: &str = "conditional_format";

/// NoteComment: a comment whose ref is not one cell, or whose
/// authorId names no author.
pub const NOTE_COMMENT: &str = "comment";

/// NoteAutoFilter: what a sheet's filter holds that auto_filter does
/// not show (criteria other than a list of values or one or two
/// custom conditions, button settings, a sort state, an extension
/// list), or a filter that cannot be read or whose range does not
/// parse.
pub const NOTE_AUTO_FILTER: &str = "auto_filter";

/// NoteMore: the last note when MaxNotes was reached.
pub const NOTE_MORE: &str = "more";

/// MaxNotes bounds a result's notes. Past it, one NoteMore note says how
/// many were left out (by kind counts in its reason).
pub const MAX_NOTES: i64 = 1000;

/// Notes collects a result's notes in the order first added, without
/// duplicates, aggregating per-cell notes. Its memory is O(distinct
/// notes), never O(cells).
///
/// The zero Notes is ready to use. Notes is not safe for concurrent use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub(crate) list: RefCell<Vec<Note>>,
    /// count[i] is how many cells list[i] stands for (AddCell; 1 for Add).
    pub(crate) count: RefCell<Vec<i64>>,
    /// index into list
    pub(crate) seen: RefCell<HashMap<NoteKey<'static>, usize>>,
    /// dropped counts notes past MaxNotes, by kind.
    pub(crate) dropped: RefCell<BTreeMap<NoteKind, i64>>,
}

/// noteKey identifies a note for deduplication: Add uses (at, reason),
/// AddCell (kind, sheet, reason) with cell set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct NoteKey<'a> {
    pub(crate) kind: Cow<'a, str>,
    pub(crate) at: Cow<'a, str>,
    pub(crate) reason: Cow<'a, str>,
    pub(crate) cell: bool,
}

impl NoteKey<'_> {
    /// into_owned is the key with its own texts, to keep in the map.
    fn into_owned(self) -> NoteKey<'static> {
        NoteKey {
            kind: Cow::Owned(self.kind.into_owned()),
            at: Cow::Owned(self.at.into_owned()),
            reason: Cow::Owned(self.reason.into_owned()),
            cell: self.cell,
        }
    }
}

/// find looks a borrowed key up, so that a repeated cell note allocates
/// nothing.
fn find<'a>(seen: &HashMap<NoteKey<'a>, usize>, k: &NoteKey<'a>) -> Option<usize> {
    seen.get(k).copied()
}

impl Notes {
    /// restore makes the collector hold what other does.
    pub fn restore(&self, other: &Notes) {
        self.list.replace(other.list.borrow().clone());
        self.count.replace(other.count.borrow().clone());
        self.seen.replace(other.seen.borrow().clone());
        self.dropped.replace(other.dropped.borrow().clone());
    }

    /// Add records a note, once: a second Add with the same at and reason is
    /// dropped. Past MaxNotes notes, Add only counts what it drops.
    pub fn add(&self, kind: &str, at: &str, reason: &str) {
        let k = NoteKey {
            at: at.into(),
            reason: reason.into(),
            ..Default::default()
        };
        self.add_(k, kind, || at.to_string());
    }

    /// AddCell records a per-cell note aggregated by (kind, sheet, reason):
    /// the first cell's address is At, and List reports the count of further
    /// cells in the reason ("...; 1204 cells in all, the first at Budget!A1"
    /// once there is more than one; the exact wording is free). The
    /// aggregation keeps a sheet with a million duration cells to one note
    /// per distinct reason (aggregation approved).
    pub fn add_cell(&self, kind: &str, sheet: &str, row: i64, col: i64, reason: &str) {
        let k = NoteKey {
            kind: kind.into(),
            at: sheet.into(),
            reason: reason.into(),
            cell: true,
        };
        let i = find(&self.seen.borrow(), &k);
        if let Some(i) = i {
            self.count.borrow_mut()[i] += 1;
            return;
        }
        self.add_(k, kind, || cell(sheet, row, col));
    }

    /// add records note under key k once, counting it as dropped past MaxNotes.
    fn add_(&self, k: NoteKey<'_>, kind: &str, at: impl FnOnce() -> String) {
        if find(&self.seen.borrow(), &k).is_some() {
            return;
        }
        let n = self.list.borrow().len();
        if n >= MAX_NOTES as usize {
            let mut dropped = self.dropped.borrow_mut();
            match dropped.get_mut(kind) {
                Some(c) => *c += 1,
                None => _ = dropped.insert(kind.to_string(), 1),
            }
            return;
        }
        let note = Note {
            at: at(),
            reason: k.reason.to_string(),
            kind: kind.to_string(),
        };
        self.seen.borrow_mut().insert(k.into_owned(), n);
        self.list.borrow_mut().push(note);
        self.count.borrow_mut().push(1);
    }

    /// Len is the number of notes List would return.
    pub fn len(&self) -> i64 {
        self.list.borrow().len() as i64 + i64::from(!self.dropped.borrow().is_empty())
    }

    /// List returns the notes, never nil (a result always has `notes`, even
    /// empty). Aggregated reasons are written out here.
    pub fn list(&self) -> Vec<Note> {
        let mut out = self.list.borrow().clone();
        for (note, &n) in out.iter_mut().zip(self.count.borrow().iter()) {
            if n > 1 {
                note.reason += &format!("; {n} cells in all, the first at {}", note.at);
            }
        }
        let dropped = self.dropped.borrow();
        if !dropped.is_empty() {
            let mut kinds: Vec<String> = dropped.iter().map(|(k, c)| format!("{k} {c}")).collect();
            kinds.sort();
            let total: i64 = dropped.values().sum();
            out.push(Note {
                at: "document".into(),
                kind: NOTE_MORE.into(),
                reason: format!("{total} more notes left out ({})", kinds.join(", ")),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_once_and_aggregated() {
        let n = Notes::default();
        assert!(n.list().is_empty() && n.len() == 0);
        n.add(NOTE_PART, "/xl/styles.xml", "styles cannot be read");
        n.add(NOTE_PART, "/xl/styles.xml", "styles cannot be read");
        for r in 1..=1000 {
            n.add_cell(
                NOTE_DURATION,
                "Budget",
                r,
                2,
                "duration format [h]:mm shown as a number",
            );
        }
        n.add_cell(
            NOTE_DURATION,
            "Other",
            3,
            3,
            "duration format [h]:mm shown as a number",
        );
        let l = n.list();
        assert_eq!(
            l.iter().map(|n| n.at.as_str()).collect::<Vec<_>>(),
            ["/xl/styles.xml", "Budget!B1", "Other!C3"]
        );
        assert_eq!(
            l[1].reason,
            "duration format [h]:mm shown as a number; 1000 cells in all, the first at Budget!B1"
        );
        assert_eq!(l[2].reason, "duration format [h]:mm shown as a number");
        assert_eq!(
            gostd::json::marshal(&l[0]).unwrap(),
            br#"{"at":"/xl/styles.xml","reason":"styles cannot be read"}"#
        );
    }

    #[test]
    fn past_max_notes() {
        let n = Notes::default();
        for i in 0..MAX_NOTES + 5 {
            n.add(
                if i % 2 == 0 { NOTE_PART } else { NOTE_VALUE },
                &format!("p{i}"),
                "r",
            );
        }
        let l = n.list();
        assert_eq!((l.len() as i64, n.len()), (MAX_NOTES + 1, MAX_NOTES + 1));
        let last = l.last().unwrap();
        assert_eq!(
            (last.kind.as_str(), last.at.as_str()),
            (NOTE_MORE, "document")
        );
        assert_eq!(last.reason, "5 more notes left out (part 3, value 2)");
    }
}

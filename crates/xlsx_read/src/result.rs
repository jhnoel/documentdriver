use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// WorkbookResult is `xlsx read <file>` (and `--kind workbook`): the
/// summary of design §2 without opaque (A2).
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::ToJson)]
pub struct WorkbookResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "sheets")]
    pub sheets: Vec<SheetEntry>,
    #[tag(json = "names")]
    pub names: Vec<NameEntry>,
    #[tag(json = "tables")]
    pub tables: Vec<TableEntry>,
    /// Properties are the core properties docProps/core.xml holds, by
    /// key (coreprops.Fields; only those present, {} when none).
    #[tag(json = "properties")]
    pub properties: std::collections::BTreeMap<&'static str, String>,
    /// Hazards are what the read shows wrong with the workbook (Hazard).
    #[tag(json = "hazards")]
    pub hazards: Vec<Hazard>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

/// Hazard is a hazard of the workbook as it is, as an edit result lists
/// one, without new: stale_values at the document, when calcPr@fullCalcOnLoad
/// asks Excel to recalculate on open (decision 7).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Hazard {
    #[tag(json = "kind")]
    pub kind: &'static str,
    #[tag(json = "at")]
    pub at: &'static str,
    #[tag(json = "detail")]
    pub detail: &'static str,
}

/// SheetEntry is one sheet of the summary, in tab order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct SheetEntry {
    /// ID is the sheet's address, "sheet:Budget".
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "name")]
    pub name: String,
    /// State is "visible", "hidden" or "very_hidden" (stateName).
    #[tag(json = "state")]
    pub state: String,
    /// Dimension is the stored dimension@ref, sheet-qualified
    /// ("Budget!A1:D10", model.Qualified of the parsed ref); left out when
    /// the sheet stores none, it does not parse (a NoteSheet note), or the
    /// sheet is not a worksheet.
    #[tag(json = "dimension,omitempty")]
    pub dimension: String,
    /// Freeze is the first cell that scrolls when the first sheetView
    /// has frozen panes ("B2": row 1 and column A stay in view;
    /// sheet.Freeze); left out when nothing is frozen or the pane does
    /// not parse (a NoteSheet note). sheet.set's freeze takes it back.
    #[tag(json = "freeze,omitempty")]
    pub freeze: String,
    /// Tables are the names of the sheet's tables (approved: names only;
    /// the top-level tables list has the details).
    #[tag(json = "tables")]
    pub tables: Vec<String>,
    /// Comments is how many comments the sheet has (read --kind comments
    /// lists them); left out when it has none.
    #[tag(json = "comments,omitempty")]
    pub comments: i64,
}

/// NameEntry is one defined name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct NameEntry {
    /// ID is the name's address ("name:Tax", "name:Budget!Local"); left out
    /// when localSheetId is invalid, which has none.
    #[tag(json = "id,omitempty")]
    pub id: String,
    /// Name is the stored name.
    #[tag(json = "name")]
    pub name: String,
    /// Scope is "workbook" or the scope sheet's address ("sheet:Budget");
    /// left out when localSheetId is invalid (a NoteName note).
    #[tag(json = "scope,omitempty")]
    pub scope: String,
    /// RefersTo is "=" and formula.Display of the stored text.
    #[tag(json = "refers_to")]
    pub refers_to: String,
    /// Hidden is definedName@hidden ("1" or "true"); left out when false.
    #[tag(json = "hidden,omitempty")]
    pub hidden: bool,
}

/// TableEntry is one table: with op added, the table.add that made it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct TableEntry {
    /// ID is the table's address, "table:Sales".
    #[tag(json = "id")]
    pub id: String,
    /// At is the table's range, sheet-qualified ("Budget!A1:D20"),
    /// header and totals rows included.
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "name")]
    pub name: String,
    /// Header is whether the first row holds the column names.
    #[tag(json = "header")]
    pub header: bool,
    /// Style is the table style's name; left out when it has none.
    #[tag(json = "style,omitempty")]
    pub style: String,
    #[tag(json = "columns")]
    pub columns: Vec<String>,
}

/// CellsResult is `xlsx read <file> --sheet S` or `--range R`.
#[derive(Clone, godrive::ToJson)]
pub struct CellsResult {
    #[tag(json = "base")]
    pub base: String,
    /// Sheet is the sheet's address, "sheet:Budget".
    #[tag(json = "sheet")]
    pub sheet: String,
    /// Range is the range read, sheet-qualified and normalised: the
    /// --range as resolved (a name or table resolves to its plain range),
    /// or the used range for --sheet alone (approved); left out when
    /// --sheet names a sheet with no used range.
    #[tag(json = "range,omitempty")]
    pub range: String,
    /// UsedRange is the sheet's scanned used range (non-empty cells only,
    /// survey R13), sheet-qualified (approved key); left out for a sheet
    /// with no non-empty cell.
    #[tag(json = "used_range,omitempty")]
    pub used_range: String,
    /// View is "cells", "values" or "formulas".
    #[tag(json = "view")]
    pub view: String,
    /// Cells are the cells read, keyed by bare A1 address, in row-major
    /// order.
    #[tag(json = "cells")]
    pub cells: Rc<CellMap>,
    /// Groups are the formula groups of --group (formulas view only);
    /// left out otherwise.
    #[tag(json = "groups,omitempty")]
    pub groups: Vec<Group>,
    /// Merges are the merged ranges that intersect Range (the whole sheet
    /// for --sheet), unclipped, sheet-qualified, in document order.
    #[tag(json = "merges")]
    pub merges: Vec<String>,
    /// Hyperlinks are the cell hyperlinks whose range intersects Range
    /// (with --sheet, every hyperlink of the sheet), unclipped, in document order (hyperlinks.go); range.set_hyperlink
    /// takes an entry back as it is.
    #[tag(json = "hyperlinks")]
    pub hyperlinks: Vec<HyperlinkEntry>,
    /// Validations are the data validations with a cell in Range (the
    /// whole sheet for --sheet), each at its whole sqref, in document
    /// order (validations.go); range.set_validation takes an entry back
    /// as it is.
    #[tag(json = "validations")]
    pub validations: Vec<ValidationEntry>,
    /// ConditionalFormats are the conditional formats with a cell in
    /// Range (the whole sheet for --sheet), each at its whole sqref, in
    /// document order (condformats.go);
    /// range.set_conditional_format takes an entry back as it is.
    #[tag(json = "conditional_formats")]
    pub conditional_formats: Vec<CondFormatEntry>,
    /// AutoFilter is the sheet's filter (autofilter.go) when it has a
    /// cell in Range (any cell for --sheet); left out otherwise.
    /// range.set_auto_filter takes it back as it is.
    #[tag(json = "auto_filter,omitempty")]
    pub auto_filter: Option<AutoFilterEntry>,
    /// Comments are the comments on cells in Range (every comment of the
    /// sheet for --sheet), as read --kind comments lists them.
    #[tag(json = "comments")]
    pub comments: Vec<CommentEntry>,
    /// Hidden are the hidden row runs ("Budget!5:7") then hidden column
    /// runs ("Budget!C:C") that intersect Range, clipped to it (decision 5;
    /// clipping approved); with --sheet, every run of the sheet, inside
    /// the used range or not.
    #[tag(json = "hidden")]
    pub hidden: Vec<String>,
    /// Styles are --detail styles' regions: rectangles of stored cells
    /// in the rows read that share a format other than the default, in
    /// the order of their top-left cells; left out without --detail.
    #[tag(json = "styles,omitempty")]
    pub styles: Option<Vec<StyleRegion>>,
    /// Columns and Rows are --detail styles' runs of columns and rows whose
    /// width or height is set by hand (customWidth, customHeight), clipped to
    /// Range as Hidden is.
    #[tag(json = "columns,omitempty")]
    pub columns: Option<Vec<ColumnEntry>>,
    #[tag(json = "rows,omitempty")]
    pub rows: Option<Vec<RowEntry>>,
    /// Truncated is set when --limit cut the read (decision 6).
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<Truncated>,
    /// Hazards are what the read shows wrong with the workbook (Hazard).
    #[tag(json = "hazards")]
    pub hazards: Vec<Hazard>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

/// ColumnEntry is a run of columns ("Budget!C:E") of one width set by hand,
/// in characters. With "op":"column.format" added it is the operation that
/// writes it as it is (a no-op).
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub struct ColumnEntry {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "width")]
    pub width: f64,
}

/// RowEntry is a run of rows ("Budget!5:7") of one height set by hand, in
/// points. With "op":"row.format" added it is the operation that writes it
/// as it is (a no-op).
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub struct RowEntry {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "height")]
    pub height: f64,
}

/// HyperlinkEntry is one cell hyperlink as read shows it: At, its range
/// sheet-qualified ("Budget!A1", "Budget!B2:C3"); URL, the target of its
/// external relationship as stored; Location, Display and Tooltip, its
/// attributes as stored. An absent or empty attribute is left out. With
/// "op":"range.set_hyperlink" added, an entry is the operation that
/// writes it as it is (a no-op).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct HyperlinkEntry {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "url,omitempty")]
    pub url: String,
    #[tag(json = "location,omitempty")]
    pub location: String,
    #[tag(json = "display,omitempty")]
    pub display: String,
    #[tag(json = "tooltip,omitempty")]
    pub tooltip: String,
}

/// ValidationEntry is one data validation as read shows it. At is its
/// sqref: the first area sheet-qualified and the others after a space
/// ("Budget!A2:A10 C2"). Type is the validation type ("none" when
/// absent), Operator, Prompt.Title, Prompt.Text, Error.Style,
/// Error.Title and Error.Text the attributes as stored (enumerations in
/// snake_case), left out when absent. Formula1 and Formula2 are "=" and
/// the stored formula as Excel shows it; a list whose formula1 is one
/// string of comma-separated items (`"Male,Female"`) shows Items
/// instead. The booleans are shown when true. With
/// "op":"range.set_validation" added, an entry is the operation that
/// writes it as it is (a no-op).
#[derive(Clone, Default, godrive::ToJson)]
pub struct ValidationEntry {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "type")]
    pub type_: String,
    #[tag(json = "operator,omitempty")]
    pub operator: String,
    #[tag(json = "formula1,omitempty")]
    pub formula1: String,
    #[tag(json = "formula2,omitempty")]
    pub formula2: String,
    #[tag(json = "items,omitempty")]
    pub items: Vec<String>,
    #[tag(json = "allow_blank,omitempty")]
    pub allow_blank: bool,
    #[tag(json = "show_drop_down,omitempty")]
    pub show_drop_down: bool,
    #[tag(json = "show_input_message,omitempty")]
    pub show_input_message: bool,
    #[tag(json = "show_error_message,omitempty")]
    pub show_error_message: bool,
    #[tag(json = "prompt,omitempty")]
    pub prompt: Option<ValidationPrompt>,
    #[tag(json = "error,omitempty")]
    pub error: Option<ValidationAlert>,
}

/// CondFormatEntry is one conditional format (one stored
/// conditionalFormatting element) as read shows it: At, its sqref in
/// ValidationEntry's form, and its rules in the order stored. With
/// "op":"range.set_conditional_format" added, an entry is the operation
/// that writes it as it is (a no-op).
#[derive(Clone, Default, godrive::ToJson)]
pub struct CondFormatEntry {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "rules")]
    pub rules: Vec<CondRuleEntry>,
}

/// CondRuleEntry is one rule of a conditional format (sheet.RuleView):
/// Type in snake_case; Priority as stored; Operator (cell_is) in
/// snake_case; Formulas "=" and the formula as Excel shows it (cell_is,
/// expression); Text (the text rules); Rank, Percent, Bottom (top10);
/// AboveAverage (shown false only), EqualAverage, StdDev (above_average);
/// Dxf, the differential format the rule applies, in range.format's
/// fields (cellfmt.OfDxf; left out when the rule has none or it shows
/// nothing); StopIfTrue. A read-only rule type (color_scale, data_bar,
/// icon_set, time_period, contains_errors, not_contains_errors) shows
/// its type, priority, dxf and stop_if_true only, with a note.
#[derive(Clone, Default, godrive::ToJson)]
pub struct CondRuleEntry {
    #[tag(json = "type")]
    pub type_: String,
    #[tag(json = "priority")]
    pub priority: i64,
    #[tag(json = "operator,omitempty")]
    pub operator: String,
    #[tag(json = "formulas,omitempty")]
    pub formulas: Vec<String>,
    #[tag(json = "text,omitempty")]
    pub text: String,
    #[tag(json = "rank,omitempty")]
    pub rank: Option<i64>,
    #[tag(json = "percent,omitempty")]
    pub percent: bool,
    #[tag(json = "bottom,omitempty")]
    pub bottom: bool,
    #[tag(json = "above_average,omitempty")]
    pub above_average: Option<bool>,
    #[tag(json = "equal_average,omitempty")]
    pub equal_average: bool,
    #[tag(json = "std_dev,omitempty")]
    pub std_dev: Option<i64>,
    #[tag(json = "dxf,omitempty")]
    pub dxf: Option<xlsx_cellfmt::Format>,
    #[tag(json = "stop_if_true,omitempty")]
    pub stop_if_true: bool,
}

/// ValidationPrompt is a data validation's input message: promptTitle
/// and prompt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct ValidationPrompt {
    #[tag(json = "title,omitempty")]
    pub title: String,
    #[tag(json = "text,omitempty")]
    pub text: String,
}

/// ValidationAlert is a data validation's error alert: errorStyle (stop,
/// warning, information), errorTitle and error.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct ValidationAlert {
    #[tag(json = "style,omitempty")]
    pub style: String,
    #[tag(json = "title,omitempty")]
    pub title: String,
    #[tag(json = "text,omitempty")]
    pub text: String,
}

/// Truncated is where a cut read resumes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Truncated {
    /// Next is the rest of Range from the first row not read: "Budget!A501:D1000"
    /// (for a whole-rows range, "Budget!501:1000"), its last row the
    /// smaller of Range's and the last row a cell or a listed unit
    /// reaches (ruling B53).
    #[tag(json = "next")]
    pub next: String,
}

/// Group is one --group entry (approved shape): the members
/// of one shared-formula group inside the range, which fill the rectangle
/// At, all holding F written relative to At's top-left cell, as Excel
/// fills a formula down or across. Their cells are not repeated in Cells.
/// A group whose members in the range do not fill a rectangle, or that
/// has one member in the range, is not grouped: its cells stay in Cells.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Group {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "f")]
    pub f: String,
}

/// CellMap is read's `cells` object, encoded as it is filled: one buffer of
/// `"A1":<entry>` members, never a map or a []model.Entry, so its memory
/// is the output's. The zero CellMap is an empty object.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct CellMap {
    pub(crate) buf: RefCell<String>,
    pub(crate) n: Cell<i64>,
}

impl gostd::json::ToJson for CellMap {
    fn to_json(&self, e: &mut gostd::json::Encoder) {
        match self.marshal_json() {
            Ok(b) => e.raw(&b),
            Err(err) => e.fail(err),
        }
    }
}

impl CellMap {
    /// Add appends the entry of the cell at row, col in view. The caller adds
    /// cells in row-major order and each cell once (sheet.Scan guarantees
    /// order and uniqueness), and only entries Shown in view.
    pub fn add(&self, row: i64, col: i64, e: &xlsx_model::Entry, view: xlsx_model::View) {
        if !e.shown(view) {
            return;
        }
        let mut buf = self.buf.take();
        if self.n.get() > 0 {
            buf.push(',');
        }
        buf.push('"');
        xlsx_model::append_cell_key(&mut buf, row, col);
        buf.push_str("\":");
        e.append_json(&mut buf, view);
        self.buf.replace(buf);
        self.n.set(self.n.get() + 1);
    }

    /// Len is the number of cells added.
    pub fn len(&self) -> i64 {
        self.n.get()
    }

    /// bufLen is the length of the encoded members so far, a point truncate
    /// can return to.
    pub(crate) fn buf_len(&self) -> i64 {
        self.buf.borrow().len() as i64
    }

    /// truncate drops the members added after the buffer was buf bytes long
    /// and held n cells.
    pub(crate) fn truncate(&self, buf: i64, n: i64) {
        self.buf.borrow_mut().truncate(buf as usize);
        self.n.set(n);
    }

    /// MarshalJSON writes the object: "{" + members + "}".
    pub fn marshal_json(&self) -> std::result::Result<Vec<u8>, gostd::Error> {
        let buf = self.buf.borrow();
        let mut out = Vec::with_capacity(buf.len() + 2);
        out.push(b'{');
        out.extend_from_slice(buf.as_bytes());
        out.push(b'}');
        Ok(out)
    }
}

/// FindResult is `xlsx find <file> <query>`.
#[derive(Clone, Default, godrive::ToJson)]
pub struct FindResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "matches")]
    pub matches: Vec<Match>,
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<FindCut>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

/// Match is one matching cell.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Match {
    /// At is the sheet-qualified address ("Budget!A1").
    #[tag(json = "at")]
    pub at: String,
    /// Text is the whole text the query was found in: the value's
    /// (model.Value.MatchText) or, with --view formulas, the formula.
    #[tag(json = "text")]
    pub text: String,
    /// Value is the cell in the searched view: the value form for
    /// --view values (model.Value.AppendJSON), the formula string
    /// "=..." for --view formulas.
    #[tag(json = "value")]
    pub value: RawJSON,
    /// NotReplaceable is why text.replace would not change the text: one of
    /// plan::NOT_REPLACEABLE; left out when it would.
    #[tag(json = "not_replaceable,omitempty")]
    pub not_replaceable: &'static str,
}

/// FindCut is where a cut find stopped (approved shape: find
/// has no --range to resume with): the last cell matched.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct FindCut {
    #[tag(json = "after")]
    pub after: String,
}

/// RawJSON is a pre-encoded JSON value (encoding/json.RawMessage without
/// importing encoding/json into the result types' users).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RawJSON(pub Vec<u8>);

impl gostd::json::ToJson for RawJSON {
    fn to_json(&self, e: &mut gostd::json::Encoder) {
        match self.marshal_json() {
            Ok(b) => e.raw(&b),
            Err(err) => e.fail(err),
        }
    }
}

impl RawJSON {
    /// MarshalJSON returns the bytes.
    pub fn marshal_json(&self) -> std::result::Result<Vec<u8>, gostd::Error> {
        if self.0.is_empty() {
            return Ok(b"null".to_vec());
        }
        Ok(self.0.clone())
    }
}

/// AutoFilterEntry is a sheet's filter (autoFilter) as read shows it:
/// At, its range sheet-qualified ("Budget!A1:C10", the header row
/// first); Columns, the columns whose criteria it can show faithfully,
/// in stored order (left out when none). With
/// "op":"range.set_auto_filter" added, an entry is the operation that
/// writes it as it is (a no-op).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct AutoFilterEntry {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "columns,omitempty")]
    pub columns: Vec<FilterColumnEntry>,
}

/// FilterColumnEntry is one filtered column: Column, its letter on the
/// sheet ("B"); then either Values (the values shown, as stored) with
/// Blank (blank cells shown too), or Custom (one or two conditions) with
/// And (both must hold; else either).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct FilterColumnEntry {
    #[tag(json = "column")]
    pub column: String,
    #[tag(json = "values,omitempty")]
    pub values: Vec<String>,
    #[tag(json = "blank,omitempty")]
    pub blank: bool,
    #[tag(json = "custom,omitempty")]
    pub custom: Vec<CustomFilterEntry>,
    #[tag(json = "and,omitempty")]
    pub and: bool,
}

/// CustomFilterEntry is one custom condition: Operator, the
/// ST_FilterOperator value in snake_case ("equal", "greater_than"; an
/// absent operator is the schema default, equal), and Value, as stored
/// (* and ? are wildcards in Excel).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct CustomFilterEntry {
    #[tag(json = "operator")]
    pub operator: String,
    #[tag(json = "value")]
    pub value: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_model::{Entry, VIEW_FORMULAS};

    #[test]
    fn cell_map() {
        let entry = |formula: &str| Entry {
            formula: formula.into(),
            ..Entry::default()
        };
        let m = CellMap::default();
        assert_eq!(m.marshal_json().unwrap(), b"{}");
        m.add(1, 1, &entry("=1"), VIEW_FORMULAS);
        let (len, n) = (m.buf_len(), m.len());
        m.add(2, 28, &entry("=\"é\""), VIEW_FORMULAS);
        assert_eq!(
            m.marshal_json().unwrap(),
            r#"{"A1":"=1","AB2":"=\"é\""}"#.as_bytes()
        );
        assert_eq!(m.len(), 2);
        m.truncate(len, n);
        assert_eq!(m.marshal_json().unwrap(), br#"{"A1":"=1"}"#);
    }
}

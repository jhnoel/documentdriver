package read

import (
	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// The results. Each is one JSON document on stdout, encoded with
// cli.Marshal (no HTML escaping) and printed with cli.WriteJSON; struct
// field order is key order, so base is first (contract §4) and notes
// last. Lists the contract shows are never null: an empty list is [].

// WorkbookResult is `xlsx read <file>` (and `--kind workbook`): the
// summary of design §2 without opaque (A2).
type WorkbookResult struct {
	Base string `json:"base"`
	// ValuesStale is calcPr@fullCalcOnLoad (decision 7); left out when
	// false.
	ValuesStale bool         `json:"values_stale,omitempty"`
	Sheets      []SheetEntry `json:"sheets"`
	Names       []NameEntry  `json:"names"`
	Tables      []TableEntry `json:"tables"`
	// Properties are the core properties docProps/core.xml holds, by
	// key (coreprops.Fields; only those present, {} when none).
	Properties map[string]string `json:"properties"`
	Notes      []model.Note      `json:"notes"`
}

// SheetEntry is one sheet of the summary, in tab order.
type SheetEntry struct {
	// ID is the sheet's address, "sheet:Budget".
	ID   string `json:"id"`
	Name string `json:"name"`
	// State is "visible", "hidden" or "very_hidden" (stateName).
	State string `json:"state"`
	// Dimension is the stored dimension@ref, sheet-qualified
	// ("Budget!A1:D10", model.Qualified of the parsed ref); left out when
	// the sheet stores none, it does not parse (a NoteSheet note), or the
	// sheet is not a worksheet.
	Dimension string `json:"dimension,omitempty"`
	// Freeze is the first cell that scrolls when the first sheetView
	// has frozen panes ("B2": row 1 and column A stay in view;
	// sheet.Freeze); left out when nothing is frozen or the pane does
	// not parse (a NoteSheet note). sheet.set's freeze takes it back.
	Freeze string `json:"freeze,omitempty"`
	// Tables are the names of the sheet's tables (approved: names only;
	// the top-level tables list has the details).
	Tables []string `json:"tables"`
}

// NameEntry is one defined name (approved shape {name, scope,
// refers_to, hidden}).
type NameEntry struct {
	// Name is the stored name.
	Name string `json:"name"`
	// Scope is "workbook" or the scope sheet's address ("sheet:Budget");
	// left out when localSheetId is invalid (a NoteName note).
	Scope string `json:"scope,omitempty"`
	// RefersTo is "=" and formula.Display of the stored text.
	RefersTo string `json:"refers_to"`
	// Hidden is definedName@hidden ("1" or "true"); left out when false.
	Hidden bool `json:"hidden,omitempty"`
}

// TableEntry is one table (approved shape {name, sheet, ref, columns}).
type TableEntry struct {
	Name string `json:"name"`
	// Sheet is the holding sheet's address, "sheet:Budget".
	Sheet string `json:"sheet"`
	// Ref is the table's range, sheet-qualified ("Budget!A1:D20"),
	// header and totals rows included.
	Ref     string   `json:"ref"`
	Columns []string `json:"columns"`
}

// CellsResult is `xlsx read <file> --sheet S` or `--range R`.
type CellsResult struct {
	Base string `json:"base"`
	// Sheet is the sheet's address, "sheet:Budget".
	Sheet string `json:"sheet"`
	// Range is the range read, sheet-qualified and normalised: the
	// --range as resolved (a name or table resolves to its plain range),
	// or the used range for --sheet alone (approved); left out when
	// --sheet names a sheet with no used range.
	Range string `json:"range,omitempty"`
	// UsedRange is the sheet's scanned used range (non-empty cells only,
	// survey R13), sheet-qualified (approved key); left out for a sheet
	// with no non-empty cell.
	UsedRange string `json:"used_range,omitempty"`
	// View is "cells", "values" or "formulas".
	View string `json:"view"`
	// ValuesStale as in WorkbookResult.
	ValuesStale bool `json:"values_stale,omitempty"`
	// Cells are the cells read, keyed by bare A1 address, in row-major
	// order.
	Cells *CellMap `json:"cells"`
	// Groups are the formula groups of --group (formulas view only);
	// left out otherwise.
	Groups []Group `json:"groups,omitempty"`
	// Merges are the merged ranges that intersect Range (the whole sheet
	// for --sheet), unclipped, sheet-qualified, in document order.
	Merges []string `json:"merges"`
	// Hyperlinks are the cell hyperlinks whose range intersects Range
	// (with --sheet, every hyperlink of the sheet), unclipped, in document order (hyperlinks.go); range.set_hyperlink
	// takes an entry back as it is.
	Hyperlinks []HyperlinkEntry `json:"hyperlinks"`
	// Validations are the data validations with a cell in Range (the
	// whole sheet for --sheet), each at its whole sqref, in document
	// order (validations.go); range.set_validation takes an entry back
	// as it is.
	Validations []ValidationEntry `json:"validations"`
	// ConditionalFormats are the conditional formats with a cell in
	// Range (the whole sheet for --sheet), each at its whole sqref, in
	// document order (condformats.go);
	// range.set_conditional_format takes an entry back as it is.
	ConditionalFormats []CondFormatEntry `json:"conditional_formats"`
	// AutoFilter is the sheet's filter (autofilter.go) when it has a
	// cell in Range (any cell for --sheet); left out otherwise.
	// range.set_auto_filter takes it back as it is.
	AutoFilter *AutoFilterEntry `json:"auto_filter,omitempty"`
	// Hidden are the hidden row runs ("Budget!5:7") then hidden column
	// runs ("Budget!C:C") that intersect Range, clipped to it (decision 5;
	// clipping approved); with --sheet, every run of the sheet, inside
	// the used range or not.
	Hidden []string `json:"hidden"`
	// Styles are --detail styles' regions: rectangles of stored cells
	// in the rows read that share a format other than the default, in
	// the order of their top-left cells; left out without --detail.
	Styles *[]StyleRegion `json:"styles,omitempty"`
	// Truncated is set when --limit cut the read (decision 6).
	Truncated *Truncated   `json:"truncated,omitempty"`
	Notes     []model.Note `json:"notes"`
}

// HyperlinkEntry is one cell hyperlink as read shows it: At, its range
// sheet-qualified ("Budget!A1", "Budget!B2:C3"); URL, the target of its
// external relationship as stored; Location, Display and Tooltip, its
// attributes as stored. An absent or empty attribute is left out. With
// "op":"range.set_hyperlink" added, an entry is the operation that
// writes it as it is (a no-op).
type HyperlinkEntry struct {
	At       string `json:"at"`
	URL      string `json:"url,omitempty"`
	Location string `json:"location,omitempty"`
	Display  string `json:"display,omitempty"`
	Tooltip  string `json:"tooltip,omitempty"`
}

// ValidationEntry is one data validation as read shows it. At is its
// sqref: the first area sheet-qualified and the others after a space
// ("Budget!A2:A10 C2"). Type is the validation type ("none" when
// absent), Operator, Prompt.Title, Prompt.Text, Error.Style,
// Error.Title and Error.Text the attributes as stored (enumerations in
// snake_case), left out when absent. Formula1 and Formula2 are "=" and
// the stored formula as Excel shows it; a list whose formula1 is one
// string of comma-separated items (`"Male,Female"`) shows Items
// instead. The booleans are shown when true. With
// "op":"range.set_validation" added, an entry is the operation that
// writes it as it is (a no-op).
type ValidationEntry struct {
	At               string            `json:"at"`
	Type             string            `json:"type"`
	Operator         string            `json:"operator,omitempty"`
	Formula1         string            `json:"formula1,omitempty"`
	Formula2         string            `json:"formula2,omitempty"`
	Items            []string          `json:"items,omitempty"`
	AllowBlank       bool              `json:"allow_blank,omitempty"`
	ShowDropDown     bool              `json:"show_drop_down,omitempty"`
	ShowInputMessage bool              `json:"show_input_message,omitempty"`
	ShowErrorMessage bool              `json:"show_error_message,omitempty"`
	Prompt           *ValidationPrompt `json:"prompt,omitempty"`
	Error            *ValidationAlert  `json:"error,omitempty"`
}

// CondFormatEntry is one conditional format (one stored
// conditionalFormatting element) as read shows it: At, its sqref in
// ValidationEntry's form, and its rules in the order stored. With
// "op":"range.set_conditional_format" added, an entry is the operation
// that writes it as it is (a no-op).
type CondFormatEntry struct {
	At    string          `json:"at"`
	Rules []CondRuleEntry `json:"rules"`
}

// CondRuleEntry is one rule of a conditional format (sheet.RuleView):
// Type in snake_case; Priority as stored; Operator (cell_is) in
// snake_case; Formulas "=" and the formula as Excel shows it (cell_is,
// expression); Text (the text rules); Rank, Percent, Bottom (top10);
// AboveAverage (shown false only), EqualAverage, StdDev (above_average);
// Dxf, the differential format the rule applies, in range.format's
// fields (cellfmt.OfDxf; left out when the rule has none or it shows
// nothing); StopIfTrue. A read-only rule type (color_scale, data_bar,
// icon_set, time_period, contains_errors, not_contains_errors) shows
// its type, priority, dxf and stop_if_true only, with a note.
type CondRuleEntry struct {
	Type         string          `json:"type"`
	Priority     int             `json:"priority"`
	Operator     string          `json:"operator,omitempty"`
	Formulas     []string        `json:"formulas,omitempty"`
	Text         string          `json:"text,omitempty"`
	Rank         *int            `json:"rank,omitempty"`
	Percent      bool            `json:"percent,omitempty"`
	Bottom       bool            `json:"bottom,omitempty"`
	AboveAverage *bool           `json:"above_average,omitempty"`
	EqualAverage bool            `json:"equal_average,omitempty"`
	StdDev       *int            `json:"std_dev,omitempty"`
	Dxf          *cellfmt.Format `json:"dxf,omitempty"`
	StopIfTrue   bool            `json:"stop_if_true,omitempty"`
}

// ValidationPrompt is a data validation's input message: promptTitle
// and prompt.
type ValidationPrompt struct {
	Title string `json:"title,omitempty"`
	Text  string `json:"text,omitempty"`
}

// ValidationAlert is a data validation's error alert: errorStyle (stop,
// warning, information), errorTitle and error.
type ValidationAlert struct {
	Style string `json:"style,omitempty"`
	Title string `json:"title,omitempty"`
	Text  string `json:"text,omitempty"`
}

// Truncated is where a cut read resumes.
type Truncated struct {
	// Next is the rest of Range from the first row not read: "Budget!A501:D1000"
	// (for a whole-rows range, "Budget!501:1000"), its last row the
	// smaller of Range's and the last row a cell or a listed unit
	// reaches (ruling B53).
	Next string `json:"next"`
}

// Group is one --group entry (approved shape): the members
// of one shared-formula group inside the range, which fill the rectangle
// At, all holding F written relative to At's top-left cell, as Excel
// fills a formula down or across. Their cells are not repeated in Cells.
// A group whose members in the range do not fill a rectangle, or that
// has one member in the range, is not grouped: its cells stay in Cells.
type Group struct {
	At string `json:"at"`
	F  string `json:"f"`
}

// CellMap is read's `cells` object, encoded as it is filled: one buffer of
// `"A1":<entry>` members, never a map or a []model.Entry, so its memory
// is the output's. The zero CellMap is an empty object.
type CellMap struct {
	buf []byte
	n   int
}

// Add appends the entry of the cell at row, col in view. The caller adds
// cells in row-major order and each cell once (sheet.Scan guarantees
// order and uniqueness), and only entries Shown in view.
func (c *CellMap) Add(row, col int, e model.Entry, view model.View) {
	if !e.Shown(view) {
		return
	}
	if c.n > 0 {
		c.buf = append(c.buf, ',')
	}
	c.buf = append(c.buf, '"')
	c.buf = model.AppendCellKey(c.buf, row, col)
	c.buf = append(c.buf, '"', ':')
	c.buf = e.AppendJSON(c.buf, view)
	c.n++
}

// Len is the number of cells added.
func (c *CellMap) Len() int { return c.n }

// bufLen is the length of the encoded members so far, a point truncate
// can return to.
func (c *CellMap) bufLen() int { return len(c.buf) }

// truncate drops the members added after the buffer was buf bytes long
// and held n cells.
func (c *CellMap) truncate(buf, n int) {
	c.buf, c.n = c.buf[:buf], n
}

// MarshalJSON writes the object: "{" + members + "}".
func (c *CellMap) MarshalJSON() ([]byte, error) {
	out := make([]byte, 0, len(c.buf)+2)
	out = append(out, '{')
	out = append(out, c.buf...)
	out = append(out, '}')
	return out, nil
}

// FindResult is `xlsx find <file> <query>`.
type FindResult struct {
	Base        string       `json:"base"`
	ValuesStale bool         `json:"values_stale,omitempty"`
	Matches     []Match      `json:"matches"`
	Truncated   *FindCut     `json:"truncated,omitempty"`
	Notes       []model.Note `json:"notes"`
}

// Match is one matching cell (approved shape {"cell","value"}).
type Match struct {
	// Cell is the sheet-qualified address ("Budget!A1").
	Cell string `json:"cell"`
	// Value is the cell in the searched view: the value form for
	// --view values (model.Value.AppendJSON), the formula string
	// "=..." for --view formulas.
	Value RawJSON `json:"value"`
}

// FindCut is where a cut find stopped (approved shape: find
// has no --range to resume with): the last cell matched.
type FindCut struct {
	After string `json:"after"`
}

// RawJSON is a pre-encoded JSON value (encoding/json.RawMessage without
// importing encoding/json into the result types' users).
type RawJSON []byte

// MarshalJSON returns the bytes.
func (r RawJSON) MarshalJSON() ([]byte, error) {
	if len(r) == 0 {
		return []byte("null"), nil
	}
	return r, nil
}

// AutoFilterEntry is a sheet's filter (autoFilter) as read shows it:
// At, its range sheet-qualified ("Budget!A1:C10", the header row
// first); Columns, the columns whose criteria it can show faithfully,
// in stored order (left out when none). With
// "op":"range.set_auto_filter" added, an entry is the operation that
// writes it as it is (a no-op).
type AutoFilterEntry struct {
	At      string              `json:"at"`
	Columns []FilterColumnEntry `json:"columns,omitempty"`
}

// FilterColumnEntry is one filtered column: Column, its letter on the
// sheet ("B"); then either Values (the values shown, as stored) with
// Blank (blank cells shown too), or Custom (one or two conditions) with
// And (both must hold; else either).
type FilterColumnEntry struct {
	Column string              `json:"column"`
	Values []string            `json:"values,omitempty"`
	Blank  bool                `json:"blank,omitempty"`
	Custom []CustomFilterEntry `json:"custom,omitempty"`
	And    bool                `json:"and,omitempty"`
}

// CustomFilterEntry is one custom condition: Operator, the
// ST_FilterOperator value in snake_case ("equal", "greater_than"; an
// absent operator is the schema default, equal), and Value, as stored
// (* and ? are wildcards in Excel).
type CustomFilterEntry struct {
	Operator string `json:"operator"`
	Value    string `json:"value"`
}

package ops

import (
	"strings"
	"unicode/utf16"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// sheet.add's and sheet.rename's rules and help lists (designer-owned).
var (
	sheetAddRules = []Rule{
		rule("a sheet name is 1 to 31 characters, none of : \\ / ? * [ ], does not start or end with an apostrophe, and is not History", "name",
			func(o *SheetAdd) bool { return sheetNameProblem(o.Name) != "" },
			`{"op":"sheet.add","name":"Q1/Q2"}`),
		rule("as must match [A-Za-z_][A-Za-z0-9_]*", "as",
			func(o *SheetAdd) bool { return o.As != nil && !cli.ValidAlias(*o.As) },
			`{"op":"sheet.add","name":"New","as":"1x"}`),
	}
	sheetRenameRules = []Rule{
		rule("a sheet name is 1 to 31 characters, none of : \\ / ? * [ ], does not start or end with an apostrophe, and is not History", "name",
			func(o *SheetRename) bool { return sheetNameProblem(o.Name) != "" },
			`{"op":"sheet.rename","at":"sheet:Budget","name":""}`),
	}
	// renameAdjusts is what sheet.rename rewrites; renameRefuses what it
	// refuses (operation_failed, detail the construct).
	renameAdjusts = []string{
		"cell formulas on every sheet", "defined names",
		"conditional formatting and data validation formulas", "hyperlink locations, a drawing hyperlink's included",
		"table calculated-column and totals-row formulas",
		"extension-list formulas (x14 conditional formatting, data validation, sparklines)",
	}
	renameRefuses = []string{
		"a chart or chartEx whose series reference the sheet (c:f, cx:f)",
		"a pivot cache whose worksheet source names the sheet",
		"a reference to the sheet from another workbook (external link)",
		"a formula naming the sheet that does not lex cleanly",
		"a drawing shape whose text link names the sheet",
		"a form control (ctrlProp or legacy VML) whose formulas name the sheet",
		"a relationships part that cannot be read (what names the sheet could go unseen)",
		"a table that cannot be read (unreadable_target)",
	}
)

// sheet.duplicate's rules and refusal list.
var (
	sheetDuplicateRules = []Rule{
		rule("a sheet name is 1 to 31 characters, none of : \\ / ? * [ ], does not start or end with an apostrophe, and is not History", "name",
			func(o *SheetDuplicate) bool { return sheetNameProblem(o.Name) != "" },
			`{"op":"sheet.duplicate","at":"sheet:Budget","name":"Q1/Q2"}`),
		rule("as must match [A-Za-z_][A-Za-z0-9_]*", "as",
			func(o *SheetDuplicate) bool { return o.As != nil && !cli.ValidAlias(*o.As) },
			`{"op":"sheet.duplicate","at":"sheet:Budget","name":"Copy","as":"1x"}`),
		rule("to and position go together", "position",
			func(o *SheetDuplicate) bool { return (o.To == nil) != (o.Position == nil) },
			`{"op":"sheet.duplicate","at":"sheet:Budget","name":"Copy","position":"after"}`),
	}
	// duplicateRefuses is what sheet.duplicate refuses (operation_failed
	// at at, detail the construct, unless said).
	duplicateRefuses = []string{
		"a sheet that is not a worksheet (chartsheet, dialog or macro sheet)",
		"a workbook with a VBA project",
		"a sheet holding any part but printer settings (a table, drawing or chart, comments or VML drawing, pivot table or control)",
		"a hyperlink stored as a relationship to a part of the package",
		"a sheet-scoped name whose formula names the sheet but does not lex cleanly",
		"a relationships part that cannot be read (unreadable_target)",
		"a sheet holding a conditional format, filter or sort whose dxfId names no dxfs entry (unreadable_target)",
	}
)

// sheetNameProblem says what is wrong with a sheet name, "" when nothing
// (Excel's rules; the integrity check's sheet.name-* kinds).
func sheetNameProblem(name string) string {
	switch n := len(utf16.Encode([]rune(name))); {
	case n == 0:
		return "empty"
	case n > 31:
		return "longer than 31 characters"
	}
	if strings.ContainsAny(name, `:\/?*[]`) {
		return "holds one of : \\ / ? * [ ]"
	}
	if strings.HasPrefix(name, "'") || strings.HasSuffix(name, "'") {
		return "starts or ends with an apostrophe"
	}
	if strings.EqualFold(name, "History") {
		return "History is reserved"
	}
	for _, r := range name {
		if r < 0x20 {
			return "holds a control character"
		}
	}
	return ""
}

// sheet.set's rules (designer-owned).
var sheetSetRules = []Rule{
	rule("give state or freeze", "",
		func(o *SheetSet) bool { return o.State == nil && o.Freeze == nil },
		`{"op":"sheet.set","at":"sheet:Budget"}`),
	rule("state must be visible, hidden or very_hidden", "state",
		func(o *SheetSet) bool { _, ok := storedState[deref(o.State)]; return o.State != nil && !ok },
		`{"op":"sheet.set","at":"sheet:Budget","state":"veryHidden"}`),
	rule("freeze must be a cell such as B2, without a sheet or $", "freeze",
		func(o *SheetSet) bool {
			if o.Freeze == nil {
				return false
			}
			c, ok := formula.ParseCell(*o.Freeze)
			return !ok || c.RowAbs || c.ColAbs
		},
		`{"op":"sheet.set","at":"sheet:Budget","freeze":"Budget!B2"}`),
}

// deref is *p, or "" for nil.
func deref(p *string) string {
	if p == nil {
		return ""
	}
	return *p
}

// sheet.reorder's rules (designer-owned): the decoder checks the
// addresses and position; the rest needs the workbook.
var sheetReorderRules = []Rule{}

// sheet.delete's rules and help lists: at is the only field, so there
// are no document-independent rules.
var (
	sheetDeleteRules = []Rule{}
	// deleteAdjusts is what sheet.delete rewrites or removes;
	// deleteRefuses what it refuses (operation_failed, detail the
	// construct).
	deleteAdjusts = []string{
		"references to the sheet in cell formulas on other sheets (#REF!)",
		"references to its tables (#REF!)",
		"3-D spans with the sheet at an end (narrowed)",
		"defined names (#REF!; the sheet's own names are deleted)",
		"conditional formatting and data validation formulas",
		"the active tab",
		"the sheet's drawings, charts, images, comments and tables",
	}
	deleteRefuses = []string{
		"the only sheet, or the last visible sheet",
		"a workbook with a VBA project",
		"a sheet holding a pivot table, slicer, timeline or other unmodelled part",
		"a chart or chartEx on another sheet whose series reference the sheet (c:f, cx:f)",
		"another table's calculated-column or totals-row formula that reads the sheet or its tables",
		"a relationships part that cannot be read (what reads the sheet could go unseen)",
		"a table of the sheet that cannot be read (unreadable_target)",
		"a pivot cache whose source is the sheet or one of its tables",
		"slicer or timeline caches, when the sheet has tables",
		"an extension list on another sheet that names the sheet (x14 formats, sparklines)",
		"a function qualified by the sheet's name",
		"a reference whose rewrite would not be a valid formula (an intersection with the sheet's range)",
	}
)

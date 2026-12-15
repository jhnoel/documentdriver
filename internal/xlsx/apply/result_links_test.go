package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// sheetLinks is read's cell hyperlinks of every worksheet of a
// workbook, by the simple case fold of the sheet's name: for each, the
// entries by the address within the sheet (At after its last "!"),
// as JSON.
type sheetLinks map[string]map[string]string

// readSheetLinks reads the hyperlinks of every worksheet of data (read
// --sheet, whose hyperlinks are the whole sheet's). A sheet read cannot
// show cells of (a chartsheet, an unreadable part) has none.
func readSheetLinks(t *testing.T, data []byte) sheetLinks {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	out := sheetLinks{}
	for _, s := range wb.Sheets {
		c, err := read.Cells(data, read.CellsRequest{Sheet: s.ID, Limit: 1}, read.Options{})
		if err != nil {
			continue
		}
		m := map[string]string{}
		for _, h := range c.Hyperlinks {
			// The entry without its sheet, so that a renamed sheet's
			// links compare with their input.
			h.At = h.At[strings.LastIndexByte(h.At, '!')+1:]
			k, err := cli.Marshal(h)
			if err != nil {
				t.Fatal(err)
			}
			m[h.At] = string(k)
		}
		out[casefold.Simple(s.Name)] = m
	}
	return out
}

// linkMismatches holds R1 for cell hyperlinks: every hyperlink read
// shows on the output that the input did not show at the same address
// of the same sheet (the plan's renames followed), and every input
// hyperlink the output does not show there, is listed in changed: by a
// range unit holding its address, or, for a link that is new, gone or
// moved (no link at its address on the other side), by its sheet (a
// structural op lists the sheet it shifted). A link whose address
// stayed and whose fields read differently needs the range unit.
func linkMismatches(t *testing.T, in, out []byte, res *Result, renames [][2]string) []string {
	t.Helper()
	pre, post := readSheetLinks(t, in), readSheetLinks(t, out)
	// The output name of each input sheet, through the renames.
	now := map[string]string{}
	for k := range pre {
		now[k] = k
	}
	for _, rn := range renames {
		from, to := casefold.Simple(rn[0]), casefold.Simple(rn[1])
		for k, v := range now {
			if v == from {
				now[k] = to
			}
		}
	}
	inOf := map[string]map[string]string{}
	for k, v := range now {
		if _, ok := post[v]; ok {
			inOf[v] = pre[k]
		}
	}
	sheets := map[string]bool{}
	var ranges []model.Ref
	for _, id := range res.ChangedIDs {
		ref, err := model.ParseRef(id)
		if err != nil {
			continue
		}
		switch ref.Kind {
		case model.RefSheet:
			sheets[casefold.Simple(ref.Sheet)] = true
		case model.RefRange:
			ranges = append(ranges, ref)
		}
	}
	inRange := func(sheet, at string) bool {
		a, err := model.ParseRef(formula.SheetPrefix(sheet, "") + at)
		if err != nil || a.Kind != model.RefRange {
			return false
		}
		r1, c1, r2, c2 := a.Range.Bounds()
		return slices.ContainsFunc(ranges, func(r model.Ref) bool {
			if casefold.Simple(r.Sheet) != casefold.Simple(sheet) {
				return false
			}
			return r.Range.Contains(r1, c1) && r.Range.Contains(r2, c2)
		})
	}
	var bad []string
	for s, links := range post {
		was := inOf[s]
		for at, v := range links {
			old, had := was[at]
			switch {
			case had && old == v:
			case had && !inRange(s, at):
				bad = append(bad, "changed leaves out the hyperlink at "+s+"!"+at)
			case !had && !inRange(s, at) && !sheets[s]:
				bad = append(bad, "changed leaves out the new hyperlink at "+s+"!"+at)
			}
		}
		for at := range was {
			if _, has := links[at]; !has && !inRange(s, at) && !sheets[s] {
				bad = append(bad, "changed leaves out the hyperlink gone from "+s+"!"+at)
			}
		}
	}
	return bad
}

// linksBook has three sheets: Data, whose hyperlinks go to Target!A1
// (B2), to Other!A1 (C3:C4) and to a web page (D5); Target, with a
// link to its own C1 (A1); and Other and Spare, which no link names.
func linksBook() xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Data", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`,
			Tail: `<hyperlinks><hyperlink ref="B2" location="Target!A1"/><hyperlink ref="C3:C4" location="Other!A1" display="Other"/>` +
				`<hyperlink ref="D5" r:id="rIdL1"/></hyperlinks>`,
			Rels: []string{`<Relationship Id="rIdL1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com/" TargetMode="External"/>`}},
		{Name: "Target", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`,
			Tail: `<hyperlinks><hyperlink ref="A1" location="Target!C1"/></hyperlinks>`},
		{Name: "Other"},
		{Name: "Spare"},
	}}
}

// TestChangedLinkLocations holds R1 for hyperlink locations: a
// sheet.rename that rewrites a hyperlink's location lists the link's
// range (as read shows it, and as range.set_hyperlink lists it), on
// another sheet and on the renamed sheet; a rename no location names
// lists no link; there and back writes and lists nothing, alone or
// beside another edit; row and column shifts move a link's range (the
// sheet is listed) and leave every location as it was, so another
// sheet's links are not listed. Each result must also agree with read
// (resultMismatches, which holds linkMismatches).
func TestChangedLinkLocations(t *testing.T) {
	rename := func(from, to string) ops.Spec {
		return &ops.SheetRename{At: ops.AtSheet(model.SheetID(from)), Name: to}
	}
	cases := []struct {
		name    string
		specs   []ops.Spec
		changed []string
		parts   bool // whether the plan writes
	}{
		{"rename a sheet a link on another sheet names", []ops.Spec{rename("Other", "Else")},
			[]string{"Data!C3:C4", "sheet:Else"}, true},
		{"rename a sheet links on itself and on another sheet name", []ops.Spec{rename("Target", "Dest")},
			[]string{"Data!B2", "sheet:Dest", "Dest!A1"}, true},
		{"rename a sheet no link names", []ops.Spec{rename("Spare", "Free")},
			[]string{"sheet:Free"}, true},
		{"rename there and back", []ops.Spec{rename("Other", "Else"), rename("Else", "Other")},
			[]string{}, false},
		{"rename there and back beside a cell", []ops.Spec{rename("Other", "Else"),
			&ops.CellSet{At: ops.AtCell("Spare!A1"), Value: ops.Str("x")}, rename("Else", "Other")},
			[]string{"sheet:Other", "Spare!A1"}, true},
		// The format is not in what dropSameLinks compares: the range is
		// listed because range.format listed it, not for its link.
		{"range.format of a link's range, rename there and back", []ops.Spec{
			&ops.RangeFormat{At: ops.AtRange("Data!C3:C4"), Bold: ops.Ptr(true)}, rename("Other", "Else"), rename("Else", "Other")},
			[]string{"Data!C3:C4", "sheet:Other"}, true},
		{"row.insert above the links", []ops.Spec{&ops.RowInsert{At: ops.AtRows("Data!1:1"), Position: ops.Before}},
			[]string{"sheet:Data"}, true},
		{"row.insert on the sheet a link names", []ops.Spec{&ops.RowInsert{At: ops.AtRows("Target!1:1"), Position: ops.Before}},
			[]string{"sheet:Target"}, true},
		{"column.delete on the sheet a link names, with the link on it", []ops.Spec{&ops.ColumnDelete{At: ops.AtCols("Target!A:A")}},
			[]string{"sheet:Target"}, true},
		{"row.delete of a link's row", []ops.Spec{&ops.RowDelete{At: ops.AtRows("Data!2:2")}},
			[]string{"sheet:Data"}, true},
		{"rename then row.insert above the link", []ops.Spec{rename("Other", "Else"),
			&ops.RowInsert{At: ops.AtRows("Data!1:1"), Position: ops.Before}},
			[]string{"Data!C4:C5", "sheet:Else", "sheet:Data"}, true},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, linksBook(), c.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if out == nil {
					out = in
				}
				if !slices.Equal(res.ChangedIDs, c.changed) {
					t.Errorf("changed %q, want %q", res.ChangedIDs, c.changed)
				}
				if (len(res.Parts) > 0) != c.parts {
					t.Errorf("parts %q, want writes %v", res.Parts, c.parts)
				}
				if bad := resultMismatches(t, in, out, res, specRenames(c.specs)...); len(bad) > 0 {
					t.Errorf("result disagrees with read: %q", bad)
				}
			})
		})
	}
}

// linkPlans returns the sweep's hyperlink location plans for data (wb
// its workbook summary): where a cell hyperlink on some worksheet has a
// location on another sheet of the workbook, that sheet renamed, renamed
// there and back, and renamed there and back with cell set in between.
func linkPlans(data []byte, wb *read.WorkbookResult, cell string) []resultPlan {
	for _, e := range wb.Sheets {
		c, err := read.Cells(data, read.CellsRequest{Sheet: e.ID, Limit: 1}, read.Options{})
		if err != nil {
			continue
		}
		for _, h := range c.Hyperlinks {
			ref, err := model.ParseRef(h.Location)
			if err != nil || ref.Kind != model.RefRange || casefold.Simple(ref.Sheet) == casefold.Simple(e.Name) ||
				!slices.ContainsFunc(wb.Sheets, func(s read.SheetEntry) bool { return s.Name == ref.Sheet }) {
				continue
			}
			there := &ops.SheetRename{At: ops.AtSheet(model.SheetID(ref.Sheet)), Name: "DdLinkTarget"}
			back := &ops.SheetRename{At: ops.AtSheet(model.SheetID("DdLinkTarget")), Name: ref.Sheet}
			return []resultPlan{
				{"linked sheet rename", []ops.Spec{there}},
				{"linked sheet rename there and back", []ops.Spec{there, back}},
				{"linked sheet rename there and back beside a cell", []ops.Spec{there, &ops.CellSet{At: ops.AtCell(cell), Value: ops.Str("x")}, back}},
			}
		}
	}
	return nil
}

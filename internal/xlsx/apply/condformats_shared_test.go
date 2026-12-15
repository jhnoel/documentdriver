package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Conditional formats whose blocks share or overlap a range: read lists
// each block, and each entry sent back names its block by the
// priorities of its rules.

// cfShared are the blocks of the Shared sheet, in stored order:
//
//	0-2 three blocks at D20, one cell_is rule each, as LibreOffice
//	    writes them (libreoffice-core tdf148820.xlsx: five);
//	3-4 overlapping blocks A7:D7 and A7 (tdf170298.xlsx: A7:AP7 and A7,
//	    in the other order);
//	5   two rules sharing priority 6 (closedxml
//	    TemplateWithTableSourcePivotTables.xlsx);
//	6-7 cell_is rules with more formulas than their operator takes, one
//	    of them empty (closedxml Extra_formulas_CellIs_type.xlsx), the
//	    first beside a duplicate_values rule;
//	8-9 two blocks at E5 sharing priority 9 (LibreOffice writes blocks
//	    sharing priorities: libreoffice-core formats.xlsx).
var cfShared = []string{
	`<conditionalFormatting sqref="D20"><cfRule type="cellIs" priority="1" stopIfTrue="1" operator="equal"><formula>"A"</formula></cfRule></conditionalFormatting>`,
	`<conditionalFormatting sqref="D20"><cfRule type="cellIs" priority="2" stopIfTrue="1" operator="equal"><formula>"B"</formula></cfRule></conditionalFormatting>`,
	`<conditionalFormatting sqref="D20"><cfRule type="cellIs" priority="3" stopIfTrue="1" operator="equal"><formula>"C"</formula></cfRule></conditionalFormatting>`,
	`<conditionalFormatting sqref="A7:D7"><cfRule type="expression" dxfId="1" priority="4"><formula>AND(A$6&lt;&gt;"Growth",A$6&lt;&gt;"")</formula></cfRule></conditionalFormatting>`,
	`<conditionalFormatting sqref="A7"><cfRule type="expression" priority="5" aboveAverage="0" equalAverage="0" bottom="0" percent="0" rank="0" text="" dxfId="0"><formula>AND(NOT(ISBLANK(A$6)),ISBLANK(A7))</formula></cfRule></conditionalFormatting>`,
	`<conditionalFormatting sqref="A2:D2"><cfRule type="expression" priority="6"><formula>$F2="Real"</formula></cfRule><cfRule type="expression" priority="6"><formula>$F2="Nominal"</formula></cfRule></conditionalFormatting>`,
	`<conditionalFormatting sqref="B30"><cfRule type="cellIs" dxfId="0" priority="7" operator="between"><formula>$D$2</formula><formula>$E$2</formula><formula>$F$2</formula></cfRule><cfRule type="duplicateValues" priority="10"/></conditionalFormatting>`,
	`<conditionalFormatting sqref="B31"><cfRule type="cellIs" dxfId="0" priority="8" operator="notBetween"><formula></formula><formula>$D$3</formula><formula>$E$3</formula></cfRule></conditionalFormatting>`,
	`<conditionalFormatting sqref="E5"><cfRule type="uniqueValues" priority="9"/></conditionalFormatting>`,
	`<conditionalFormatting sqref="E5"><cfRule type="duplicateValues" priority="9"/></conditionalFormatting>`,
}

// cfSharedBook is a workbook whose sheet Shared holds cfShared.
func cfSharedBook() xlsxtest.Book {
	return xlsxtest.Book{
		Dxfs: cfDxfs,
		Sheets: []xlsxtest.Sheet{{Name: "Shared", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`,
			Tail: strings.Join(cfShared, "")}},
	}
}

// sharedEntries returns read --sheet's conditional_formats of Shared in
// data.
func sharedEntries(t *testing.T, data []byte) []read.CondFormatEntry {
	t.Helper()
	c, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Shared"}, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	return c.ConditionalFormats
}

// sharedBlocks returns the stored conditionalFormatting elements of the
// Shared sheet in data, in order.
func sharedBlocks(t *testing.T, data []byte) []string {
	t.Helper()
	part := partOf(t, data, "xl/worksheets/sheet1.xml")
	var out []string
	for {
		i := strings.Index(part, "<conditionalFormatting")
		if i < 0 {
			return out
		}
		j := strings.Index(part[i:], "</conditionalFormatting>")
		if j < 0 {
			t.Fatalf("unterminated block in %s", part[i:])
		}
		end := i + j + len("</conditionalFormatting>")
		out = append(out, part[i:end])
		part = part[end:]
	}
}

// TestCondFormatsSharedIdentity: every block read lists on a sheet whose
// blocks share and overlap ranges, sent back alone through its JSON,
// writes nothing; so do all of them in one plan.
func TestCondFormatsSharedIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, cfSharedBook())
		entries := sharedEntries(t, before)
		if len(entries) != len(cfShared) {
			t.Fatalf("read %d blocks, want %d", len(entries), len(cfShared))
		}
		var all []string
		for k, e := range entries {
			b, err := cli.Marshal(e)
			if err != nil {
				t.Fatal(err)
			}
			op := `{"op":"range.set_conditional_format",` + string(b[1:])
			all = append(all, op)
			p, errs := ops.ParsePlan([]byte(`{"ops":[` + op + `]}`))
			if len(errs) > 0 {
				t.Errorf("block %d %s: %v", k, op, errs)
				continue
			}
			res, err := Run(in, p, Options{DryRun: true})
			switch {
			case err != nil:
				t.Errorf("block %d %s: %v", k, op, err)
			case len(res.Parts) != 0 || len(res.Changed) != 0:
				t.Errorf("block %d %s: parts %v, changed %s", k, op, res.Parts, res.Changed)
			}
		}
		p, errs := ops.ParsePlan([]byte(`{"ops":[` + strings.Join(all, ",") + `]}`))
		if len(errs) > 0 {
			t.Fatal(errs)
		}
		if res, err := Run(in, p, Options{DryRun: true}); err != nil {
			t.Errorf("all blocks: %v", err)
		} else if len(res.Parts) != 0 {
			t.Errorf("all blocks: parts %v", res.Parts)
		}
	})
}

// TestCondFormatsSharedSetOne: an entry whose rules give the priorities
// of one block at its areas changes that block alone: read shows the
// new rules for it and every other block as before, and every other
// block keeps its bytes, in place.
func TestCondFormatsSharedSetOne(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, cfSharedBook())
		was := sharedEntries(t, before)
		oldBlocks := sharedBlocks(t, before)
		for _, c := range []struct {
			name  string
			block int
			op    *ops.RangeSetConditionalFormat
			want  string
		}{
			{"one of three at one cell", 1,
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!D20"), Rules: []cfRule{{Type: "cell_is", Priority: ops.Ptr(2), Operator: ops.Ptr("equal"), Formulas: []string{`="Z"`}}}},
				`{"at":"Shared!D20","rules":[{"type":"cell_is","priority":2,"operator":"equal","formulas":["=\"Z\""]}]}`},
			{"the block inside another's range", 4,
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!A7"), Rules: []cfRule{{Type: "expression", Priority: ops.Ptr(5), Formulas: []string{"=ISBLANK(A7)"}, StopIfTrue: ops.Ptr(true)}}},
				`{"at":"Shared!A7","rules":[{"type":"expression","priority":5,"formulas":["=ISBLANK(A7)"],"stop_if_true":true}]}`},
			{"the block around another", 3,
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!A7:D7"), Rules: []cfRule{{Type: "unique_values", Priority: ops.Ptr(4)}}},
				`{"at":"Shared!A7:D7","rules":[{"type":"unique_values","priority":4}]}`},
			{"a shared priority kept by both rules", 5,
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!A2:D2"), Rules: []cfRule{{Type: "expression", Priority: ops.Ptr(6), Formulas: []string{`=$F2="Real"`}}, {Type: "expression", Priority: ops.Ptr(6), Formulas: []string{`=$F2="Other"`}}}},
				`{"at":"Shared!A2:D2","rules":[{"type":"expression","priority":6,"formulas":["=$F2=\"Real\""]},{"type":"expression","priority":6,"formulas":["=$F2=\"Other\""]}]}`},
			{"a rule beside one with more formulas than it takes", 6,
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!B30"), Rules: []cfRule{{Type: "cell_is", Priority: ops.Ptr(7), Operator: ops.Ptr("between"), Formulas: []string{"=$D$2", "=$E$2", "=$F$2"}, Dxf: &ops.CondDxf{Color: ops.Ptr("9C0006"), Fill: ops.Ptr("FFC7CE")}}, {Type: "duplicate_values", Priority: ops.Ptr(10), StopIfTrue: ops.Ptr(true)}}},
				`{"at":"Shared!B30","rules":[{"type":"cell_is","priority":7,"operator":"between","formulas":["=$D$2","=$E$2","=$F$2"],"dxf":{"color":"9C0006","fill":"FFC7CE"}},{"type":"duplicate_values","priority":10,"stop_if_true":true}]}`},
			{"a new priority for the named block", 0,
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!D20"), Rules: []cfRule{{Type: "cell_is", Priority: ops.Ptr(1), Operator: ops.Ptr("equal"), Formulas: []string{`="A"`}, StopIfTrue: ops.Ptr(true)}, {Type: "duplicate_values", Priority: ops.Ptr(40)}}},
				`{"at":"Shared!D20","rules":[{"type":"cell_is","priority":1,"operator":"equal","formulas":["=\"A\""],"stop_if_true":true},{"type":"duplicate_values","priority":40}]}`},
		} {
			t.Run(c.name, func(t *testing.T) {
				out := filepath.Join(t.TempDir(), "out.xlsx")
				if _, err := Run(in, ops.NewPlan(c.op), Options{Out: out}); err != nil {
					t.Fatal(err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				got := sharedEntries(t, written)
				blocks := sharedBlocks(t, written)
				if len(got) != len(was) || len(blocks) != len(oldBlocks) {
					t.Fatalf("%d blocks read, %d stored; want %d", len(got), len(blocks), len(was))
				}
				for k := range got {
					g, err := cli.Marshal(got[k])
					if err != nil {
						t.Fatal(err)
					}
					w, err := cli.Marshal(was[k])
					if err != nil {
						t.Fatal(err)
					}
					switch {
					case k == c.block && string(g) != c.want:
						t.Errorf("block %d reads %s, want %s", k, g, c.want)
					case k != c.block && string(g) != string(w):
						t.Errorf("untargeted block %d reads %s, was %s", k, g, w)
					case k != c.block && blocks[k] != oldBlocks[k]:
						t.Errorf("untargeted block %d stored %s, was %s", k, blocks[k], oldBlocks[k])
					}
				}
			})
		}
		// An entry that names no block's priority sets the range's
		// conditional format, replacing every block inside it; its rule
		// takes the priority of the first one's.
		out := filepath.Join(t.TempDir(), "out.xlsx")
		op := &ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!D20"), Rules: []cfRule{{Type: "unique_values"}}}
		if _, err := Run(in, ops.NewPlan(op), Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if got, want := condFormatsOf(t, written, "Shared!D20"), `[{"at":"Shared!D20","rules":[{"type":"unique_values","priority":1}]}]`; got != want {
			t.Errorf("unnamed set: got %s, want %s", got, want)
		}
	})
}

// TestCondFormatsSharedRefused: what a set at shared or overlapping
// ranges refuses, with the code and path.
func TestCondFormatsSharedRefused(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cfSharedBook())
		for _, c := range []struct {
			name, code, path string
			op               *ops.RangeSetConditionalFormat
		}{
			{"priorities of two blocks at the range", cli.CodeOperationFailed, "ops[0].rules",
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!D20"), Rules: []cfRule{{Type: "cell_is", Priority: ops.Ptr(1), Operator: ops.Ptr("equal"), Formulas: []string{`="A"`}}, {Type: "unique_values", Priority: ops.Ptr(2)}}}},
			{"a priority the overlapping block holds", cli.CodeOperationFailed, "ops[0].rules[1].priority",
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!A7"), Rules: []cfRule{{Type: "expression", Priority: ops.Ptr(5), Formulas: []string{"=ISBLANK(A7)"}}, {Type: "unique_values", Priority: ops.Ptr(4)}}}},
			{"two blocks sharing the named priority", cli.CodeOperationFailed, "ops[0].rules",
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!E5"), Rules: []cfRule{{Type: "unique_values", Priority: ops.Ptr(9), StopIfTrue: ops.Ptr(true)}}}},
			{"a changed rule with more formulas than it takes", cli.CodeInvalidOperation, "ops[0].rules",
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!B30"), Rules: []cfRule{{Type: "cell_is", Priority: ops.Ptr(7), Operator: ops.Ptr("between"), Formulas: []string{"=$D$2", "=$E$2", "=$F$2"}, StopIfTrue: ops.Ptr(true)}, {Type: "duplicate_values", Priority: ops.Ptr(10)}}}},
			{"a changed rule with an empty formula", cli.CodeInvalidOperation, "ops[0].rules",
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!B31"), Rules: []cfRule{{Type: "cell_is", Priority: ops.Ptr(8), Operator: ops.Ptr("not_between"), Formulas: []string{"=", "=$D$3"}}}}},
			{"a new rule taking a shared priority", cli.CodeInvalidOperation, "ops[0].rules",
				&ops.RangeSetConditionalFormat{At: ops.AtSqref("Shared!A2:D2"), Rules: []cfRule{{Type: "expression", Priority: ops.Ptr(6), Formulas: []string{`=$F2="Real"`}}, {Type: "expression", Priority: ops.Ptr(6), Formulas: []string{`=$F2="Nominal"`}}, {Type: "unique_values", Priority: ops.Ptr(6)}}}},
		} {
			t.Run(c.name, func(t *testing.T) {
				_, err := Run(in, ops.NewPlan(c.op), Options{DryRun: true})
				code, path := errCodePath(err)
				if code != c.code || path != c.path {
					t.Errorf("got %s at %s (%v), want %s at %s", code, path, err, c.code, c.path)
				}
			})
		}
	})
}

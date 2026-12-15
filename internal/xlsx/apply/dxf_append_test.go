package apply

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// A plan's new dxfs entry never lands on an index a reference the
// input already names (ruling C13): the input's reference would take
// the plan's format, its bytes the same and its meaning not. The append
// is refused, unreadable_target at the rule's dxf; reusing an entry the
// list holds is not an append and applies.

// danglingBook is cfBook with a dxfs list of two entries, Budget's rules
// naming entries 0 and 1 only, and Other's unique rule naming id.
func danglingBook(id string) xlsxtest.Book {
	b := cfBook()
	b.Dxfs = cfDxfs[:2]
	b.Sheets[0].Tail = strings.ReplaceAll(b.Sheets[0].Tail, `dxfId="2"`, `dxfId="0"`)
	b.Sheets[1].Tail = strings.Replace(b.Sheets[1].Tail, `dxfId="2"`, `dxfId="`+id+`"`, 1)
	return b
}

// newDxf returns the i-th of a run of formats the dxfs lists below do
// not hold.
func newDxf(i int) *ops.CondDxf {
	return &ops.CondDxf{Fill: ops.Ptr("1234" + string(rune('A'+i)) + "0")}
}

// wantDxfRefused runs specs on in into a new file and fails unless the
// plan is refused unreadable_target at path with detail, writing
// nothing.
func wantDxfRefused(t *testing.T, label, in, path, detail string, specs ...ops.Spec) {
	t.Helper()
	out := filepath.Join(t.TempDir(), "out.xlsx")
	_, err := Run(in, ops.NewPlan(specs...), Options{Out: out})
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != path || e.Detail != detail {
		t.Errorf("%s: got %v (%#v), want unreadable_target at %s with detail %q", label, err, e, path, detail)
	}
	if _, serr := os.Stat(out); !errors.Is(serr, os.ErrNotExist) {
		t.Errorf("%s: a refused plan wrote a file", label)
	}
}

// TestDxfAppendDangling (ruling C13): with dxfs count 2 and a rule on
// Other naming dxfId 2, a conditional format on Budget needing a new
// format is refused at its dxf and writes nothing; one whose format is
// entry 0 applies and names 0.
func TestDxfAppendDangling(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, danglingBook("2"))
		wantDxfRefused(t, "new format", in, "ops[0].rules[0].dxf",
			"a conditional format the plan does not edit names dxfs entry 2, which does not exist; the tool does not add a format there",
			setCF("Budget!J1:J5", madeDxfA))
		res, data := runPlan(t, in, setCF("Budget!J1:J5", &ops.CondDxf{Color: ops.Ptr("9C0006"), Fill: ops.Ptr("FFC7CE")}))
		if res.Saved == "" {
			t.Fatal("reusing entry 0: nothing saved")
		}
		if got := condFormatsOf(t, data, "Budget!J1:J5"); !strings.Contains(got, cfDxf0) {
			t.Errorf("reusing entry 0: J1:J5 reads %s", got)
		}
		if count, dxfs := dxfsOf(t, data); count != "2" || len(dxfs) != 2 {
			t.Errorf("reusing entry 0: dxfs count %s, %d entries; want 2, 2", count, len(dxfs))
		}
		if !strings.Contains(partOf(t, data, "xl/worksheets/sheet1.xml"), `<conditionalFormatting sqref="J1:J5"><cfRule type="cellIs" dxfId="0"`) {
			t.Error("reusing entry 0: the new rule does not name dxfId 0")
		}
	})
}

// TestDxfAppendPastDangling (ruling C13): dxfId 5 dangling with count
// 2: a plan making entries 2, 3 and 4 applies; one whose fourth append
// would take 5 is refused at that op.
func TestDxfAppendPastDangling(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, danglingBook("5"))
		three := []ops.Spec{setCF("Budget!J1", newDxf(0)), setCF("Budget!J2", newDxf(1)), setCF("Budget!J3", newDxf(2))}
		res, data := runPlan(t, in, three...)
		if res.Saved == "" {
			t.Fatal("three appends: nothing saved")
		}
		if count, dxfs := dxfsOf(t, data); count != "5" || len(dxfs) != 5 {
			t.Errorf("three appends: dxfs count %s, %d entries; want 5, 5", count, len(dxfs))
		}
		wantDxfRefused(t, "fourth append", in, "ops[3].rules[0].dxf",
			"a conditional format the plan does not edit names dxfs entry 5, which does not exist; the tool does not add a format there",
			append(three, setCF("Budget!J4", newDxf(3)))...)
	})
}

// TestDxfAppendTableRefs (ruling C13): a dangling id in a table's
// dataDxfId, and in a table style's tableStyleElement, refuses the
// append the same way.
func TestDxfAppendTableRefs(t *testing.T) {
	xlsxtest.Skip(t, func() {
		table := danglingBook("0")
		table.Sheets[1].Rows = `<row r="1"><c r="A1" t="inlineStr"><is><t>H</t></is></c></row><row r="2"><c r="A2"><v>5</v></c></row>`
		table.Sheets[1].Dimension = "A1:A2"
		table.Sheets[1].Tables = []string{`<table id="1" name="T" displayName="T" ref="A1:A2" dataDxfId="2"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="H"/></tableColumns></table>`}
		in, _ := hlWrite(t, table)
		wantDxfRefused(t, "table dataDxfId", in, "ops[0].rules[0].dxf",
			"a table the plan does not edit names dxfs entry 2, which does not exist; the tool does not add a format there",
			setCF("Budget!J1:J5", madeDxfA))

		style := danglingBook("0")
		style.NoStyles = true
		style.Rels = []string{`<Relationship Id="rIdS" Type="` + ctypes.RelStyles + `" Target="styles.xml"/>`}
		style.Parts = []xlsxtest.Part{{Name: "xl/styles.xml", ContentType: ctypes.CTSpreadsheetmlStyles, Body: `<styleSheet xmlns="` + xlsxtest.NSMain + `">` +
			`<fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders>` +
			`<cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="1"><xf xfId="0"/></cellXfs>` +
			`<dxfs count="2">` + cfDxfs[0] + cfDxfs[1] + `</dxfs>` +
			`<tableStyles count="1"><tableStyle name="S" count="1"><tableStyleElement type="wholeTable" dxfId="2"/></tableStyle></tableStyles></styleSheet>`}}
		in, _ = hlWrite(t, style)
		wantDxfRefused(t, "tableStyleElement", in, "ops[0].rules[0].dxf",
			"a table style the plan does not edit names dxfs entry 2, which does not exist; the tool does not add a format there",
			setCF("Budget!J1:J5", madeDxfA))
	})
}

// TestDxfAppendAfterDelete (ruling C13): the plan's own edits count. A
// plan that deletes the dangling rule first and then sets a new format
// applies; so does one that appends, deletes the dangling rule, then
// appends at the index it named.
func TestDxfAppendAfterDelete(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, danglingBook("2"))
		res, data := runPlan(t, in, deleteCF("Other!A1:A5"), setCF("Budget!J1:J5", madeDxfA))
		if res.Saved == "" {
			t.Fatal("delete then set: nothing saved")
		}
		if got := condFormatsOf(t, data, "Budget!J1:J5"); !strings.Contains(got, madeDxfAShown) {
			t.Errorf("delete then set: J1:J5 reads %s", got)
		}
		in, _ = hlWrite(t, danglingBook("3"))
		res, data = runPlan(t, in, setCF("Budget!J1", newDxf(0)), deleteCF("Other!A1:A5"), setCF("Budget!J2", newDxf(1)))
		if res.Saved == "" {
			t.Fatal("set, delete, set: nothing saved")
		}
		if count, dxfs := dxfsOf(t, data); count != "4" || len(dxfs) != 4 {
			t.Errorf("set, delete, set: dxfs count %s, %d entries; want 4, 4", count, len(dxfs))
		}
	})
}

// TestDuplicateDanglingDxf (ruling C13): sheet.duplicate of a sheet
// holding a rule whose dxfId names no entry would write a second
// dangling reference, the tool's own: refused at the op,
// unreadable_target at at, the detail naming the rule's range and id,
// nothing written; never invalid_output from the gate at save.
func TestDuplicateDanglingDxf(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := cfBook()
		book.Sheets[0].Tail = strings.Replace(book.Sheets[0].Tail, `<cfRule type="duplicateValues" dxfId="0"`, `<cfRule type="duplicateValues" dxfId="7"`, 1)
		in, _ := hlWrite(t, book)
		wantDxfRefused(t, "duplicate", in, "ops[0].at",
			"the conditional format on Budget!G1:G5 names dxfs entry 7, which does not exist; a copy would name it again",
			&ops.SheetDuplicate{At: ops.AtSheet("sheet:Budget"), Name: "Copy"})
	})
}

// withoutDxfIDs returns b with no conditional format rule naming a dxfs
// entry: for the rows on an empty or missing dxfs list, whose rules
// would otherwise name the entries a plan appends (ruling C13 refuses
// those appends).
func withoutDxfIDs(b xlsxtest.Book) xlsxtest.Book {
	sheets := slices.Clone(b.Sheets)
	for i := range sheets {
		sheets[i].Tail = regexp.MustCompile(` dxfId="\d+"`).ReplaceAllString(sheets[i].Tail, "")
	}
	b.Sheets = sheets
	return b
}

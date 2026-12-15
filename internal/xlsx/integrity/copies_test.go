package integrity

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// The parts of copyBook's sheets, by position.
const (
	copySheet1 = "/xl/worksheets/sheet1.xml"
	copySheet2 = "/xl/worksheets/sheet2.xml"
	copySheet3 = "/xl/worksheets/sheet3.xml"
)

// copySource is a worksheet with two defects the input already has: a
// cell naming cellXfs entry 5, which does not exist, and an empty
// mergeCells (the schema requires a mergeCell in it).
func copySource(name string) xlsxtest.Sheet {
	return xlsxtest.Sheet{Name: name, Rows: `<row r="1"><c r="A1" s="5"><v>1</v></c></row>`, Tail: `<mergeCells count="0"/>`}
}

// copyBook returns the package of a workbook with the given sheets.
func copyBook(t *testing.T, sheets ...xlsxtest.Sheet) []byte {
	t.Helper()
	data, err := (&xlsxtest.Book{Sheets: sheets}).Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return data
}

// TestGateCopies: a part the plan added as a copy of an input part
// (Scope.Copies) may hold the findings its source held in the input,
// as often as the source held them: they are the input's defects,
// carried, not the tool's (contract §10). Anything more, or anything
// in a copy of a part the input lacks, is introduced as before.
func TestGateCopies(t *testing.T) {
	in := copyBook(t, copySource("A"))
	copied := copyBook(t, copySource("A"), copySource("B"))
	scope := func(copies map[string]string, parts ...string) Scope {
		return Scope{Parts: parts, Copies: copies}
	}
	introduced := func(t *testing.T, err error, want ...Kind) {
		t.Helper()
		var g *GateFailure
		if !errors.As(err, &g) {
			t.Fatalf("gate: %v, want a refusal of %v", err, want)
		}
		var got []Kind
		for _, f := range g.Introduced {
			got = append(got, f.Kind)
		}
		if len(got) != len(want) {
			t.Fatalf("introduced %v, want %v", got, want)
		}
		for i := range want {
			if got[i] != want[i] {
				t.Fatalf("introduced %v, want %v", got, want)
			}
		}
	}

	t.Run("a copy carries its source's defects", func(t *testing.T) {
		after, err := GateScoped(in, copied, scope(map[string]string{copySheet2: copySheet1}, copySheet2))
		if err != nil {
			t.Fatalf("gate refused the source's own defects in its copy: %v", err)
		}
		// They are still findings of the output (reported as hazards).
		for _, k := range []Kind{WorksheetEmpty, WorksheetStyle} {
			if !after.Has(Finding{Kind: k, Part: copySheet2, Key: map[Kind]string{WorksheetEmpty: "mergeCells", WorksheetStyle: "5"}[k]}) {
				t.Errorf("the copy's %s is not among the output's findings: %v", k, after.Kinds())
			}
		}
	})
	t.Run("a copy's findings name its source sheet", func(t *testing.T) {
		// Rulings C17, C21: the agent is told where a carried defect came
		// from, by the input sheet's address, in vsdx's wording;
		// a copy of a copy names the input sheet. The label is not part
		// of a finding's identity.
		out := copyBook(t, copySource("A"), copySource("B"), copySource("C"))
		copies := map[string]string{copySheet2: copySheet1, copySheet3: copySheet2}
		after, err := GateScoped(in, out, scope(copies, copySheet2, copySheet3))
		if err != nil {
			t.Fatalf("gate: %v", err)
		}
		n := 0
		for _, k := range after.Kinds() {
			if k.Part != copySheet2 && k.Part != copySheet3 {
				continue
			}
			n++
			if k.From != "sheet:A" || !strings.HasSuffix(k.String(), "; copied from sheet:A, which has it in the input") {
				t.Errorf("%s: From %q", k, k.From)
			}
			if !after.Has(k) || !after.Has(Finding{Kind: k.Kind, Part: k.Part, Key: k.Key}) || after.Count(k) != 1 {
				t.Errorf("%s: Has and Count do not ignore From", k)
			}
		}
		if n != 4 {
			t.Errorf("%d findings in the copies, want 4: %v", n, after.Kinds())
		}
	})
	t.Run("the same part not declared a copy is refused", func(t *testing.T) {
		_, err := GateScoped(in, copied, scope(nil, copySheet2))
		introduced(t, err, WorksheetEmpty, WorksheetStyle)
	})
	t.Run("more of a kind than the source had is refused", func(t *testing.T) {
		more := copySource("B")
		more.Rows = `<row r="1"><c r="A1" s="5"><v>1</v></c><c r="B1" s="5"><v>2</v></c></row>`
		out := copyBook(t, copySource("A"), more)
		_, err := GateScoped(in, out, scope(map[string]string{copySheet2: copySheet1}, copySheet2))
		introduced(t, err, WorksheetStyle)
	})
	t.Run("a kind the source lacks is refused", func(t *testing.T) {
		other := copySource("B")
		other.Rows = `<row r="1"><c r="A1" s="7"><v>1</v></c></row>`
		out := copyBook(t, copySource("A"), other)
		_, err := GateScoped(in, out, scope(map[string]string{copySheet2: copySheet1}, copySheet2))
		introduced(t, err, WorksheetStyle)
	})
	t.Run("a copy of a copy carries the input's defects", func(t *testing.T) {
		out := copyBook(t, copySource("A"), copySource("B"), copySource("C"))
		copies := map[string]string{copySheet2: copySheet1, copySheet3: copySheet2}
		if _, err := GateScoped(in, out, scope(copies, copySheet2, copySheet3)); err != nil {
			t.Fatalf("gate refused a copy of a copy: %v", err)
		}
	})
	t.Run("a copy of a part the input lacks carries nothing", func(t *testing.T) {
		out := copyBook(t, copySource("A"), copySource("B"), copySource("C"))
		// sheet2 is new (not a copy); sheet3 copies it.
		_, err := GateScoped(in, out, scope(map[string]string{copySheet3: copySheet2}, copySheet2, copySheet3))
		var g *GateFailure
		if !errors.As(err, &g) {
			t.Fatalf("gate: %v", err)
		}
		for _, f := range g.Introduced {
			if f.Part != copySheet2 && f.Part != copySheet3 {
				t.Errorf("introduced %v outside the new parts", f)
			}
		}
		if len(g.Introduced) != 4 {
			t.Errorf("introduced %v, want both defects in both new parts", g.Introduced)
		}
	})
	t.Run("a cycle in copies ends", func(t *testing.T) {
		copies := map[string]string{copySheet2: copySheet3, copySheet3: copySheet2}
		_, err := GateScoped(in, copied, scope(copies, copySheet2))
		introduced(t, err, WorksheetEmpty, WorksheetStyle)
	})
	t.Run("part names compare as part names", func(t *testing.T) {
		copies := map[string]string{"/XL/worksheets/Sheet2.xml": "/xl/Worksheets/sheet1.XML"}
		if _, err := GateScoped(in, copied, scope(copies, copySheet2)); err != nil {
			t.Fatalf("gate: %v", err)
		}
	})
}

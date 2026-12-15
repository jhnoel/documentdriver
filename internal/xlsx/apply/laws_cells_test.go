package apply

import (
	"encoding/json"
	"errors"
	"fmt"
	"math/rand/v2"
	"os"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// cellsBook is a workbook whose cells store values in the forms a
// writer of this tool never produces, each read as a plain value or a
// formula: a shared string, a formula with its cached value (and a
// calcChain naming it), numbers stored as "10.0" and with trailing
// zeros, an error with value metadata (an in-cell picture), a shared
// formula's master and child, a date, a boolean, a t="str" formula
// result, a style-only cell, an empty <f> with a cached error (read
// shows the value only) and a two-cell array formula. Sheet Plain asks for a full calculation
// already, so that a write there changes no other part.
func cellsBook() xlsxtest.Book {
	return xlsxtest.Book{
		SST:       []string{"<t>label</t>", `<r><t>rich</t></r><r><rPr><b/></rPr><t> text</t></r>`},
		XFs:       []int{0, 14},
		CalcChain: `<c r="C1" i="1"/><c r="D2" i="1"/><c r="D3" i="1"/>`,
		Sheets: []xlsxtest.Sheet{
			{Name: "Data", Dimension: "A1:G3",
				Rows: `<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1"><v>10.0</v></c><c r="C1"><f>B1*2</f><v>20</v></c>` +
					`<c r="D1" t="e" vm="1"><v>#VALUE!</v></c><c r="E1" s="1"><v>45352</v></c><c r="F1" t="b"><v>1</v></c><c r="G1" t="e"><f></f><v>#N/A</v></c></row>` +
					`<row r="2"><c r="A2" t="s"><v>1</v></c><c r="B2"><v>1589036664.030000</v></c>` +
					`<c r="D2"><f t="shared" ref="D2:D3" si="0">B2+1</f><v>1589036665.03</v></c><c r="E2" s="1"/><c r="F2" t="str"><f>"a"&amp;"b"</f><v>ab</v></c><c r="G2"><f t="array" ref="G2:G3">B2:B3</f><v>1589036664.03</v></c></row>` +
					`<row r="3"><c r="B3" t="n"><v>-0.50</v></c><c r="D3"><f t="shared" si="0"/><v>-0.5</v></c><c r="G3"><v>-0.5</v></c></row>`},
		},
	}
}

// plainBook is cellsBook without a calcChain, asking for a full
// calculation on load: the inverse law's writes change the sheet only.
func plainBook() xlsxtest.Book {
	b := cellsBook()
	b.CalcChain = ""
	b.CalcPr = `<calcPr calcId="191029" fullCalcOnLoad="1"/>`
	return b
}

// lawCells returns, for each worksheet of the workbook at path in tab
// order, its part name and the JSON of each cell read shows in the
// cells view, in row-major order (keys the bare A1 address).
func lawCells(path string) ([]laws.Value[string], error) {
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		return nil, err
	}
	parts, _, order, err := lawSheetLinks(path)
	if err != nil {
		return nil, err
	}
	var out []laws.Value[string]
	for _, name := range order {
		c, err := read.Cells(data, read.CellsRequest{Sheet: model.SheetID(name)}, read.Options{})
		if err != nil {
			return nil, err
		}
		b, err := c.Cells.MarshalJSON()
		if err != nil {
			return nil, err
		}
		var m map[string]json.RawMessage
		if err := json.Unmarshal(b, &m); err != nil {
			return nil, err
		}
		type cell struct {
			row, col int
			key      string
		}
		var cells []cell
		for k := range m {
			at, ok := formula.ParseCell(k)
			if !ok {
				return nil, fmt.Errorf("read shows cell %q", k)
			}
			cells = append(cells, cell{at.Row, at.Col, k})
		}
		slices.SortFunc(cells, func(a, b cell) int {
			if a.row != b.row {
				return a.row - b.row
			}
			return a.col - b.col
		})
		for _, k := range cells {
			out = append(out, laws.Value[string]{Target: laws.Target{Part: parts[name], Addr: model.Cell(name, k.row, k.col)}, V: string(m[k.key])})
		}
	}
	return out, nil
}

// sendBackValue is the plan value of a cell read shows as shown: the
// formula of {"f":...}, the value itself otherwise; ok false for what a
// plan cannot send (a spill or array member, an array anchor).
func sendBackValue(shown string) (string, bool) {
	if !strings.HasPrefix(shown, `{"f":`) {
		if strings.Contains(shown, `"spill":`) || strings.Contains(shown, `"array":`) || strings.HasPrefix(shown, `{"v":`) {
			return "", false
		}
		return shown, true
	}
	var e struct {
		F     string          `json:"f"`
		Array string          `json:"array"`
		V     json.RawMessage `json:"v"`
	}
	if err := json.Unmarshal([]byte(shown), &e); err != nil || e.Array != "" {
		return "", false
	}
	return strconv.Quote(e.F), true
}

// cellSetOf decodes cell.set of value (plan JSON) at addr, as a plan
// from read's output would be.
func cellSetOf(addr, value string) (ops.Spec, error) {
	text := `{"ops":[{"op":"cell.set","at":` + strconv.Quote(addr) + `,"value":` + value + `}]}`
	p, errs := ops.ParsePlan([]byte(text))
	if len(errs) > 0 {
		return nil, fmt.Errorf("plan %s: %v", text, errs)
	}
	return p.Ops[0].Spec, nil
}

// cellsSuite is the cell values suite: cell.set of every cell read
// shows, sent back in the form read shows it (a formula cell as its
// formula); a cell is varied by a new text.
func cellsSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "cell values",
		Read: func(path string) ([]laws.Value[string], error) {
			all, err := lawCells(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[string]
			for _, v := range all {
				if _, ok := sendBackValue(v.V); ok {
					out = append(out, v)
				}
			}
			return out, nil
		},
		Show: func(v string) string { return v },
		Set: func(t laws.Target, v string) laws.Op {
			value, _ := sendBackValue(v)
			spec, err := cellSetOf(t.Addr, value)
			if err != nil {
				panic(err) // a value read shows that its own plan refuses: the test fails loudly
			}
			return spec
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			v := strconv.Quote(fmt.Sprintf("law %d", rng.IntN(10000)))
			if v == cur {
				v = strconv.Quote("law +")
			}
			return v
		},
		Apply: lawApplyXlsx,
		Refused: func(err error) bool {
			var e *cli.Error
			return errors.As(err, &e) && e.Code == cli.CodeOperationFailed
		},
		Units: edit.Units{},
		Owns:  func(laws.Target, *tree.Node) bool { return true },
		Fail: func() laws.Op {
			return &ops.CellSet{At: ops.AtCell("'dd no such sheet'!A1"), Value: ops.Num(1)}
		},
		Budget: 4,
	}
}

// TestLawsCellValues runs the cell values suite on the plain workbook:
// every law, with each stored form written back as read shows it a
// no-op (the identity law compares the whole file).
func TestLawsCellValues(t *testing.T) {
	xlsxtest.Skip(t, func() {
		var rep laws.Report
		p, err := plainBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		cellsSuite().Check(t, p, 41, &rep)
		if rep.InverseOK < 3 || rep.IdentityPlans != 1 || rep.Targets < 12 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}

// TestCellIdentityNoOp: on cellsBook (with a calcChain and no full
// calculation asked), each cell read shows, written back alone with
// cell.set and all together with range.set, saves nothing, reports no
// hazard and no changed unit; one cell written with another value
// still writes.
func TestCellIdentityNoOp(t *testing.T) {
	p, err := cellsBook().Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	all, err := lawCells(p)
	if err != nil {
		t.Fatal(err)
	}
	var specs []ops.Spec
	for _, v := range all {
		value, ok := sendBackValue(v.V)
		if !ok {
			continue // the array formula's anchor and member: below
		}
		spec, err := cellSetOf(v.Target.Addr, value)
		if err != nil {
			t.Fatal(err)
		}
		specs = append(specs, spec)
		res, err := Run(p, ops.NewPlan(spec), Options{DryRun: true})
		if err != nil {
			t.Errorf("%s = %s: %v", v.Target.Addr, value, err)
			continue
		}
		if len(res.Parts) != 0 || len(res.Hazards) != 0 || len(res.ChangedIDs) != 0 {
			t.Errorf("%s = %s: parts %v, hazards %v, changed %v; want a no-op", v.Target.Addr, value, res.Parts, res.Hazards, res.ChangedIDs)
		}
	}
	if len(specs) < 13 {
		t.Fatalf("only %d cells read", len(specs))
	}
	// The whole sheet at once, null for the cells read leaves out (E2's
	// style-only cell among them).
	grid := ops.Grid{
		{ops.Str("label"), ops.Num(10), ops.Fx("=B1*2"), ops.Err("#VALUE!"), ops.DateOf("2024-03-01"), ops.Boolean(true)},
		{ops.Str("rich text"), ops.Num(1589036664.03), ops.Null(), ops.Fx("=B2+1"), ops.Null(), ops.Fx(`="a"&"b"`)},
		{ops.Null(), ops.Num(-0.5), ops.Null(), ops.Fx("=B3+1"), ops.Null(), ops.Null()},
	}
	before, err := os.ReadFile(p) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	res, err := Run(p, ops.NewPlan(&ops.RangeSet{At: ops.AtRange("Data!A1"), Values: grid}), Options{})
	if err != nil {
		t.Fatal(err)
	}
	after, err := os.ReadFile(p) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	if res.Saved != "" || len(res.Hazards) != 0 || len(res.ChangedIDs) != 0 || string(after) != string(before) {
		t.Errorf("range.set of what read shows: saved %q, hazards %v, changed %v, file changed %t", res.Saved, res.Hazards, res.ChangedIDs, string(after) != string(before))
	}
	// An array formula's anchor sent back as itself does not cut it.
	res, err = Run(p, ops.NewPlan(&ops.RangeSet{At: ops.AtRange("Data!G2"), Values: ops.Grid{{ops.Fx("=B2:B3")}}}), Options{DryRun: true})
	if err != nil || len(res.Parts) != 0 {
		t.Errorf("range.set of an array anchor's own formula: %v; want a no-op", err)
	}
	// A different value still writes (the check is not a blanket skip).
	for _, v := range []ops.CellValue{ops.Str("Label"), ops.Num(10.5), ops.Fx("=B1*3"), ops.Err("#N/A"), ops.DateOf("2024-03-02"), ops.Boolean(false)} {
		col := map[ops.ValueKind]int{ops.String: 1, ops.Number: 2, ops.Formula: 3, ops.Error: 4, ops.Date: 5, ops.Bool: 6}[v.Kind]
		res, err := Run(p, ops.NewPlan(&ops.CellSet{At: ops.AtCell(model.Cell("Data", 1, col)), Value: v}), Options{DryRun: true})
		if err != nil {
			t.Fatal(err)
		}
		if len(res.Parts) == 0 || len(res.ChangedIDs) != 1 {
			t.Errorf("%+v into column %d: parts %v, changed %v; want a write", v, col, res.Parts, res.ChangedIDs)
		}
	}
}

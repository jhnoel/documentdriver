package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// TestCondFormatsCorpus: on every corpus workbook,
//
//   - every conditional format read shows on every worksheet that
//     range.set_conditional_format can take back
//     (lawCondFormatSendable) is sent back in one plan, which writes
//     nothing;
//   - a cell_is rule with a dxf is added to A1:A10 of the first sheet,
//     which reads back and leaves every part but that sheet and the
//     styles part byte for byte, or is refused with a code a broken file
//     or the op's rule explains (a block already crossing A1:A10, an x14
//     conditional format there);
//   - a workbook with conditional formats runs the law suite.
//
// It logs the counts: blocks and rules read by type, sent back, not
// sendable and why, and the notes read gave.
func TestCondFormatsCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := corpustest.Files(xlsxFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil || len(wb.Sheets) == 0 {
			(*r)["no summary"]++
			return
		}
		parts, cells, order, err := lawSheetReads(f.Path)
		if err != nil {
			(*r)["unreadable"]++
			return
		}
		var back []ops.Spec
		for _, name := range order {
			all := cells[name].ConditionalFormats
			for k, e := range all {
				(*r)["blocks read"]++
				for _, rule := range e.Rules {
					(*r)["rules read: "+rule.Type]++
				}
				ok, why := lawCondFormatSendable(all, k)
				if ok {
					back = append(back, sendBackCondFormat(e))
					continue
				}
				if strings.HasPrefix(why, "rule: a rule's type") {
					why = "rule: a read-only rule type"
				}
				(*r)["not sendable: "+why]++
			}
			for _, n := range cells[name].Notes {
				if n.Kind == model.NoteConditionalFormat {
					(*r)["note: "+n.Reason]++
				}
			}
		}
		if len(back) > 0 {
			(*r)["identity plans"]++
			out := filepath.Join(t.TempDir(), "same.xlsx")
			got, err := Run(f.Path, ops.NewPlan(back...), Options{Out: out})
			switch {
			case err != nil:
				t.Errorf("identity plan of %d blocks: %v", len(back), err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity plan of %d blocks wrote %v", len(back), got.Parts)
			default:
				(*r)["blocks sent back as no-ops"] += len(back)
			}
		}

		sh := wb.Sheets[0].Name
		at := model.Area(sh, 1, 1, 10, 1)
		add := ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref(at), Rules: []ops.CondRule{
			{Type: "cell_is", Operator: ops.Ptr("greater_than"), Formulas: []string{"=100"}, Dxf: &ops.CondDxf{Bold: ops.Ptr(true), Color: ops.Ptr("9C0006"), Fill: ops.Ptr("FFC7CE")}}}})
		out := filepath.Join(t.TempDir(), "add.xlsx")
		got, err := Run(f.Path, add, Options{Out: out})
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("add: %v", err)
				(*r)["add BUG"]++
				return
			}
			t.Logf("add refused: %s: %s (%s)", e.Code, e.Message, e.Detail)
			(*r)["add "+e.Code+": "+classify(e)]++
			return
		}
		(*r)["add ok"]++
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if zipReadable(data) {
			checkUntouched(t, data, written, got.Parts)
		}
		// The sheet and the styles part change; a workbook without a
		// styles part gains one, with its relationship and content type.
		pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
		if err != nil {
			t.Fatal(err)
		}
		defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
		addedStyles := false
		for _, p := range got.Parts {
			if strings.HasSuffix(opc.PartKey(p), "/styles.xml") && !pkg.Has(p) {
				addedStyles = true
			}
		}
		for _, p := range got.Parts {
			k := opc.PartKey(p)
			switch {
			case k == opc.PartKey(parts[sh]) || strings.HasSuffix(k, "/styles.xml"):
			case addedStyles && (k == opc.PartKey("[Content_Types].xml") || strings.HasSuffix(k, "/_rels/workbook.xml.rels")):
			default:
				t.Errorf("add changed %s (sheet %s)", p, parts[sh])
			}
		}
		l := condFormatsOf(t, written, at)
		if !strings.Contains(l, `"rules":[{"type":"cell_is",`) || !strings.Contains(l, `"operator":"greater_than","formulas":["=100"],"dxf":{"bold":true,"color":"9C0006","fill":"FFC7CE"}}]}`) {
			t.Errorf("add reads back %s", l)
		}
		if (*r)["blocks read"] > 0 {
			var rep laws.Report
			condFormatsSuite().Check(t, f.Path, 81, &rep)
			(*r)["laws inverse read back"] += rep.InverseOK
			(*r)["laws inverse refused"] += rep.InverseRefused
			(*r)["laws sequence pairs"] += rep.SequencePairs
			(*r)["laws atomic plans"] += rep.AtomicPlans
		}
	})
	if corpustest.Sharded() {
		return
	}
	total := map[string]int{}
	for _, r := range res {
		for k, n := range r.Value {
			total[k] += n
		}
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%-70s %d", k, total[k])
	}
	if total["blocks sent back as no-ops"] == 0 || total["add ok"] == 0 {
		t.Error("the corpus exercised no conditional format")
	}
}

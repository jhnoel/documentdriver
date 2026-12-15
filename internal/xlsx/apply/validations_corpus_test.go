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

// TestValidationsCorpus: on every corpus workbook,
//
//   - every validation read shows on every worksheet that
//     range.set_validation can take back (lawValidationSendable) is sent
//     back in one plan, which writes nothing;
//   - a list validation is added to A1:A10 of the first sheet, which
//     reads back and leaves every part but that sheet byte for byte, or
//     is refused with a code a broken file or the op's rule explains (a
//     validation already crossing A1:A10, an x14 validation there);
//   - a workbook with validations runs the validations law suite.
//
// It logs the counts: validations read, sent back, not sendable and
// why, and the notes read gave.
func TestValidationsCorpus(t *testing.T) {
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
		parts, vals, order, err := lawSheetValidations(f.Path)
		if err != nil {
			(*r)["unreadable"]++
			return
		}
		var back []ops.Spec
		for _, name := range order {
			all := vals[name]
			for k, e := range all {
				(*r)["validations read"]++
				(*r)["validations read: "+e.Type]++
				ok, why := lawValidationSendable(all, k)
				if ok {
					back = append(back, sendBackValidation(e))
					continue
				}
				(*r)["not sendable: "+why]++
			}
			// Limit 0: --limit counts the lists too (ruling B53), so a limited
			// read would page them with the rows.
			c, err := read.Cells(data, read.CellsRequest{Range: model.Rows(name, 1, lawProbeRow), Limit: 0}, read.Options{})
			if err == nil {
				for _, n := range c.Notes {
					if n.Kind == model.NoteValidation {
						(*r)["note: "+n.Reason]++
					}
				}
			}
		}
		if len(back) > 0 {
			(*r)["identity plans"]++
			out := filepath.Join(t.TempDir(), "same.xlsx")
			got, err := Run(f.Path, ops.NewPlan(back...), Options{Out: out})
			switch {
			case err != nil:
				t.Errorf("identity plan of %d validations: %v", len(back), err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity plan of %d validations wrote %v", len(back), got.Parts)
			default:
				(*r)["validations sent back as no-ops"] += len(back)
			}
		}

		sh := wb.Sheets[0].Name
		at := model.Area(sh, 1, 1, 10, 1)
		add := ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref(at), Type: "list", Items: []string{"Yes", "No", "dd <corpus> & co"},
			AllowBlank: ops.Ptr(true), ShowErrorMessage: ops.Ptr(true), Prompt: &ops.ValidationInput{Title: ops.Ptr("dd"), Text: ops.Ptr("Pick one")}})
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
		for _, p := range got.Parts {
			if opc.PartKey(p) != opc.PartKey(parts[sh]) {
				t.Errorf("add changed %s (sheet %s)", p, parts[sh])
			}
		}
		atJSON, err := cli.Marshal(at)
		if err != nil {
			t.Fatal(err)
		}
		want := `{"at":` + string(atJSON) + `,"type":"list","items":["Yes","No","dd <corpus> & co"],"allow_blank":true,"show_error_message":true,"prompt":{"title":"dd","text":"Pick one"}}`
		if l := validationsOf(t, written, at); !strings.Contains(l, want) {
			t.Errorf("add reads back %s", l)
		}
		if (*r)["validations read"] > 0 {
			var rep laws.Report
			validationsSuite().Check(t, f.Path, 61, &rep)
			(*r)["laws inverse read back"] += rep.InverseOK
			(*r)["laws inverse refused (x14)"] += rep.InverseRefused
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
	if total["validations sent back as no-ops"] == 0 || total["add ok"] == 0 {
		t.Error("the corpus exercised no validation")
	}
}

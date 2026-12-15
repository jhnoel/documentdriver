package apply

import (
	"errors"
	"fmt"
	"math/rand/v2"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// lawSheetValidations returns, for each worksheet of the workbook at
// path in tab order, its part name and every validation read lists for
// the whole sheet.
func lawSheetValidations(path string) (map[string]string, map[string][]read.ValidationEntry, []string, error) {
	parts, cells, order, err := lawSheetReads(path)
	if err != nil {
		return nil, nil, nil, err
	}
	vals := map[string][]read.ValidationEntry{}
	for name, c := range cells {
		vals[name] = c.Validations
	}
	return parts, vals, order, nil
}

// lawSheetReads returns, for each worksheet of the workbook at path in
// tab order, its part name and read's result for the whole sheet (one
// cell read: what the sheet lists beside its cells is complete).
func lawSheetReads(path string) (map[string]string, map[string]*read.CellsResult, []string, error) {
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		return nil, nil, nil, err
	}
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		return nil, nil, nil, err
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil, nil, nil, err
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		return nil, nil, nil, err
	}
	ws := map[string]string{}
	for _, r := range w.Sheets() {
		ws[r.Name] = r.Part
	}
	parts := map[string]string{}
	cells := map[string]*read.CellsResult{}
	var order []string
	for _, s := range wb.Sheets {
		part, ok := ws[s.Name]
		if !ok {
			continue
		}
		// Limit 0: --limit counts the lists too (ruling B53), so a limited
		// read would page them with the rows.
		c, err := read.Cells(data, read.CellsRequest{Range: model.Rows(s.Name, 1, lawProbeRow), Limit: 0}, read.Options{})
		if err != nil || c.Sheet != model.SheetID(s.Name) || slices.ContainsFunc(c.Notes, func(n model.Note) bool { return n.Kind == model.NoteSheetKind }) {
			continue // a chartsheet, or a sheet read cannot scan
		}
		parts[s.Name], cells[s.Name] = part, c
		order = append(order, s.Name)
	}
	return parts, cells, order, nil
}

// lawValidationSendable reports whether validation k of one sheet's
// list can be sent back as one range.set_validation that changes
// nothing: one whose values a rule refuses (a stored formula with a
// leading "=", overlapping areas, an over-long list), or whose areas
// meet another validation's, is not.
func lawValidationSendable(all []read.ValidationEntry, k int) (bool, string) {
	o := sendBackValidation(all[k])
	d, _ := ops.Lookup("range.set_validation")
	for _, r := range d.Rules {
		if r.Bad(o) {
			return false, "rule: " + r.Msg
		}
	}
	for j, other := range all {
		if j != k && lawAreasMeet(ops.AtSqref(other.At).Areas, o.At.Areas) {
			return false, "shares cells with another validation"
		}
	}
	return true, ""
}

// lawAreasMeet reports whether any area of a shares a cell with any of
// b.
func lawAreasMeet(a, b []sheet.Box) bool {
	for _, x := range a {
		for _, y := range b {
			if x.Meets(y) {
				return true
			}
		}
	}
	return false
}

// lawX14Refused reports whether err is the documented refusal to write
// over an extension-list (x14) validation, which the inverse law counts.
func lawX14Refused(err error) bool {
	var e *cli.Error
	return errors.As(err, &e) && e.Code == cli.CodeOperationFailed && strings.Contains(e.Message, "extension-list (x14)")
}

// validationsSuite is the data validation suite: range.set_validation
// on every sendable validation read shows (its value the entry), and on
// each worksheet's probe cell when no validation covers it (none: its
// write is range.delete_validation, a no-op). A validation is varied by
// a new input message title, the probe by a list of its own: neither
// touches a part other than the sheet.
func validationsSuite() *laws.Suite[*read.ValidationEntry] {
	return &laws.Suite[*read.ValidationEntry]{
		Name: "validations",
		Read: func(path string) ([]laws.Value[*read.ValidationEntry], error) {
			parts, vals, order, err := lawSheetValidations(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[*read.ValidationEntry]
			for _, name := range order {
				all := vals[name]
				probe := model.Cell(name, lawProbeRow, lawProbeCol)
				covered := false
				for k := range all {
					if lawAreasMeet(ops.AtSqref(all[k].At).Areas, ops.AtSqref(probe).Areas) {
						covered = true
					}
					if ok, _ := lawValidationSendable(all, k); ok {
						e := all[k]
						out = append(out, laws.Value[*read.ValidationEntry]{Target: laws.Target{Part: parts[name], Addr: e.At}, V: &e})
					}
				}
				if !covered {
					out = append(out, laws.Value[*read.ValidationEntry]{Target: laws.Target{Part: parts[name], Addr: probe}})
				}
			}
			return out, nil
		},
		Show: func(v *read.ValidationEntry) string {
			if v == nil {
				return "none"
			}
			e := *v
			e.At = ""
			b, err := cli.Marshal(e)
			if err != nil {
				return err.Error()
			}
			return string(b)
		},
		Set: func(t laws.Target, v *read.ValidationEntry) laws.Op {
			if v == nil {
				return &ops.RangeDeleteValidation{At: ops.AtSqref(t.Addr)}
			}
			e := *v
			e.At = t.Addr
			return sendBackValidation(e)
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur *read.ValidationEntry) *read.ValidationEntry {
			title := fmt.Sprintf("law %d", rng.IntN(10000))
			if cur == nil {
				return &read.ValidationEntry{Type: "list", Items: []string{title, "b"}, ShowErrorMessage: true}
			}
			e := *cur
			p := read.ValidationPrompt{Title: title}
			if e.Prompt != nil {
				p.Text = e.Prompt.Text
				if e.Prompt.Title == title {
					p.Title += "+"
				}
			}
			e.Prompt = &p
			return &e
		},
		Apply:   lawApplyXlsx,
		Refused: lawX14Refused,
		Units:   edit.Units{},
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail: func() laws.Op {
			return &ops.RangeSetValidation{At: ops.AtSqref("'dd no such sheet'!A1"), Type: "none"}
		},
		Budget: 3,
	}
}

// TestLawsValidations runs the validations suite on the validation
// workbook (with and without its x14 list) and on a workbook without
// validations: every law, and at least one varied validation and one
// varied probe read back.
func TestLawsValidations(t *testing.T) {
	xlsxtest.Skip(t, func() {
		var rep laws.Report
		for i, b := range []xlsxtest.Book{dvBook(), dvNoX14(), v2Book()} {
			p, err := b.Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			validationsSuite().Check(t, p, uint64(51+i), &rep)
		}
		if rep.InverseOK < 6 || rep.IdentityPlans != 3 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}

// TestLawsValidationsTargets: the suite's targets on the validation
// workbook are its six validations and the two probes.
func TestLawsValidationsTargets(t *testing.T) {
	p, err := dvBook().Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	vals, err := validationsSuite().Read(p)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	for _, v := range vals {
		got = append(got, v.Target.Addr)
	}
	want := []string{"Budget!A2:A10 C2", "Budget!B2:B5", "Budget!D2", "Budget!E2:E5", "Budget!F1", "Budget!XFD1048576", "Other!B1", "Other!XFD1048576"}
	if !slices.Equal(got, want) {
		t.Errorf("targets %v, want %v", got, want)
	}
}

package apply

import (
	"errors"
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
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// lawFilterDatabases returns, for each sheet of the workbook at path, the
// area its first _xlnm._FilterDatabase name holds when the name's text
// is exactly what range.set_auto_filter writes for that area (so a set
// there leaves the workbook part as it is).
func lawFilterDatabases(path string) (map[string]string, error) {
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		return nil, err
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil, err
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		return nil, err
	}
	names, err := w.DefinedNames()
	if err != nil {
		return nil, err
	}
	out := map[string]string{}
	for _, n := range names {
		if n.Sheet == "" || !strings.EqualFold(n.Name, edit.FilterDatabase) || out[n.Sheet] != "" {
			continue
		}
		i := strings.LastIndexByte(n.Text, '!')
		if i < 0 {
			continue
		}
		r, bad, ok := formula.ParseRefBody(strings.ReplaceAll(n.Text[i+1:], "$", ""))
		if !ok || bad || r.Kind != formula.Cells {
			continue
		}
		r1, c1, r2, c2 := r.Bounds()
		if ops.FilterDatabaseText(n.Sheet, sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}) == n.Text {
			out[n.Sheet] = model.Area(n.Sheet, r1, c1, r2, c2)
		}
	}
	return out, nil
}

// autoFiltersSuite is the sheet filter suite. Its targets are the
// worksheets with a filter, and those without one whose
// _xlnm._FilterDatabase name holds an area exactly as the op writes it
// (Excel leaves the name when a filter is removed). A filter is varied
// by deleting it (the name stays; a filter with criteria is refused), a
// sheet without one by a filter at its name's area: neither touches a
// part other than the sheet (the untargeted law compares every other
// part). vary holds each name-only target's area (lawAutoFiltersFor).
// Writes that change the name are TestAutoFilterWrite's.
func autoFiltersSuite(vary map[laws.Target]string) *laws.Suite[*read.AutoFilterEntry] {
	return &laws.Suite[*read.AutoFilterEntry]{
		Name: "auto filters",
		Read: func(path string) ([]laws.Value[*read.AutoFilterEntry], error) {
			parts, cells, order, err := lawSheetReads(path)
			if err != nil {
				return nil, err
			}
			fdb, err := lawFilterDatabases(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[*read.AutoFilterEntry]
			for _, name := range order {
				t := laws.Target{Part: parts[name], Addr: model.SheetID(name)}
				switch e := cells[name].AutoFilter; {
				case e != nil:
					v := *e
					out = append(out, laws.Value[*read.AutoFilterEntry]{Target: t, V: &v})
				case fdb[name] != "" && !lawFilterUnread(cells[name]):
					out = append(out, laws.Value[*read.AutoFilterEntry]{Target: t})
				}
			}
			return out, nil
		},
		Show: func(v *read.AutoFilterEntry) string {
			if v == nil {
				return "none"
			}
			b, err := cli.Marshal(v)
			if err != nil {
				return err.Error()
			}
			return string(b)
		},
		Set: func(t laws.Target, v *read.AutoFilterEntry) laws.Op {
			if v == nil {
				return &ops.RangeDeleteAutoFilter{At: ops.AtText(t.Addr)}
			}
			return sendBackAutoFilter(*v)
		},
		Vary: func(_ *rand.Rand, t laws.Target, cur *read.AutoFilterEntry) *read.AutoFilterEntry {
			if cur != nil {
				return nil
			}
			return &read.AutoFilterEntry{At: vary[t]}
		},
		Apply:   lawApplyXlsx,
		Refused: lawAutoFilterRefused,
		Units:   edit.Units{},
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail: func() laws.Op {
			return &ops.RangeSetAutoFilter{At: ops.AtRange("'dd no such sheet'!A1:B2")}
		},
		Budget: 4,
	}
}

// lawFilterUnread reports whether read left the sheet's filter out
// with a note (one it cannot read): such a sheet is not a target.
func lawFilterUnread(c *read.CellsResult) bool {
	for _, n := range c.Notes {
		if n.Kind == model.NoteAutoFilter {
			return true
		}
	}
	return false
}

// lawAutoFilterRefused reports whether err is a documented refusal the
// inverse law counts: removing a filter with criteria, or a filter at
// a stale name's area where a table now is (Excel-authored
// forum-mso-en4-134670.xlsx and pivottable_invalid_formats.xlsx keep
// the name of a range later made a table).
func lawAutoFilterRefused(err error) bool {
	var e *cli.Error
	return errors.As(err, &e) && e.Code == cli.CodeOperationFailed && (strings.HasPrefix(e.Detail, "auto_filter ") || strings.Contains(e.Message, "overlaps a table"))
}

// TestLawsAutoFilters runs the sheet filter suite on the filter
// workbook: every law, a filter deleted, a filter set at a stale name's
// area and a filter with criteria refused.
func TestLawsAutoFilters(t *testing.T) {
	xlsxtest.Skip(t, func() {
		p, err := afBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		var rep laws.Report
		s := lawAutoFiltersFor(t, p)
		s.Check(t, p, 91, &rep)
		if rep.Targets != 3 || rep.InverseOK != 2 || rep.InverseRefused != 1 || rep.IdentityPlans != 1 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}

// lawAutoFiltersFor is autoFiltersSuite with the name-only targets' areas of the
// workbook at path; it fails t when the workbook cannot be read.
func lawAutoFiltersFor(t *testing.T, path string) *laws.Suite[*read.AutoFilterEntry] {
	t.Helper()
	parts, _, _, err := lawSheetReads(path)
	if err != nil {
		t.Fatal(err)
	}
	fdb, err := lawFilterDatabases(path)
	if err != nil {
		t.Fatal(err)
	}
	vary := map[laws.Target]string{}
	for name, at := range fdb {
		vary[laws.Target{Part: parts[name], Addr: model.SheetID(name)}] = at
	}
	return autoFiltersSuite(vary)
}

// TestLawsAutoFiltersTargets: the suite's targets on the filter
// workbook are the two sheets with a filter and Stale (its name holds
// A1:B9), not Plain.
func TestLawsAutoFiltersTargets(t *testing.T) {
	p, err := afBook().Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	vals, err := autoFiltersSuite(nil).Read(p)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	for _, v := range vals {
		got = append(got, v.Target.Addr)
	}
	if want := []string{"sheet:Budget", "sheet:Filtered", "sheet:Stale"}; !slices.Equal(got, want) {
		t.Errorf("targets %v, want %v", got, want)
	}
}

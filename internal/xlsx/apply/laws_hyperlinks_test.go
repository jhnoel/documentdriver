package apply

import (
	"fmt"
	"math/rand/v2"
	"os"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// lawLink is a cell's hyperlink as read shows it, without its range:
// the zero lawLink is no hyperlink.
type lawLink struct {
	URL, Location, Display, Tooltip string
}

// lawProbe is the cell each worksheet offers as a target without a
// hyperlink (when none covers it): the last cell of the grid.
const lawProbeRow, lawProbeCol = 1048576, 16384

// lawSheetLinks returns, for each worksheet of the workbook at path in
// tab order, its part name and every hyperlink read lists for the
// whole grid (one cell read: the hyperlinks come from the whole scan).
func lawSheetLinks(path string) (map[string]string, map[string][]read.HyperlinkEntry, []string, error) {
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
	links := map[string][]read.HyperlinkEntry{}
	var order []string
	for _, s := range wb.Sheets {
		part, ok := ws[s.Name]
		if !ok {
			continue
		}
		// Limit 0: --limit counts the lists too (ruling B53), so a limited
		// read would page them with the rows.
		c, err := read.Cells(data, read.CellsRequest{Range: model.Rows(s.Name, 1, lawProbeRow), Limit: 0}, read.Options{})
		if err != nil {
			continue // a chartsheet, or a sheet read cannot scan
		}
		if c.Sheet != model.SheetID(s.Name) {
			continue
		}
		parts[s.Name], links[s.Name] = part, c.Hyperlinks
		order = append(order, s.Name)
	}
	return parts, links, order, nil
}

// lawSendable reports whether the links of one sheet can each be sent
// back as one range.set_hyperlink that changes nothing: links with a
// URL range.set_hyperlink refuses (file:, a relative path), without a
// url or location, with a display or tooltip it refuses, or whose range
// meets another link's (two links on one cell, or a crossing pair),
// are not.
func lawSendable(all []read.HyperlinkEntry, k int) bool {
	h := all[k]
	if h.URL == "" && h.Location == "" {
		return false
	}
	o := sendBack(h)
	d, _ := ops.Lookup("range.set_hyperlink")
	for _, r := range d.Rules {
		if r.Bad(o) {
			return false
		}
	}
	for j, other := range all {
		if j == k {
			continue
		}
		b := ops.AtRange(other.At)
		if o.At.R1 <= b.R2 && b.R1 <= o.At.R2 && o.At.C1 <= b.C2 && b.C1 <= o.At.C2 {
			return false
		}
	}
	return true
}

// hyperlinksSuite is the hyperlinks suite: range.set_hyperlink on every
// sendable link read shows (its value the link), and on each
// worksheet's probe cell when no link covers it (no link: its write is
// range.delete_hyperlink, a no-op). A link is varied by a new display
// text, which keeps its relationship; the probe by an internal link to
// its own sheet, which needs none: neither touches a part other than
// the sheet (the untargeted law compares every other part). URL writes,
// which add relationships, are TestHyperlinksWrite's.
func hyperlinksSuite() *laws.Suite[lawLink] {
	return &laws.Suite[lawLink]{
		Name: "hyperlinks",
		Read: func(path string) ([]laws.Value[lawLink], error) {
			parts, links, order, err := lawSheetLinks(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[lawLink]
			for _, name := range order {
				all := links[name]
				probe := model.Cell(name, lawProbeRow, lawProbeCol)
				covered := false
				for k, h := range all {
					a := ops.AtRange(h.At)
					if a.R2 == lawProbeRow && a.C2 == lawProbeCol {
						covered = true
					}
					if lawSendable(all, k) {
						out = append(out, laws.Value[lawLink]{Target: laws.Target{Part: parts[name], Addr: h.At}, V: lawLink{h.URL, h.Location, h.Display, h.Tooltip}})
					}
				}
				if !covered {
					out = append(out, laws.Value[lawLink]{Target: laws.Target{Part: parts[name], Addr: probe}})
				}
			}
			return out, nil
		},
		Show: func(v lawLink) string { return fmt.Sprintf("%+v", v) },
		Set: func(t laws.Target, v lawLink) laws.Op {
			if v == (lawLink{}) {
				return &ops.RangeDeleteHyperlink{At: ops.AtRange(t.Addr)}
			}
			return sendBack(read.HyperlinkEntry{At: t.Addr, URL: v.URL, Location: v.Location, Display: v.Display, Tooltip: v.Tooltip})
		},
		Vary: func(rng *rand.Rand, t laws.Target, cur lawLink) lawLink {
			display := fmt.Sprintf("law %d", rng.IntN(10000))
			if cur == (lawLink{}) {
				a := ops.AtRange(t.Addr)
				return lawLink{Location: model.Cell(a.Sheet, 1, 1), Display: display}
			}
			if cur.Display == display {
				display += "+"
			}
			cur.Display = display
			return cur
		},
		Apply:   lawApplyXlsx,
		Refused: func(error) bool { return false },
		Units:   edit.Units{},
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail: func() laws.Op {
			return &ops.RangeSetHyperlink{At: ops.AtRange("'dd no such sheet'!A1"), Location: ops.Ptr("'dd no such sheet'!A1")}
		},
		Budget: 3,
	}
}

// lawApplyXlsx applies ops as one plan to src, writing dst (in place
// when dst is src), through Run.
func lawApplyXlsx(src, dst string, opsIn []laws.Op) error {
	specs := make([]ops.Spec, len(opsIn))
	for i, o := range opsIn {
		spec, ok := o.(ops.Spec)
		if !ok {
			return fmt.Errorf("law op %T is not an ops.Spec", o)
		}
		specs[i] = spec
	}
	opt := Options{}
	if dst != src {
		opt.Out = dst
	}
	_, err := Run(src, ops.NewPlan(specs...), opt)
	return err
}

// TestLawsHyperlinks runs the hyperlinks suite on the hyperlink
// workbook and on a workbook without hyperlinks: every law, and at
// least one varied link and one varied probe read back.
func TestLawsHyperlinks(t *testing.T) {
	xlsxtest.Skip(t, func() {
		var rep laws.Report
		for i, b := range []xlsxtest.Book{hlBook(), v2Book()} {
			p, err := b.Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			hyperlinksSuite().Check(t, p, uint64(31+i), &rep)
		}
		if rep.InverseOK < 4 || rep.IdentityPlans != 2 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}

// TestLawsHyperlinksTargets: the suite's targets on the hyperlink
// workbook are its five links (C7 and D7 share a relationship but not
// a cell) and the two probes.
func TestLawsHyperlinksTargets(t *testing.T) {
	p, err := hlBook().Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	vals, err := hyperlinksSuite().Read(p)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	for _, v := range vals {
		got = append(got, v.Target.Addr)
	}
	want := []string{"Budget!A1", "Budget!B2:B3", "Budget!A5", "Budget!C7", "Budget!D7", "Budget!XFD1048576", "Other!XFD1048576"}
	if !slices.Equal(got, want) {
		t.Errorf("targets %v, want %v", got, want)
	}
}

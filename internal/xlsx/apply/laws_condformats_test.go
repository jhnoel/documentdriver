package apply

import (
	"errors"
	"fmt"
	"math/rand/v2"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// lawSheetCondFormats returns, for each worksheet of the workbook at
// path in tab order, its part name and every conditional format read
// lists for the whole sheet.
func lawSheetCondFormats(path string) (map[string]string, map[string][]read.CondFormatEntry, []string, error) {
	parts, cells, order, err := lawSheetReads(path)
	if err != nil {
		return nil, nil, nil, err
	}
	cfs := map[string][]read.CondFormatEntry{}
	for name, c := range cells {
		cfs[name] = c.ConditionalFormats
	}
	return parts, cfs, order, nil
}

// lawCondFormatSendable reports whether block k of one sheet's list can
// be sent back as one range.set_conditional_format that changes
// nothing: one whose rules a rule of the op refuses (a read-only type,
// overlapping areas, a stored value outside the op's bounds), or whose
// areas meet another block's (Excel lets blocks share cells; a set at
// one block's areas replaces the others inside them), is not.
func lawCondFormatSendable(all []read.CondFormatEntry, k int) (bool, string) {
	o := sendBackCondFormat(all[k])
	d, _ := ops.Lookup("range.set_conditional_format")
	for _, r := range d.Rules {
		if r.Bad(o) {
			return false, "rule: " + r.Msg
		}
	}
	for j, other := range all {
		if j != k && lawAreasMeet(ops.AtSqref(other.At).Areas, o.At.Areas) {
			return false, "shares cells with another conditional format"
		}
	}
	return true, ""
}

// lawCondFormatRefused reports whether err is a documented refusal the
// inverse law counts: a write over an extension-list (x14) conditional
// format, or the replacement of a rule shown in full but read-only (a
// stored formula that is not Excel's form, markup the tool does not
// model).
func lawCondFormatRefused(err error) bool {
	var e *cli.Error
	return errors.As(err, &e) && e.Code == cli.CodeOperationFailed &&
		(strings.Contains(e.Message, "extension-list (x14)") || strings.Contains(e.Message, "read-only"))
}

// condFormatsSuite is the conditional formatting suite:
// range.set_conditional_format on every sendable block read shows (its
// value the entry), and on each worksheet's probe cell when no block
// covers it (none: its write is range.delete_conditional_format, a
// no-op). A block is varied by toggling its first rule's stop_if_true,
// the probe by a cell_is rule of its own without a dxf, at a priority
// no corpus sheet reaches: neither touches
// a part other than the sheet (a new dxf would touch styles).
func condFormatsSuite() *laws.Suite[*read.CondFormatEntry] {
	return &laws.Suite[*read.CondFormatEntry]{
		Name: "conditional formats",
		Read: func(path string) ([]laws.Value[*read.CondFormatEntry], error) {
			parts, cfs, order, err := lawSheetCondFormats(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[*read.CondFormatEntry]
			for _, name := range order {
				all := cfs[name]
				probe := model.Cell(name, lawProbeRow, lawProbeCol)
				covered := false
				for k := range all {
					if lawAreasMeet(ops.AtSqref(all[k].At).Areas, ops.AtSqref(probe).Areas) {
						covered = true
					}
					if ok, _ := lawCondFormatSendable(all, k); ok {
						e := all[k]
						out = append(out, laws.Value[*read.CondFormatEntry]{Target: laws.Target{Part: parts[name], Addr: e.At}, V: &e})
					}
				}
				if !covered {
					out = append(out, laws.Value[*read.CondFormatEntry]{Target: laws.Target{Part: parts[name], Addr: probe}})
				}
			}
			return out, nil
		},
		Show: func(v *read.CondFormatEntry) string {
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
		Set: func(t laws.Target, v *read.CondFormatEntry) laws.Op {
			if v == nil {
				return &ops.RangeDeleteConditionalFormat{At: ops.AtSqref(t.Addr)}
			}
			e := *v
			e.At = t.Addr
			return sendBackCondFormat(e)
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur *read.CondFormatEntry) *read.CondFormatEntry {
			if cur == nil {
				// A priority far above any a corpus sheet holds.
				return &read.CondFormatEntry{Rules: []read.CondRuleEntry{{Type: "cell_is", Priority: 1000000 + rng.IntN(10000), Operator: "greater_than", Formulas: []string{fmt.Sprintf("=%d", rng.IntN(10000))}}}}
			}
			e := *cur
			e.Rules = slices.Clone(e.Rules)
			e.Rules[0].StopIfTrue = !e.Rules[0].StopIfTrue
			return &e
		},
		Apply:   lawApplyXlsx,
		Refused: lawCondFormatRefused,
		Units:   edit.Units{},
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail: func() laws.Op {
			return &ops.RangeSetConditionalFormat{At: ops.AtSqref("'dd no such sheet'!A1"), Rules: []ops.CondRule{{Type: "unique_values"}}}
		},
		Budget: 3,
	}
}

// TestLawsCondFormats runs the conditional formatting suite on the
// conditional formatting workbook (with and without its x14 data bar)
// and on a workbook without conditional formats: every law, and at
// least one varied block and one varied probe read back.
func TestLawsCondFormats(t *testing.T) {
	xlsxtest.Skip(t, func() {
		noX14 := cfBook()
		noX14.Sheets[1].End = ""
		var rep laws.Report
		for i, b := range []xlsxtest.Book{cfBook(), noX14, v2Book()} {
			p, err := b.Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			condFormatsSuite().Check(t, p, uint64(71+i), &rep)
		}
		if rep.InverseOK < 6 || rep.IdentityPlans != 3 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}

// TestLawsCondFormatsTargets: the suite's targets on the conditional
// formatting workbook are its sendable blocks (all but the color
// scale) and the two probes.
func TestLawsCondFormatsTargets(t *testing.T) {
	p, err := cfBook().Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	vals, err := condFormatsSuite().Read(p)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	for _, v := range vals {
		got = append(got, v.Target.Addr)
	}
	want := []string{"Budget!B2:B10", "Budget!C2:C10 E2", "Budget!D2:D10", "Budget!F1:F20", "Budget!G1:G5", "Budget!XFD1048576", "Other!A1:A5", "Other!XFD1048576"}
	if !slices.Equal(got, want) {
		t.Errorf("targets %v, want %v", got, want)
	}
}

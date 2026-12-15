package read

import (
	"hash/fnv"
	"os"
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// skimLimits are the limits TestSkimMatchesFullScan draws from.
var skimLimits = []int{1, 3, 50, DefaultLimit}

// bandRand is a small deterministic generator (an LCG seeded by a
// name), so a failing band reruns the same.
type bandRand uint64

// newBandRand seeds a bandRand from name.
func newBandRand(name string) *bandRand {
	h := fnv.New64a()
	h.Write([]byte(name)) //nolint:errcheck,gosec // errcheck, G104: hash.Hash.Write never fails
	r := bandRand(h.Sum64())
	return &r
}

// intn returns a number in [0, n), n > 0.
func (r *bandRand) intn(n int) int {
	*r = *r*6364136223846793005 + 1442695040888963407
	return int(uint64(*r)>>33) % n
}

// skimUnitsAgree scans text over the band r1..r2, c1..c2 in full and
// with SkimAfterBand and fails t when the skim fails where the full scan
// passed, or differs in the used range, the units over the band
// (pageUnits, their start loads), what they reach from the band's
// first, middle and last rows, or the cut at limit.
func skimUnitsAgree(t *testing.T, b *Book, sh *SheetInfo, text string, r1, c1, r2, c2, limit int) {
	t.Helper()
	scan := func(skim bool) (*sheet.Index, error) {
		return sheet.Scan(text, sheet.ScanOptions{From: r1, To: r2, ColFrom: c1, ColTo: c2, SkimAfterBand: skim, Row: func(*sheet.Row) error { return nil }})
	}
	full, err := scan(false)
	if err != nil {
		return
	}
	skim, err := scan(true)
	at := model.Area(sh.Name, r1, c1, r2, c2)
	if err != nil {
		t.Fatalf("%s: skim failed where the full scan passed: %v", at, err)
	}
	var fu, su [5]any
	fu[0], fu[1], fu[2], fu[3], fu[4] = full.UsedRange()
	su[0], su[1], su[2], su[3], su[4] = skim.UsedRange()
	if fu != su {
		t.Fatalf("%s: used range skim %v, full %v", at, su, fu)
	}
	page := sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}
	fp, sp := b.units(sh, text, full, page), b.units(sh, text, skim, page)
	if !reflect.DeepEqual(sp, fp) {
		t.Fatalf("%s: units skim %+v, full %+v", at, sp, fp)
	}
	fl, sl := fp.startLoads(r1, r2), sp.startLoads(r1, r2)
	if !reflect.DeepEqual(sl, fl) {
		t.Fatalf("%s: start loads skim %v, full %v", at, sl, fl)
	}
	for _, from := range []int{r1, (r1 + r2) / 2, r2} {
		var fr, sr [4]any
		fr[0], fr[1], fr[2], fr[3] = fp.reach(from)
		sr[0], sr[1], sr[2], sr[3] = sp.reach(from)
		if fr != sr {
			t.Fatalf("%s: reach from row %d skim %v, full %v", at, from, sr, fr)
		}
	}
	budget := Options{}.maxOutput()
	if fc, sc := cutRows(nil, fl, limit, budget, 0, false), cutRows(nil, sl, limit, budget, 0, false); fc != sc {
		t.Fatalf("%s: cut at --limit %d skim %+v, full %+v", at, limit, sc, fc)
	}
}

// TestSkimMatchesFullScan: on every fixture and corpus worksheet, for
// pseudo-random bands (seeded by the file's name) and limits, a
// SkimAfterBand scan gives a full scan's used range, units, reach and
// cut, and a CellsOnly read of the band (which skims) gives read's cells
// and truncation.
func TestSkimMatchesFullScan(t *testing.T) {
	check := func(t *testing.T, name string, data []byte) {
		b, err := openBook(data, Options{})
		if err != nil {
			return
		}
		defer b.Close()
		rnd := newBandRand(name)
		for i := range b.Sheets {
			sh := &b.Sheets[i]
			if sh.Kind != Worksheet {
				continue
			}
			text, err := b.SheetText(sh)
			if err != nil {
				continue
			}
			ix, err := sheet.Scan(text, sheet.ScanOptions{})
			if err != nil {
				continue
			}
			_, _, ur2, uc2, _ := ix.UsedRange()
			for range 4 {
				r1 := 1 + rnd.intn(ur2+1)
				r2 := r1 + rnd.intn(ur2+2-r1)
				c1 := 1 + rnd.intn(uc2+1)
				c2 := c1 + rnd.intn(uc2+2-c1)
				limit := skimLimits[rnd.intn(len(skimLimits))]
				skimUnitsAgree(t, b, sh, text, r1, c1, r2, c2, limit)
				sameCellsOnly(t, data, model.Area(sh.Name, r1, c1, r2, c2), limit)
			}
		}
	}
	t.Run("fixtures", func(t *testing.T) {
		for i, f := range []fx{valuesBook(), formulasBook(), spillBook(), addressBook(), reusedSIBook()} {
			check(t, "fixture"+string(rune('a'+i)), f.zip(t))
		}
		check(t, "units", unitBook(t, 6, mergeTail("B1:C1", "B2:C2", "B3:C3", "B4:C4", "B5:C5", "B6:C6")+validationTail("A2:A5")))
	})
	dir := xlsxCorpus(t)
	if dir == "" {
		return
	}
	files := corpustest.Files(corpusFiles(dir), dir)
	corpustest.Each(t, files, func(t *testing.T, f corpustest.File) {
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		check(t, f.Name, data)
	})
}

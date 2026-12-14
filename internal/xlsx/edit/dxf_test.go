package edit

import (
	"math/rand/v2"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
)

// TestDxfXML: the dxf Excel writes for each field (DxfXML's doc comment
// cites the corpus file of each form), and the refusals.
func TestDxfXML(t *testing.T) {
	s, b := func(v string) *string { return &v }, func(v bool) *bool { return &v }
	for _, c := range []struct {
		f    CellFormat
		want string
	}{
		{CellFormat{Color: s("9c0006"), Fill: s("FFC7CE")}, `<dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf>`},
		{CellFormat{Bold: b(true), Italic: b(false)}, `<dxf><font><b/><i val="0"/></font></dxf>`},
		{CellFormat{Underline: b(true), Bold: b(false)}, `<dxf><font><b val="0"/><u/></font></dxf>`},
		{CellFormat{Underline: b(false)}, `<dxf><font><u val="none"/></font></dxf>`},
		{CellFormat{Border: s("thin")}, `<dxf><border><left style="thin"><color auto="1"/></left><right style="thin"><color auto="1"/></right><top style="thin"><color auto="1"/></top><bottom style="thin"><color auto="1"/></bottom></border></dxf>`},
	} {
		got, err := DxfXML(c.f)
		if err != nil || got != c.want {
			t.Errorf("%+v: %q %v, want %q", c.f, got, err, c.want)
		}
	}
	for _, bad := range []CellFormat{{}, {NumberFormat: s("0")}, {Wrap: b(true)}, {Color: s("red")}, {Fill: s("12345")}, {Border: s("none")}, {Border: s("solid")}, {Bold: b(true), BorderColor: s("000000")}} {
		if got, err := DxfXML(bad); err == nil {
			t.Errorf("%+v: %q, no error", bad, got)
		}
	}
}

// TestDxfRoundTrip: what DxfXML writes, cellfmt.OfDxf shows as it was
// given (colours in upper case), with no reason, for every combination
// of fields (a property test over random formats).
func TestDxfRoundTrip(t *testing.T) {
	rng := rand.New(rand.NewPCG(1, 2))
	colours := []string{"000000", "9c0006", "FFC7CE", "00b050"}
	styles := []string{"thin", "medium", "dashed", "double", "mediumDashDotDot"}
	pickBool := func() *bool {
		switch rng.IntN(3) {
		case 0:
			return nil
		case 1:
			v := true
			return &v
		}
		v := false
		return &v
	}
	pick := func(list []string) *string {
		if rng.IntN(2) == 0 {
			return nil
		}
		v := list[rng.IntN(len(list))]
		return &v
	}
	tried := 0
	for range 2000 {
		f := CellFormat{Bold: pickBool(), Italic: pickBool(), Underline: pickBool(), Color: pick(colours), Fill: pick(colours), Border: pick(styles)}
		if f.Border != nil {
			f.BorderColor = pick(colours)
		}
		x, err := DxfXML(f)
		if err != nil {
			continue // nothing set
		}
		tried++
		got, why := cellfmt.OfDxf(x)
		want := cellfmt.Format{Bold: f.Bold, Italic: f.Italic, Underline: f.Underline, Color: up(f.Color), Fill: up(f.Fill), Border: f.Border, BorderColor: up(f.BorderColor)}
		if got.Key() != want.Key() || len(why) != 0 {
			t.Fatalf("%s: shows %+v %q, want %+v", x, got, why, want)
		}
	}
	if tried < 1000 {
		t.Errorf("only %d formats tried", tried)
	}
}

// up returns *p in upper case (ASCII hex digits), nil for nil.
func up(p *string) *string {
	if p == nil {
		return nil
	}
	b := []byte(*p)
	for i, c := range b {
		if 'a' <= c && c <= 'f' {
			b[i] = c - 'a' + 'A'
		}
	}
	v := string(b)
	return &v
}

// TestPlanDxf: an entry with the same bytes is reused, another appended.
func TestPlanDxf(t *testing.T) {
	tab := StyleTable{Dxfs: []string{`<dxf><font><b/></font></dxf>`, `<dxf><font><i/></font></dxf>`}}
	if id, add := PlanDxf(tab, `<dxf><font><i/></font></dxf>`); id != 1 || add {
		t.Errorf("reuse: %d %v", id, add)
	}
	if id, add := PlanDxf(tab, `<dxf><font><u/></font></dxf>`); id != 2 || !add {
		t.Errorf("append: %d %v", id, add)
	}
}

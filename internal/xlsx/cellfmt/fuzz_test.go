package cellfmt

import (
	"reflect"
	"strings"
	"testing"
)

// FuzzOf reads arbitrary style elements: Of, and OfDxf over a dxf of
// the font, fill and border, never panic, give the same answer twice,
// and every colour they show is six upper-case hex digits (what
// range.format takes).
func FuzzOf(f *testing.F) {
	f.Add(`<font><b/><sz val="11"/><color rgb="FF1F4E79"/></font>`, `<fill><patternFill patternType="solid"><fgColor rgb="FFDDEBF7"/></patternFill></fill>`,
		`<border><left style="thin"/><right style="thin"/><top style="thin"/><bottom style="thin"/></border>`, `<xf numFmtId="164" fontId="1" fillId="2" borderId="1"><alignment horizontal="center" wrapText="1"/></xf>`)
	f.Add(`<font><u val="double"/></font>`, `<fill><gradientFill/></fill>`, `<border><start style="x"/></border>`, `<xf fontId="-1" numFmtId="99999999999"/>`)
	f.Add(`<font`, `<fill/>`, `<border><left><color theme="1"/></left></border>`, `<xf><alignment vertical="top"/></xf>`)
	f.Fuzz(func(t *testing.T, font, fill, border, xf string) {
		l := base
		l.Fonts = append(append([]string(nil), base.Fonts...), font)
		l.Fills = append(append([]string(nil), base.Fills...), fill)
		l.Borders = append(append([]string(nil), base.Borders...), border)
		l.XFs = append(append([]string(nil), base.XFs...), xf)
		got, why := Of(l, 1)
		again, why2 := Of(l, 1)
		if !reflect.DeepEqual(got, again) || !reflect.DeepEqual(why, why2) {
			t.Fatal("Of is not deterministic")
		}
		checkShown(t, got)
		dxf := "<dxf>" + font + fill + border + "</dxf>"
		d, dwhy := OfDxf(dxf)
		d2, dwhy2 := OfDxf(dxf)
		if !reflect.DeepEqual(d, d2) || !reflect.DeepEqual(dwhy, dwhy2) {
			t.Fatal("OfDxf is not deterministic")
		}
		checkShown(t, d)
	})
}

// checkShown fails t when a colour of f is not six upper-case hex
// digits, or f has a border colour without a border.
func checkShown(t *testing.T, f Format) {
	t.Helper()
	for _, c := range []*string{f.Color, f.Fill, f.BorderColor} {
		if c != nil && (len(*c) != 6 || !isHex(*c) || strings.ToUpper(*c) != *c) {
			t.Fatalf("colour %q", *c)
		}
	}
	if f.BorderColor != nil && f.Border == nil {
		t.Fatal("a border colour without a border")
	}
}

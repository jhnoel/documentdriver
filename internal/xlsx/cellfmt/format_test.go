package cellfmt

import (
	"reflect"
	"testing"
)

// base is a new Excel workbook's lists; each row of TestOf appends its
// own font, fill, border and xf and reads that xf.
var base = Lists{
	NumFmts: map[int]string{164: "0.0%"},
	Fonts:   []string{`<font><sz val="11"/><color theme="1"/><name val="Calibri"/><family val="2"/><scheme val="minor"/></font>`},
	Fills:   []string{`<fill><patternFill patternType="none"/></fill>`, `<fill><patternFill patternType="gray125"/></fill>`},
	Borders: []string{`<border><left/><right/><top/><bottom/><diagonal/></border>`},
	XFs:     []string{`<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>`},
}

// sp and bp return pointers for expected rows.
func sp(s string) *string { return &s }

// bp returns a pointer to b.
func bp(b bool) *bool { return &b }

// TestOf covers what other writers store that range.format does not
// write: theme and indexed colours, patterns, unequal or Strict edges,
// underline kinds, font faces, val forms and broken references.
func TestOf(t *testing.T) {
	for _, tc := range []struct {
		name               string
		font, fill, border string
		xf                 string // %d placeholders are not used: ids are 1 when an element is given
		want               Format
		why                []string
	}{
		{name: "default", xf: `<xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>`},
		{name: "default font colour is no colour", font: `<font><b/><sz val="11"/><color theme="1"/><name val="Calibri"/></font>`, xf: `<xf fontId="1"/>`, want: Format{Bold: bp(true)}},
		{name: "lower-case rgb", font: `<font><sz val="11"/><color rgb="ff1f4e79"/><name val="Calibri"/></font>`, xf: `<xf fontId="1"/>`, want: Format{Color: sp("1F4E79")}},
		{name: "translucent rgb", font: `<font><sz val="11"/><color rgb="801F4E79"/><name val="Calibri"/></font>`, xf: `<xf fontId="1"/>`, why: []string{ReasonThemeColor}},
		{name: "theme font colour", font: `<font><sz val="11"/><color theme="4" tint="0.4"/><name val="Calibri"/></font>`, xf: `<xf fontId="1"/>`, why: []string{ReasonThemeColor}},
		{name: "b val 0 and i true", font: `<font><b val="0"/><i val="true"/><sz val="11"/><color theme="1"/><name val="Calibri"/></font>`, xf: `<xf fontId="1"/>`, want: Format{Italic: bp(true)}},
		{name: "double underline", font: `<font><u val="double"/><sz val="11"/><color theme="1"/><name val="Calibri"/></font>`, xf: `<xf fontId="1"/>`, why: []string{ReasonUnderline}},
		{name: "other face", font: `<font><sz val="14"/><color theme="1"/><name val="Arial"/></font>`, xf: `<xf fontId="1"/>`, why: []string{ReasonFontFace}},
		{name: "solid theme fill", fill: `<fill><patternFill patternType="solid"><fgColor theme="4"/><bgColor indexed="64"/></patternFill></fill>`, xf: `<xf fillId="2"/>`, why: []string{ReasonThemeColor}},
		{name: "solid rgb fill", fill: `<fill><patternFill patternType="solid"><fgColor rgb="FFFFFF00"/></patternFill></fill>`, xf: `<xf fillId="2"/>`, want: Format{Fill: sp("FFFF00")}},
		{name: "pattern fill", fill: `<fill><patternFill patternType="darkGrid"><fgColor rgb="FFFFFF00"/></patternFill></fill>`, xf: `<xf fillId="2"/>`, why: []string{ReasonPattern}},
		{name: "gradient fill", fill: `<fill><gradientFill degree="90"><stop position="0"><color theme="0"/></stop></gradientFill></fill>`, xf: `<xf fillId="2"/>`, why: []string{ReasonPattern}},
		{name: "box border", border: `<border><left style="thin"><color indexed="64"/></left><right style="thin"><color indexed="64"/></right><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal/></border>`, xf: `<xf borderId="1"/>`, want: Format{Border: sp("thin")}},
		{name: "Strict edges", border: `<border><start style="medium"><color rgb="FFFF0000"/></start><end style="medium"><color rgb="FFFF0000"/></end><top style="medium"><color rgb="FFFF0000"/></top><bottom style="medium"><color rgb="FFFF0000"/></bottom></border>`, xf: `<xf borderId="1"/>`, want: Format{Border: sp("medium"), BorderColor: sp("FF0000")}},
		{name: "bottom only", border: `<border><left/><right/><top/><bottom style="thin"/><diagonal/></border>`, xf: `<xf borderId="1"/>`, why: []string{ReasonBorderEdges}},
		{name: "edges of two colours", border: `<border><left style="thin"><color rgb="FFFF0000"/></left><right style="thin"/><top style="thin"/><bottom style="thin"/></border>`, xf: `<xf borderId="1"/>`, why: []string{ReasonBorderEdges}},
		{name: "theme border colour", border: `<border><left style="thin"><color theme="3"/></left><right style="thin"><color theme="3"/></right><top style="thin"><color theme="3"/></top><bottom style="thin"><color theme="3"/></bottom></border>`, xf: `<xf borderId="1"/>`, why: []string{ReasonThemeColor}},
		{name: "custom and built-in number formats", xf: `<xf numFmtId="164"/>`, want: Format{NumberFormat: sp("0.0%")}},
		{name: "built-in date", xf: `<xf numFmtId="14"/>`, want: Format{NumberFormat: sp("mm-dd-yy")}},
		{name: "id with no code", xf: `<xf numFmtId="200"/>`, why: []string{ReasonNoFormatCode}},
		{name: "alignment defaults", xf: `<xf><alignment horizontal="general" vertical="bottom" wrapText="0"/></xf>`},
		{name: "alignment", xf: `<xf><alignment horizontal="centerContinuous" vertical="center" wrapText="1"/></xf>`, want: Format{Align: sp("centerContinuous"), Valign: sp("center"), Wrap: bp(true)}},
		{name: "alignment the schema refuses", xf: `<xf><alignment horizontal="middle" vertical="centre"/></xf>`, why: []string{ReasonBadValue}},
		{name: "border style the schema refuses", border: `<border><left style="wavy"/><right style="wavy"/><top style="wavy"/><bottom style="wavy"/></border>`, xf: `<xf borderId="1"/>`, why: []string{ReasonBadValue}},
		{name: "font out of range", xf: `<xf fontId="9"/>`, why: []string{ReasonUnreadable}},
		{name: "font id not a number", xf: `<xf fontId="x"/>`, why: []string{ReasonUnreadable}},
		{name: "xf does not lex", xf: `<xf fontId="0">`, why: []string{ReasonUnreadable}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			l := base
			l.Fonts = append(append([]string(nil), base.Fonts...), orNone(tc.font)...)
			l.Fills = append(append([]string(nil), base.Fills...), orNone(tc.fill)...)
			l.Borders = append(append([]string(nil), base.Borders...), orNone(tc.border)...)
			l.XFs = append(append([]string(nil), base.XFs...), tc.xf)
			got, why := Of(l, len(l.XFs)-1)
			if !reflect.DeepEqual(got, tc.want) || !reflect.DeepEqual(why, tc.why) {
				t.Errorf("Of = %+v %q, want %+v %q", got, why, tc.want, tc.why)
			}
		})
	}
}

// orNone is s as a one-element list, or none when s is empty.
func orNone(s string) []string {
	if s == "" {
		return nil
	}
	return []string{s}
}

// TestOfOutOfRange checks a style index outside cellXfs.
func TestOfOutOfRange(t *testing.T) {
	for _, xf := range []int{-1, 1, 1 << 30} {
		if f, why := Of(base, xf); !f.Empty() || !reflect.DeepEqual(why, []string{ReasonOutOfCellXfs}) {
			t.Errorf("Of(%d) = %+v %q", xf, f, why)
		}
	}
}

// TestKey checks that Key tells formats apart exactly when a field
// differs, including a set false from unset.
func TestKey(t *testing.T) {
	fs := []Format{{}, {Bold: bp(true)}, {Bold: bp(false)}, {Fill: sp("FF0000")}, {Color: sp("FF0000")}, {Border: sp("thin")}, {Border: sp("thin"), BorderColor: sp("000000")}}
	for i, a := range fs {
		for j, b := range fs {
			if (a.Key() == b.Key()) != (i == j) {
				t.Errorf("Key(%+v) == Key(%+v) is %v", a, b, a.Key() == b.Key())
			}
		}
	}
}

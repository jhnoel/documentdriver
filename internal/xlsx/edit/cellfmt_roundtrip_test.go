package edit

import (
	"maps"
	"reflect"
	"regexp"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
)

// excelDefaults is the style table of a new Excel workbook: one font
// (theme colour, Calibri 11), the two reserved fills, an empty border
// and the default xf.
var excelDefaults = StyleTable{
	NumFmts: map[int]string{},
	Fonts:   []string{`<font><sz val="11"/><color theme="1"/><name val="Calibri"/><family val="2"/><scheme val="minor"/></font>`},
	Fills:   []string{`<fill><patternFill patternType="none"/></fill>`, `<fill><patternFill patternType="gray125"/></fill>`},
	Borders: []string{`<border><left/><right/><top/><bottom/><diagonal/></border>`},
	XFs:     []string{`<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>`},
}

// numFmtAttrs reads a planned numFmt element's id and code.
var numFmtAttrs = regexp.MustCompile(`numFmtId="(\d+)" formatCode="([^"]*)"`)

// applyStylePlan returns t with p's new elements appended, as Styles
// writes them, and the plan's xf.
func applyStylePlan(t *testing.T, st StyleTable, p StylePlan) StyleTable {
	t.Helper()
	out := StyleTable{NumFmts: maps.Clone(st.NumFmts), Fonts: st.Fonts, Fills: st.Fills, Borders: st.Borders, XFs: st.XFs}
	if p.NewNumFmt != "" {
		m := numFmtAttrs.FindStringSubmatch(p.NewNumFmt)
		if m == nil {
			t.Fatalf("numFmt %q", p.NewNumFmt)
		}
		id, err := strconv.Atoi(m[1])
		if err != nil {
			t.Fatal(err)
		}
		out.NumFmts[id] = strings.ReplaceAll(m[2], "&quot;", `"`)
	}
	add := func(list []string, el string) []string {
		if el == "" {
			return list
		}
		return append(append([]string(nil), list...), el)
	}
	out.Fonts, out.Fills, out.Borders, out.XFs = add(out.Fonts, p.NewFont), add(out.Fills, p.NewFill), add(out.Borders, p.NewBorder), add(out.XFs, p.NewXF)
	return out
}

// formatCase returns the n-th format of a mixed-radix walk over each
// field's values, and the format read should show for it.
func formatCase(n int) (CellFormat, cellfmt.Format) {
	pick := func(k int) int {
		i := n % k
		n /= k
		return i
	}
	sp := func(s string) *string { return &s }
	bp := func(b bool) *bool { return &b }
	var f CellFormat
	var want cellfmt.Format
	switch pick(5) {
	case 1:
		f.NumberFormat, want.NumberFormat = sp("0.00"), sp("0.00")
	case 2:
		f.NumberFormat, want.NumberFormat = sp("yyyy-mm-dd"), sp("yyyy-mm-dd")
	case 3:
		f.NumberFormat, want.NumberFormat = sp(`#,##0 "kg";[Red]-#,##0`), sp(`#,##0 "kg";[Red]-#,##0`)
	case 4:
		f.NumberFormat = sp("General")
	}
	for _, field := range []struct {
		set  **bool
		show **bool
	}{{&f.Bold, &want.Bold}, {&f.Italic, &want.Italic}, {&f.Underline, &want.Underline}, {&f.Wrap, &want.Wrap}} {
		switch pick(3) {
		case 1:
			*field.set, *field.show = bp(true), bp(true)
		case 2:
			*field.set = bp(false)
		}
	}
	if pick(2) == 1 {
		f.Color, want.Color = sp("1f4e79"), sp("1F4E79")
	}
	if pick(2) == 1 {
		f.Fill, want.Fill = sp("DDEBF7"), sp("DDEBF7")
	}
	switch pick(3) {
	case 1:
		f.Align, want.Align = sp("center"), sp("center")
	case 2:
		f.Align = sp("general")
	}
	switch pick(3) {
	case 1:
		f.Valign, want.Valign = sp("top"), sp("top")
	case 2:
		f.Valign = sp("bottom")
	}
	border := pick(4)
	color := pick(2) == 1
	switch border {
	case 1:
		f.Border, want.Border = sp("thin"), sp("thin")
	case 2:
		f.Border, want.Border = sp("double"), sp("double")
	case 3:
		f.Border = sp("none")
	}
	if color && f.Border != nil {
		f.BorderColor = sp("FF0000")
		if want.Border != nil {
			want.BorderColor = sp("FF0000")
		}
	}
	return f, want
}

// formatCases is the number of formatCase values (the product of the
// radices).
const formatCases = 5 * 3 * 3 * 3 * 3 * 2 * 2 * 3 * 3 * 4 * 2

// TestFormatReadsBack is the round trip behind read --detail styles:
// what range.format writes on a default cell, cellfmt.Of reads back as
// the same fields, with no note.
func TestFormatReadsBack(t *testing.T) {
	for n := range formatCases {
		f, want := formatCase(n)
		p, err := PlanFormat(excelDefaults, 0, f)
		if err != nil {
			t.Fatalf("case %d: %v", n, err)
		}
		got, why := cellfmt.Of(applyStylePlan(t, excelDefaults, p), p.XF)
		if !reflect.DeepEqual(got, want) || len(why) > 0 {
			t.Fatalf("case %d: read back %s %v, want %s", n, show(got), why, show(want))
		}
	}
}

// TestFormatsMerge checks that two range.formats in turn read back as
// the second laid over the first: a field the second leaves unset keeps
// the first's value.
func TestFormatsMerge(t *testing.T) {
	for n := 0; n < formatCases; n += 37 {
		a, wantA := formatCase(n)
		b, wantB := formatCase((n * 7919) % formatCases)
		p, err := PlanFormat(excelDefaults, 0, a)
		if err != nil {
			t.Fatal(err)
		}
		st := applyStylePlan(t, excelDefaults, p)
		q, err := PlanFormat(st, p.XF, b)
		if err != nil {
			t.Fatal(err)
		}
		got, why := cellfmt.Of(applyStylePlan(t, st, q), q.XF)
		want := overlay(wantA, wantB, b)
		if !reflect.DeepEqual(got, want) || len(why) > 0 {
			t.Fatalf("case %d: %s then %s read back %s %v, want %s", n, show(wantA), show(wantB), show(got), why, show(want))
		}
	}
}

// overlay is a then b as range.format applies them: each field b sets
// (in set) replaces a's, shown as b shows it; the border colour goes
// with the border.
func overlay(a, b cellfmt.Format, set CellFormat) cellfmt.Format {
	out := a
	if set.NumberFormat != nil {
		out.NumberFormat = b.NumberFormat
	}
	if set.Bold != nil {
		out.Bold = b.Bold
	}
	if set.Italic != nil {
		out.Italic = b.Italic
	}
	if set.Underline != nil {
		out.Underline = b.Underline
	}
	if set.Wrap != nil {
		out.Wrap = b.Wrap
	}
	if set.Color != nil {
		out.Color = b.Color
	}
	if set.Fill != nil {
		out.Fill = b.Fill
	}
	if set.Align != nil {
		out.Align = b.Align
	}
	if set.Valign != nil {
		out.Valign = b.Valign
	}
	if set.Border != nil {
		out.Border, out.BorderColor = b.Border, b.BorderColor
	}
	return out
}

// show renders a format for a failure message.
func show(f cellfmt.Format) string {
	var b strings.Builder
	v := reflect.ValueOf(f)
	for i := range v.NumField() {
		if fv := v.Field(i); !fv.IsNil() {
			b.WriteString(v.Type().Field(i).Name + "=" + strconv.Quote(strings.Trim(strings.TrimPrefix(fmtValue(fv.Elem().Interface()), ""), " ")) + " ")
		}
	}
	return "{" + strings.TrimSpace(b.String()) + "}"
}

// fmtValue renders a string or bool field value.
func fmtValue(v any) string {
	switch x := v.(type) {
	case string:
		return x
	case bool:
		return strconv.FormatBool(x)
	}
	return "?"
}

// TestFormatSameIsSame checks that range.format with what a cell
// already has plans no new element: a font whose colour follows its
// size (as Excel and POI write it) is the same font after setting that
// colour, and the same xf (found by sending read's styles back).
func TestFormatSameIsSame(t *testing.T) {
	st := excelDefaults
	st.Fonts = append(append([]string(nil), st.Fonts...), `<font><b/><sz val="10"/><color rgb="FFFF0000"/><name val="Arial"/></font>`)
	st.XFs = append(append([]string(nil), st.XFs...), `<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>`)
	got, _ := cellfmt.Of(st, 1)
	p, err := PlanFormat(st, 1, CellFormat{Bold: got.Bold, Color: got.Color})
	if err != nil {
		t.Fatal(err)
	}
	if p != (StylePlan{XF: 1}) {
		t.Errorf("PlanFormat with the cell's own format = %+v, want xf 1 and nothing new", p)
	}
}

package theme

import (
	"errors"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// fixtureXML returns the theme part of fixture V19
// (testdata/vsdx/v19-theme/visio/theme/theme1.xml), cut down from the
// corpus's Office 2016 themes (libvisio src/test/data/blue-box.vsdx
// and vsdx-js tests/Drawing.vsdx, visio/theme/theme1.xml; their
// fmtScheme, font styles and variation lists are identical; see the
// fixture's PROVENANCE.md), with every component's schemeEnum set to
// enum (33 in blue-box, 59 in Drawing), accent1 and varColor1 of the
// monotone first variation scheme to accent (5B9BD5 in blue-box,
// 4672C4 in Drawing) and vt:bkgnd to bkgnd (FFFFFF in both).
func fixtureXML(t testing.TB, enum int, accent, bkgnd string) string {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatalf("repo root: %v", err)
	}
	b, err := os.ReadFile(filepath.Join(root, "testdata", "vsdx", "v19-theme", "visio", "theme", "theme1.xml"))
	if err != nil {
		t.Fatalf("fixture theme: %v", err)
	}
	s := strings.ReplaceAll(string(b), `schemeEnum="33"`, `schemeEnum="`+strconv.Itoa(enum)+`"`)
	for _, r := range [][2]string{
		{`<a:accent1><a:srgbClr val="5B9BD5"/>`, `<a:accent1><a:srgbClr val="` + accent + `"/>`},
		{`<vt:varColor1><a:srgbClr val="5B9BD5"/>`, `<vt:varColor1><a:srgbClr val="` + accent + `"/>`},
		{`<vt:bkgnd><a:srgbClr val="FFFFFF"/>`, `<vt:bkgnd><a:srgbClr val="` + bkgnd + `"/>`},
	} {
		if !strings.Contains(s, r[0]) {
			t.Fatalf("fixture theme has no %s", r[0])
		}
		s = strings.Replace(s, r[0], r[1], 1)
	}
	return s
}

// parseFixture parses fixtureXML(t, enum, accent, bkgnd).
func parseFixture(t *testing.T, enum int, accent, bkgnd string) *Theme {
	t.Helper()
	doc, err := tree.ParseString(fixtureXML(t, enum, accent, bkgnd))
	if err != nil {
		t.Fatalf("fixture: %v", err)
	}
	th, err := Parse(doc.Root())
	if err != nil {
		t.Fatalf("Parse: %v", err)
	}
	return th
}

// cells builds a Context from the shape's index cells: all theme
// indexes enum, every quick style colour and matrix qs, the others as
// given in over (a name missing is 0, as a cell no sheet stores),
// root the root style sheet's values by property.
func cells(enum, qs int, over map[string]int, root map[Prop]string, conn bool) Context {
	v := map[string]int{
		CellThemeIndex: enum, CellColorScheme: enum, CellEffectScheme: enum, CellConnScheme: enum, CellFontScheme: enum,
		CellQSLineColor: qs, CellQSFillColor: qs, CellQSFontColor: qs, CellQSLineMatrix: qs, CellQSFillMatrix: qs, CellQSFontMatrix: qs,
	}
	for k, n := range over {
		v[k] = n
	}
	return Context{
		Index: func(name string) (int, error) { return v[name], nil },
		Root: func(p Prop) (string, error) {
			if s, ok := root[p]; ok {
				return s, nil
			}
			return "", errors.New("not stored")
		},
		Connector: conn,
	}
}

// sameValue reports whether got equals want as Visio values: colours
// case-insensitively, numbers numerically to 1e-12, others exactly.
func sameValue(got, want string) bool {
	if strings.HasPrefix(want, "#") {
		return strings.EqualFold(got, want)
	}
	g, err1 := strconv.ParseFloat(got, 64)
	w, err2 := strconv.ParseFloat(want, 64)
	if err1 == nil && err2 == nil {
		return math.Abs(g-w) <= 1e-12*math.Max(1, math.Abs(w))
	}
	return got == want
}

// TestValue checks one row per rule of docs/vsdx-design.md (Theme
// resolution). Expected values are the corpus's cached values of the
// shape cited (a cell storing a THEMEVAL() formula with its cached
// V), libvisio's import test expectations, or MS-VSDX's literal
// tables; an error row names the reason's text.
func TestValue(t *testing.T) {
	blue := parseFixture(t, 33, "5B9BD5", "FFFFFF")
	drawing := parseFixture(t, 59, "4672C4", "FFFFFF")
	dark := parseFixture(t, 33, "5B9BD5", "202020")
	root := map[Prop]string{LineWeight: "0.01041666666666667", LinePattern: "1", FillPattern: "1", LatinFont: "Calibri"}
	for _, tc := range []struct {
		name, source string
		th           *Theme
		p            Prop
		ctx          Context
		want         string
		wantErr      string
	}{
		// Quick style 100 through variation style scheme 0 (fill, line,
		// font index 4) and the monotone colour scheme 0 (varColor1).
		{"fill matrix 100", "libvisio importtest blue-box: fill #5b9bd5 (blue-box.vsdx page0/s75)", blue, FillColor, cells(33, 100, nil, root, false), "#5B9BD5", ""},
		{"line colour 100 (lt1 shade 58%)", "blue-box.vsdx s75 LineColor V='#c8c8c8' F='Inh'", blue, LineColor, cells(33, 100, nil, root, false), "#C8C8C8", ""},
		{"line weight 100 (3175 EMU)", "blue-box.vsdx s75 LineWeight V='0.003472222222222222' F='Inh'", blue, LineWeight, cells(33, 100, nil, root, false), "0.003472222222222222", ""},
		{"text colour 100 (lt1)", `blue-box.vsdx s75 Char.Color V='#feffff' F='THEMEVAL("TextColor",RGB(0,0,0))'`, blue, TextColor, cells(33, 100, nil, root, false), "#FEFFFF", ""},
		{"latin face", "blue-box.vsdx s75 Char.Font V='Calibri' (major = minor = Calibri)", blue, LatinFont, cells(33, 100, nil, root, false), "Calibri", ""},
		// Quick style 102: varStyle 2 (index 5), shade 50% and 75%.
		{"line colour 102 (phClr shade 50%)", "Drawing.vsdx page0/s1 LineColor V='#31528f' F='Inh'", drawing, LineColor, cells(59, 102, nil, root, false), "#31528F", ""},
		{"line weight 102 (9525 EMU)", "Drawing.vsdx page0/s1 LineWeight V='0.01041666666666667' F='Inh'", drawing, LineWeight, cells(59, 102, nil, root, false), "0.01041666666666667", ""},
		{"text colour 102 (lt1)", "Drawing.vsdx page0/s1 Char.Color V='#feffff'", drawing, TextColor, cells(59, 102, nil, root, false), "#FEFFFF", ""},
		{"line colour 101 (phClr shade 75%)", "testfile6.vsdx page shapes 421 and 424 LineColor V='#3d64ac' F='Inh'", drawing, LineColor, cells(59, 101, nil, root, false), "#3D64AC", ""},
		{"text colour 101 (phClr shade 75%)", "testfile6.vsdx shape 424 Char.Color V='#3d64ac' F='Inh'", drawing, TextColor, cells(59, 101, nil, root, false), "#3D64AC", ""},
		// Non-monotone variation colour scheme: varColor(q-99).
		{"fill colour 101 in scheme 1", "libvisio importtest testfile3: fill #b43500 (varColor2 of variation scheme 1)", blue, FillColor, cells(33, 4, map[string]int{CellQSFillColor: 101, CellVarColor: 1}, root, false), "#B43500", ""},
		// Patterns from the DrawingML fill and line kinds.
		{"fill pattern of solidFill", "ISO/IEC 29500-1 20.1.8.54 solidFill; blue-box fill style 4", blue, FillPattern, cells(33, 4, nil, root, false), "1", ""},
		{"line pattern of solid ln", "ISO/IEC 29500-1 20.1.8.48 prstDash solid; blue-box ln 4", blue, LinePattern, cells(33, 4, nil, root, false), "1", ""},
		{"connector dash not derived", "blue-box connector ln 2: prstDash sysDash", blue, LinePattern, cells(33, 2, nil, root, true), "", "dash sysDash not derived"},
		{"connector by QuickStyleType 3", "MS-VSDX 2.4.4.277: connector ln 3 is 25400 EMU", blue, LineWeight, cells(33, 3, map[string]int{CellQSType: 3}, root, false), "0.02777777777777778", ""},
		{"effect by QuickStyleType 1 on a connector", "MS-VSDX 2.4.4.277: effect ln 3 is 9525 EMU", blue, LineWeight, cells(33, 3, map[string]int{CellQSType: 1}, root, true), "0.01041666666666667", ""},
		// No Theme column (MS-VSDX 2.5.9.12).
		{"no theme fill", `60973.vsdx master5 FillForegnd THEMEVAL("FillColor") V='#96afcf'`, nil, FillColor, cells(0, 0, nil, root, false), "#96AFCF", ""},
		{"no theme line", `60973.vsdx master5 LineColor THEMEVAL("LineColor") V='#1f477d'`, nil, LineColor, cells(0, 0, nil, root, false), "#1F477D", ""},
		{"no theme text", "MS-VSDX 2.5.9.12 TextColor No Theme #000000", nil, TextColor, cells(0, 0, nil, root, false), "#000000", ""},
		{"no theme weight from root", "60973.vsdx master5: LineWeight = root style sheet", blue, LineWeight, cells(0, 0, nil, root, false), "0.01041666666666667", ""},
		{"no theme when one index is 0", "MS-VSDX 2.5.3.160: ThemeIndex, ColorSchemeIndex or FontSchemeIndex 0", blue, FillColor, cells(33, 100, map[string]int{CellFontScheme: 0}, root, false), "#96AFCF", ""},
		// Matrix 0: the root style sheet.
		{"matrix 0 weight", "MS-VSDX 2.4.4.274 QuickStyleLineMatrix 0", blue, LineWeight, cells(33, 0, nil, root, false), "0.01041666666666667", ""},
		// QuickStyleVariation (MS-VSDX 2.4.4.278).
		{"variation keeps a contrasting colour", "fill #5B9BD5 vs bkgnd #FFFFFF: luminance difference 41%", blue, FillColor, cells(33, 100, map[string]int{CellQSVariation: 8}, root, false), "#5B9BD5", ""},
		{"variation on a dark background is white", "text dk1 #000000 vs bkgnd #202020: under 16.66%, background under 72.92%", dark, TextColor, cells(33, 1, map[string]int{CellQSFontColor: 0, CellQSVariation: 2}, root, false), "#FFFFFF", ""},
		{"variation on a light background not derived", "text lt1 #FEFFFF vs bkgnd #FFFFFF", blue, TextColor, cells(33, 100, map[string]int{CellQSVariation: 2}, root, false), "", "contrast colour"},
		// Not derived.
		{"tint", "line style 1: phClr tint 20%", blue, LineColor, cells(33, 1, nil, root, false), "", "colour modifier tint not derived"},
		{"gradient fill", "fill style 3: gradFill", blue, FillColor, cells(33, 3, nil, root, false), "", "fill style gradFill not derived"},
		{"colour slot 200", "QuickStyleFillColor 200 is not in MS-VSDX's table", blue, FillColor, cells(33, 4, map[string]int{CellQSFillColor: 200}, root, false), "", "QuickStyleFillColor 200 not derived"},
		{"custom colour scheme", "MS-VSDX 2.4.4.58: 65535 is a master's custom scheme", blue, FillColor, cells(33, 100, map[string]int{CellColorScheme: 65535}, root, false), "", "custom color scheme"},
		{"other colour scheme", "ColorSchemeIndex 40 against a part of 33", blue, FillColor, cells(33, 100, map[string]int{CellColorScheme: 40}, root, false), "", "color scheme 40 is not the theme part's (33)"},
		{"no theme part", "a Themed cell with indices but no theme part", nil, FillColor, cells(33, 100, nil, root, false), "", "no theme part"},
		{"connector fill 4 out of range", "connector scheme has 3 fills", blue, FillColor, cells(33, 4, nil, root, true), "", "fill style 4 not in the theme part"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			got, err := Value(tc.th, tc.p, tc.ctx)
			if tc.wantErr != "" {
				if err == nil || !strings.Contains(err.Error(), tc.wantErr) {
					t.Fatalf("Value = %q, %v; want an error containing %q (%s)", got, err, tc.wantErr, tc.source)
				}
				return
			}
			if err != nil || !sameValue(got, tc.want) {
				t.Fatalf("Value = %q, %v; want %q (%s)", got, err, tc.want, tc.source)
			}
		})
	}
}

// TestShade checks the shade arithmetic in linear light against the
// corpus's cached values: accent 4672C4 at 50% is #31528F
// (Drawing.vsdx s1 LineColor) and at 75% #3D64AC (testfile6.vsdx
// 421), lt1 FEFFFF at 58% is #C8C8C8 (blue-box.vsdx s75 LineColor).
func TestShade(t *testing.T) {
	for _, tc := range []struct {
		in   string
		f    float64
		want string
	}{{"#4672C4", 0.5, "#31528F"}, {"#4672C4", 0.75, "#3D64AC"}, {"#FEFFFF", 0.58, "#C8C8C8"}, {"#000000", 0.5, "#000000"}, {"#FFFFFF", 1, "#FFFFFF"}} {
		c, ok := ParseHex(tc.in)
		if !ok {
			t.Fatalf("ParseHex(%s) failed", tc.in)
		}
		if got := shade(c, tc.f).Hex(); got != tc.want {
			t.Errorf("shade(%s, %v) = %s, want %s", tc.in, tc.f, got, tc.want)
		}
	}
}

// TestParseRefuses checks that a part whose root is not a:theme, or
// that has no themeElements, is an error, and that a theme with no
// components parses and evaluates to errors, never a value.
func TestParseRefuses(t *testing.T) {
	for _, src := range []string{`<x/>`, `<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"/>`} {
		doc, err := tree.ParseString(src)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Parse(doc.Root()); err == nil {
			t.Errorf("Parse(%s) = nil error, want one", src)
		}
	}
	doc, err := tree.ParseString(`<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements/></a:theme>`)
	if err != nil {
		t.Fatal(err)
	}
	th, err := Parse(doc.Root())
	if err != nil {
		t.Fatalf("Parse(empty themeElements): %v", err)
	}
	for _, p := range []Prop{FillColor, LineColor, TextColor, LineWeight, LinePattern, FillPattern, LatinFont} {
		if got, err := Value(th, p, cells(33, 100, nil, nil, false)); err == nil {
			t.Errorf("Value(%s) on an empty theme = %q, want an error", p, got)
		}
	}
}

// FuzzParse parses arbitrary bytes as a theme part and evaluates every
// property with several index sets; it must never panic. qs sets the
// index cells twice: every quick style cell to qs with the variation
// cells from its low bits (as before), and, so that a quick style of
// 100 to 103 can meet every variation style and colour scheme, the
// quick style cells to bits 0-9, VariationStyleIndex to bits 10-12,
// VariationColorIndex to 13-15, QuickStyleVariation to 16-19 and
// QuickStyleType to 20-21.
func FuzzParse(f *testing.F) {
	f.Add([]byte(fixtureXML(f, 33, "5B9BD5", "FFFFFF")), 100)
	f.Add([]byte(`<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:clrScheme><a:dk1><a:schemeClr val="dk1"/></a:dk1></a:clrScheme></a:themeElements></a:theme>`), 0)
	f.Fuzz(func(t *testing.T, data []byte, qs int) {
		doc, err := tree.Parse(data)
		if err != nil {
			return
		}
		th, err := Parse(doc.Root())
		if err != nil {
			return
		}
		q := qs & 1023
		packed := map[string]int{
			CellVarStyle: (qs >> 10) & 7, CellVarColor: (qs >> 13) & 7, CellQSVariation: (qs >> 16) & 15, CellQSType: (qs >> 20) & 3,
		}
		for _, enum := range []int{0, 33, 65535} {
			for _, conn := range []bool{false, true} {
				for _, ctx := range []Context{
					cells(enum, qs, map[string]int{CellVarColor: qs & 3, CellVarStyle: qs & 7, CellQSVariation: qs & 15, CellQSType: qs & 3}, map[Prop]string{LineWeight: "x"}, conn),
					cells(enum, q, packed, map[Prop]string{LineWeight: "x"}, conn),
				} {
					fuzzValues(t, th, ctx)
				}
			}
		}
	})
}

// fuzzValues evaluates every property of th in ctx; a colour it
// returns must be a #RRGGBB value.
func fuzzValues(t *testing.T, th *Theme, ctx Context) {
	t.Helper()
	for _, p := range []Prop{FillColor, LineColor, TextColor, LineWeight, LinePattern, FillPattern, LatinFont, "Other"} {
		v, err := Value(th, p, ctx)
		if err != nil {
			continue
		}
		if p == FillColor || p == LineColor || p == TextColor {
			if _, ok := ParseHex(v); !ok {
				t.Errorf("Value(%s) = %q, want a #RRGGBB colour", p, v)
			}
		}
	}
}

// TestVariationStyleIndexZero checks that a vt:varStyle whose fill,
// line or font index is 0 (the indexes are 1-based positions in the
// style lists; 0 names none) is an error naming it, not a panic: a
// part fuzzing found reachable through intAttr, which accepts 0.
func TestVariationStyleIndexZero(t *testing.T) {
	src := fixtureXML(t, 33, "5B9BD5", "FFFFFF")
	first := `varStyle fillIdx="4" lineIdx="4" effectIdx="4" fontIdx="4"`
	if !strings.Contains(src, first) {
		t.Fatalf("fixture theme has no %s", first)
	}
	src = strings.Replace(src, first, `varStyle fillIdx="0" lineIdx="0" effectIdx="0" fontIdx="0"`, 1)
	doc, err := tree.ParseString(src)
	if err != nil {
		t.Fatal(err)
	}
	th, err := Parse(doc.Root())
	if err != nil {
		t.Fatalf("Parse: %v", err)
	}
	for _, p := range []Prop{FillColor, FillPattern, LineColor, LineWeight, LinePattern, TextColor} {
		got, err := Value(th, p, cells(33, 100, nil, nil, false))
		if err == nil || !strings.Contains(err.Error(), "variation style index 0 not derived") {
			t.Errorf("Value(%s) = %q, %v; want an error naming variation style index 0", p, got, err)
		}
	}
}

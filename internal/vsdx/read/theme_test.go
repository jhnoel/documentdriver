package read

import (
	"bytes"
	"encoding/json"
	"math"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestPageV19Theme checks fixture V19 (testdata/vsdx/v19-theme,
// PROVENANCE.md) through read and the drawing view: s1's Themed fill
// and line evaluate through the theme part to fill #5B9BD5 and line
// 0.25 pt #C8C8C8 dash "1", origins theme; s2's line colour (style 1,
// tint) is omitted with the reason naming the modifier and its
// weight and dash are kept; the SVG draws the fills, s1's stroke and
// the Themed text colour #FEFFFF in Calibri.
func TestPageV19Theme(t *testing.T) {
	input := fixtureBytes(t, "v19-theme")
	got, err := Page(input, "BASE", "page0", Options{Detail: "full"})
	if err != nil {
		t.Fatalf("Page(v19): %v", err)
	}
	type paint struct {
		Hex string `json:"hex"`
	}
	var v struct {
		Objects []struct {
			ID   string `json:"id"`
			Fill *paint `json:"fill"`
			Line *struct {
				W     *float64 `json:"w"`
				Color *paint   `json:"color"`
				Dash  string   `json:"dash"`
			} `json:"line"`
			Origins map[string]string `json:"origins"`
			Omitted []struct {
				Prop   string `json:"prop"`
				Reason string `json:"reason"`
			} `json:"omitted"`
		} `json:"objects"`
	}
	if err := json.Unmarshal(got, &v); err != nil {
		t.Fatalf("Unmarshal: %v", err)
	}
	if len(v.Objects) != 2 {
		t.Fatalf("objects = %d, want 2", len(v.Objects))
	}
	s1, s2 := v.Objects[0], v.Objects[1]
	if s1.Fill == nil || s1.Fill.Hex != "#5B9BD5" || s1.Origins["fill"] != "theme" {
		t.Errorf("s1 fill = %+v origin %q, want #5B9BD5 from theme", s1.Fill, s1.Origins["fill"])
	}
	if l := s1.Line; l == nil || l.W == nil || *l.W != 0.25 || l.Color == nil || l.Color.Hex != "#C8C8C8" || l.Dash != "1" || s1.Origins["line"] != "theme" {
		t.Errorf("s1 line = %+v origin %q, want w 0.25 #C8C8C8 dash 1 from theme", l, s1.Origins["line"])
	}
	if len(s1.Omitted) != 0 {
		t.Errorf("s1 omitted = %v, want none", s1.Omitted)
	}
	if l := s2.Line; l == nil || l.W == nil || *l.W != 0.75 || l.Color != nil || l.Dash != "1" {
		t.Errorf("s2 line = %+v, want w 0.75, dash 1, no colour", l)
	}
	want := "themed value not derived: colour modifier tint not derived"
	if len(s2.Omitted) != 1 || s2.Omitted[0].Prop != "line" || s2.Omitted[0].Reason != want {
		t.Errorf("s2 omitted = %v, want line %q", s2.Omitted, want)
	}
	var b bytes.Buffer
	if err := WritePageSVG(&b, input, "BASE", "page0", Options{}); err != nil {
		t.Fatalf("WritePageSVG: %v", err)
	}
	svg := b.String()
	for _, s := range []string{`fill="#5B9BD5"`, `stroke="#C8C8C8"`, `fill="#FEFFFF"`, `font-family="Calibri`} {
		if !strings.Contains(svg, s) {
			t.Errorf("SVG has no %s", s)
		}
	}
}

// TestPageV19InheritedThemeVal checks that a style cell holding
// THEMEVAL("<property>",<default>) is evaluated for the shape that
// inherits it, not shown as the style's cached value (the qs-box.vsdx
// style 7 LineColor case: V #000000 cached for the style itself). V19
// patched: style 3 (Normal) gets LineColor THEMEVAL("LineColor",
// RGB(0,0,0)) V #000000 and LineWeight THEMEVAL("ConnectorWeight",
// 0.24PT); s1 and s2 store neither cell, and s2's ThemeIndex is 0 (No
// Theme). s1 (quick style 100): line colour #C8C8C8 (lt1 FEFFFF shade
// 58%, as TestPageV19Theme's s1 Themed cell), origin theme; its
// weight is omitted, since THEMEVAL("ConnectorWeight") in a LineWeight
// cell is not derived. s2: the defaults #000000 and 0.24 pt (the
// ShapeSheet reference for THEMEVAL: the second argument when there is
// no theme); the line's origin is theme through s2's own Themed
// LinePattern, the most inherited of its cells.
func TestPageV19InheritedThemeVal(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	pb, err := os.ReadFile(filepath.Join(root, "testdata", "vsdx", "v19-theme", "visio", "pages", "page1.xml"))
	if err != nil {
		t.Fatal(err)
	}
	page := string(pb)
	cellsOld := `<Cell N='LineWeight' V='Themed' F='THEMEVAL()'/><Cell N='LineColor' V='Themed' F='THEMEVAL()'/>`
	if strings.Count(page, cellsOld) != 2 || strings.Count(page, `<Cell N='ThemeIndex' V='65534'/>`) != 2 {
		t.Fatal("fixture V19 page no longer has two shapes with the cells this test removes")
	}
	newPage := strings.ReplaceAll(page, cellsOld, "")
	// The second shape's ThemeIndex: No Theme.
	at := strings.LastIndex(newPage, `<Cell N='ThemeIndex' V='65534'/>`)
	newPage = newPage[:at] + `<Cell N='ThemeIndex' V='0'/>` + newPage[at+len(`<Cell N='ThemeIndex' V='65534'/>`):]
	path := vsdxtest.Patched(t, "v19-theme", map[string][2]string{
		"visio/document.xml": {
			`<StyleSheet ID='3' NameU='Normal' IsCustomNameU='1' Name='Normal' IsCustomName='1' LineStyle='6' FillStyle='6' TextStyle='6'/>`,
			`<StyleSheet ID='3' NameU='Normal' IsCustomNameU='1' Name='Normal' IsCustomName='1' LineStyle='6' FillStyle='6' TextStyle='6'>` +
				`<Cell N='LineWeight' V='0.003333333333333333' U='PT' F='THEMEVAL("ConnectorWeight",0.24PT)'/>` +
				`<Cell N='LineColor' V='#000000' F='THEMEVAL("LineColor",RGB(0,0,0))'/></StyleSheet>`,
		},
		"visio/pages/page1.xml": {page, newPage},
	})
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	got, err := Page(b, "BASE", "page0", Options{Detail: "full"})
	if err != nil {
		t.Fatalf("Page: %v", err)
	}
	var v struct {
		Objects []struct {
			Line *struct {
				W     *float64 `json:"w"`
				Color *struct {
					Hex string `json:"hex"`
				} `json:"color"`
			} `json:"line"`
			Origins map[string]string `json:"origins"`
			Omitted []struct {
				Prop   string `json:"prop"`
				Reason string `json:"reason"`
			} `json:"omitted"`
		} `json:"objects"`
	}
	if err := json.Unmarshal(got, &v); err != nil {
		t.Fatalf("Unmarshal: %v", err)
	}
	if len(v.Objects) != 2 {
		t.Fatalf("objects = %d, want 2", len(v.Objects))
	}
	s1, s2 := v.Objects[0], v.Objects[1]
	if l := s1.Line; l == nil || l.Color == nil || l.Color.Hex != "#C8C8C8" || l.W != nil || s1.Origins["line"] != "theme" {
		t.Errorf("s1 line = %+v origin %q, want colour #C8C8C8, no weight, origin theme", l, s1.Origins["line"])
	}
	want := `themed value not derived: THEMEVAL("ConnectorWeight") in a LineWeight cell not derived`
	if len(s1.Omitted) != 1 || s1.Omitted[0].Prop != "line" || s1.Omitted[0].Reason != want {
		t.Errorf("s1 omitted = %+v, want line %q", s1.Omitted, want)
	}
	if l := s2.Line; l == nil || l.Color == nil || l.Color.Hex != "#000000" || l.W == nil || math.Abs(*l.W-0.24) > 1e-9 || s2.Origins["line"] != "theme" {
		t.Errorf("s2 line = %+v origin %q, want colour #000000 and w 0.24 (the defaults), origin theme (its Themed LinePattern)", l, s2.Origins["line"])
	}
	if len(s2.Omitted) != 0 {
		t.Errorf("s2 omitted = %+v, want none", s2.Omitted)
	}
}

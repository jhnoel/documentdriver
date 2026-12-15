package read

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"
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

package read

import (
	"bytes"
	"encoding/json"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// fillRead is the fill part of one object of a full-detail read.
type fillRead struct {
	ID      string            `json:"id"`
	Fill    json.RawMessage   `json:"fill"`
	Origins map[string]string `json:"origins"`
	Omitted []struct {
		Prop   string `json:"prop"`
		Reason string `json:"reason"`
	} `json:"omitted"`
}

// readFill returns object id of page0 of the drawing at path, read at
// full detail.
func readFill(t *testing.T, path, id string) fillRead {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	out, err := Page(data, "B", "page0", Options{Detail: "full"})
	if err != nil {
		t.Fatalf("Page: %v", err)
	}
	var v struct {
		Objects []fillRead `json:"objects"`
	}
	if err := json.Unmarshal(out, &v); err != nil {
		t.Fatal(err)
	}
	for _, o := range v.Objects {
		if o.ID == id {
			return o
		}
	}
	t.Fatalf("no object %s", id)
	return fillRead{}
}

// fillOmission returns the reason fill is in o's omitted, or "".
func fillOmission(o fillRead) string {
	for _, om := range o.Omitted {
		if om.Prop == "fill" {
			return om.Reason
		}
	}
	return ""
}

// v1Shape is the stored foreground of V1's s1, the anchor the gradient
// patches insert after.
const v1Shape = `<Cell N='FillForegnd' V='#4472c4'/>`

// TestGradientFillOmitted checks the rows of ruling D10: a gradient
// fill (FillPattern 25 to 40) is not shown as its foreground colour
// but left out, with fill in omitted and the reason "gradient fill not
// derived", whichever sheet the pattern comes from: the shape's own
// cell, its master's (apache-poi test.vsdx's form: the master stores
// FillPattern 29, the instance an F='Inh' foreground), a style sheet's,
// or a cell whose value a theme formula cached. A FillPattern MS-VSDX
// does not define (above 40, not whole) is left out the same way, with
// its value. FillPattern 1 and a pattern from 2 to 24 read as before.
func TestGradientFillOmitted(t *testing.T) {
	const page = "visio/pages/page1.xml"
	gradient := "gradient fill not derived"
	for _, tc := range []struct {
		name, fixture, id string
		edits             map[string][2]string
		fill, reason      string
	}{
		{"local 30", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='30'/>`}}, "", gradient},
		{"local 25", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='25'/>`}}, "", gradient},
		{"local 40", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='40'/>`}}, "", gradient},
		{"theme formula cached 36", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='36' F='THEMEVAL()'/>`}}, "", gradient},
		{"master 29", "v2-master", "page0/s1", map[string][2]string{
			"visio/masters/master1.xml": {`<Cell N='FillForegnd' V='#FFFFFF'/>`, `<Cell N='FillForegnd' V='#FFFFFF'/><Cell N='FillPattern' V='29'/>`},
			page:                        {`<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/></Shape>`, `<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='FillForegnd' V='#ffffff' F='Inh'/></Shape>`},
		}, "", gradient},
		{"style sheet 35", "v1-minimal", "page0/s1", map[string][2]string{"visio/document.xml": {`<Cell N='FillPattern' V='1'/>`, `<Cell N='FillPattern' V='35'/>`}}, "", gradient},
		{"undefined 41", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='41'/>`}}, "", "FillPattern 41 not derived"},
		{"undefined 2.5", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='2.5'/>`}}, "", "FillPattern 2.5 not derived"},
		{"solid 1", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='1'/>`}}, `{"hex":"#4472C4"}`, ""},
		{"pattern 24", "v1-minimal", "page0/s1", map[string][2]string{page: {v1Shape, v1Shape + `<Cell N='FillPattern' V='24'/><Cell N='FillBkgndTrans' V='1'/>`}}, `{"hex":"#4472C4","pattern":"cross_hatch_fine","bg":"none"}`, ""},
	} {
		t.Run(tc.name, func(t *testing.T) {
			o := readFill(t, vsdxtest.Patched(t, tc.fixture, tc.edits), tc.id)
			if string(o.Fill) != tc.fill {
				t.Errorf("fill = %s, want %q", o.Fill, tc.fill)
			}
			if got := fillOmission(o); got != tc.reason {
				t.Errorf("fill omission = %q, want %q", got, tc.reason)
			}
			if _, has := o.Origins["fill"]; has != (tc.fill != "") {
				t.Errorf("origins %v: a fill origin only when the fill is shown", o.Origins)
			}
		})
	}
}

// TestGradientFillSVG checks the svg row of ruling D10: the view draws
// a gradient as before, solid in its foreground colour (one of its
// listed limits), although read no longer shows that colour as the
// fill.
func TestGradientFillSVG(t *testing.T) {
	path := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{"visio/pages/page1.xml": {v1Shape, v1Shape + `<Cell N='FillPattern' V='30'/>`}})
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var b bytes.Buffer
	if err := WritePageSVG(&b, data, "B", "page0", Options{}); err != nil {
		t.Fatalf("WritePageSVG: %v", err)
	}
	svg := b.String()
	if !strings.Contains(svg, `data-role="fill"`) || !strings.Contains(strings.ToUpper(svg), "#4472C4") {
		t.Errorf("svg does not draw the gradient solid in #4472C4:\n%s", svg)
	}
	if strings.Contains(svg, "fill not derived") {
		t.Errorf("svg notes the gradient as not drawn:\n%s", svg)
	}
}

package read

import (
	"bytes"
	"encoding/json"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestPageHugeCoordinate checks contract §10 on a shape whose stored
// PinX (1E+307 inches) is finite but overflows to +Inf in points: read
// --page succeeds, leaves that shape out with a note at its address,
// and shows every other object (hunt finding 5).
func TestPageHugeCoordinate(t *testing.T) {
	path := vsdxtest.Patched(t, "v5-glue", map[string][2]string{
		"visio/pages/page1.xml": {"N='PinX' V='5'", "N='PinX' V='1E+307'"},
	})
	input, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	b, err := Page(input, "sha256:x", "page0", Options{})
	if err != nil {
		t.Fatalf("Page: %v", err)
	}
	ids := pageIDs(t, b)
	if slices.Contains(ids, "page0/s2") {
		t.Errorf("objects %v include page0/s2, whose box is not finite", ids)
	}
	if !slices.Contains(ids, "page0/s1") || !slices.Contains(ids, "page0/s6") {
		t.Errorf("objects %v lack the readable shapes page0/s1 and page0/s6", ids)
	}
	var v struct {
		Notes []Note `json:"notes"`
	}
	if err := json.Unmarshal(b, &v); err != nil {
		t.Fatal(err)
	}
	if !slices.ContainsFunc(v.Notes, func(n Note) bool { return n.At == "page0/s2" }) {
		t.Errorf("notes %v have no entry at page0/s2", v.Notes)
	}
	for _, units := range []string{"pt", "in"} {
		if _, err := Page(input, "sha256:x", "page0", Options{Units: units, Detail: "full"}); err != nil {
			t.Errorf("Page units %s detail full: %v", units, err)
		}
		if _, err := Page(input, "sha256:x", "page0", Options{Units: units, Detail: "sites"}); err != nil {
			t.Errorf("Page units %s detail sites: %v", units, err)
		}
	}
}

// TestPageHugeSize checks that a page whose PageWidth overflows in
// points reads with its size left out and a note, never an io error.
func TestPageHugeSize(t *testing.T) {
	path := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/pages.xml": {"N='PageWidth' V='8.5'", "N='PageWidth' V='1E+307'"},
	})
	input, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	b, err := Page(input, "sha256:x", "page0", Options{})
	if err != nil {
		t.Fatalf("Page: %v", err)
	}
	var v struct {
		Size  []json.Number `json:"size"`
		Notes []Note        `json:"notes"`
	}
	if err := json.Unmarshal(b, &v); err != nil {
		t.Fatal(err)
	}
	if v.Size != nil {
		t.Errorf("size %v shown for a page whose width is not finite in points", v.Size)
	}
	if !slices.ContainsFunc(v.Notes, func(n Note) bool { return n.At == "page0" }) {
		t.Errorf("notes %v have no entry at page0", v.Notes)
	}
}

// TestPageNumbersNotFiniteWhenShown checks that a stored value that is
// finite, and not in percent or in points, is not derived: the page
// reads without it, in JSON and drawn.
func TestPageNumbersNotFiniteWhenShown(t *testing.T) {
	for _, tc := range []struct{ cells, lacks string }{
		{"<Cell N='ShdwForegndTrans' V='1E+307'/>", "transparency"},
		{"<Cell N='TextBkgndTrans' V='1E+307'/>", `background":`},
		{"<Cell N='LeftMargin' V='1E+307'/>", `margins":`},
		{"<Cell N='TxtPinX' V='1E+308'/>", "never"},
		{"<Section N='Character'><Row IX='0'><Cell N='Size' V='1E+307'/></Row></Section>", "font-size"},
		{"<Section N='Paragraph'><Row IX='0'><Cell N='SpLine' V='-1E+307'/><Cell N='IndLeft' V='1E+307'/></Row></Section>", "style="},
		{"<Section N='Paragraph'><Row IX='0'><Cell N='SpLine' V='-1E+306'/></Row></Section><Section N='Character'><Row IX='0'><Cell N='Size' V='100'/></Row></Section>", "never"},
		{"<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1E+307'/><Cell N='Y' V='1'/></Row></Section>", "never"},
	} {
		shape := "<Shape ID='90' Type='Shape'><Cell N='PinX' V='1'/><Cell N='PinY' V='1'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/><Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Cell N='LinePattern' V='1'/><Cell N='ShdwPattern' V='1'/><Cell N='ShdwForegnd' V='#112233'/><Cell N='TextBkgnd' V='#112233'/>" + tc.cells + "<Text>abc def</Text></Shape></Shapes>"
		input, err := os.ReadFile(vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
			"visio/pages/page1.xml": {"</Shapes>", shape},
		}))
		if err != nil {
			t.Fatal(err)
		}
		page, err := Page(input, "sha256:x", "page0", Options{})
		if err != nil {
			t.Fatalf("%s: Page: %v", tc.cells, err)
		}
		var svg bytes.Buffer
		if err := WritePageSVG(&svg, input, "sha256:x", "page0", Options{}); err != nil {
			t.Fatalf("%s: WritePageSVG: %v", tc.cells, err)
		}
		for _, text := range []string{string(page), svg.String()} {
			if strings.Contains(text, "Inf") || strings.Contains(text, "NaN") {
				t.Errorf("%s: a number that is not finite is shown: %s", tc.cells, text)
			}
		}
		if strings.Contains(string(page), tc.lacks) {
			t.Errorf("%s: %s is shown: %s", tc.cells, tc.lacks, page)
		}
	}
}

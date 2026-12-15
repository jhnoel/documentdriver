package read

import (
	"bytes"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// delMarker is the element Visio writes inside a master instance for
// a master sub-shape the instance deleted (Del, "deleted locally"; the
// ID is the unsigned maximum, as in the corpus's 60973.vsdx).
const delMarker = "<Shape Del='1' MasterShape='6' ID='4294967295'/>"

// deletedFixture returns V2 with the Pair instance's Left sub-shape
// (page0/s4, master shape 6, text "Left" from the master) replaced by
// Visio's deletion marker.
func deletedFixture(t *testing.T) []byte {
	t.Helper()
	path := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='4' Type='Shape' MasterShape='6'/>", delMarker},
	})
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("read patched fixture: %v", err)
	}
	return b
}

// TestDeletedSubShapeNotAnObject checks hunt3 finding 1 on the read
// side: a Del="1" shape is not an object. The page model, the
// summary's object count, find and the SVG view leave it out (V2 has
// s1, s2, s3 and s5 left; "Left", the deleted sub-shape's master
// text, is found nowhere and drawn nowhere).
func TestDeletedSubShapeNotAnObject(t *testing.T) {
	input := deletedFixture(t)
	page, err := PageModel(input, "page0", Options{})
	if err != nil {
		t.Fatalf("PageModel: %v", err)
	}
	var ids []string
	for _, o := range page.Objects {
		ids = append(ids, o.ID)
	}
	if got, want := strings.Join(ids, " "), "page0/s1 page0/s2 page0/s3 page0/s5"; got != want {
		t.Errorf("objects = %s, want %s", got, want)
	}
	sum, err := Document(input, "B")
	if err != nil {
		t.Fatalf("Document: %v", err)
	}
	if got := sum.Pages[0].Objects; got == nil || *got != 4 {
		t.Errorf("summary objects = %v, want 4", got)
	}
	res, err := Find(input, "B", FindRequest{Query: "Left"})
	if err != nil {
		t.Fatalf("Find: %v", err)
	}
	if len(res.Matches) != 0 {
		t.Errorf("find Left = %v, want no match", res.Matches)
	}
	var svg bytes.Buffer
	if err := WritePageSVG(&svg, input, "B", "page0", Options{}); err != nil {
		t.Fatalf("WritePageSVG: %v", err)
	}
	if strings.Contains(svg.String(), "Left") {
		t.Errorf("SVG draws the deleted sub-shape's text Left")
	}
	if !strings.Contains(svg.String(), "Right") {
		t.Errorf("SVG lost the live sub-shape's text Right")
	}
}

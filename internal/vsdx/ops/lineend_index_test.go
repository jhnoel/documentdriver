package ops_test

import (
	"bytes"
	"encoding/json"
	"os"
	"regexp"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// arrowheadRE matches one arrowhead path of the SVG view: its index
// and its path data.
var arrowheadRE = regexp.MustCompile(`<path data-role="arrowhead" data-arrow="([^"]*)" d="([^"]*)"`)

// lineEnds returns the begin and end arrows and sizes read shows for
// object id of page0 of path ("" and -1 when an end or size is not
// shown).
func lineEnds(t *testing.T, path, id string) (begin, end string, beginSize, endSize float64) {
	t.Helper()
	var line struct {
		Begin *struct {
			Arrow string   `json:"arrow"`
			Size  *float64 `json:"size"`
		} `json:"begin"`
		End *struct {
			Arrow string   `json:"arrow"`
			Size  *float64 `json:"size"`
		} `json:"end"`
	}
	if err := json.Unmarshal(readObj(t, path, id)["line"], &line); err != nil {
		t.Fatal(err)
	}
	beginSize, endSize = -1, -1
	if line.Begin != nil {
		begin = line.Begin.Arrow
		if line.Begin.Size != nil {
			beginSize = *line.Begin.Size
		}
	}
	if line.End != nil {
		end = line.End.Arrow
		if line.End.Size != nil {
			endSize = *line.End.Size
		}
	}
	return begin, end, beginSize, endSize
}

// arrowheads returns the arrowheads of page0's SVG view of path, index
// to path data, and the whole SVG (whose data-notes the caller
// searches).
func arrowheads(t *testing.T, path string) (heads map[string][]string, svg string) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var b bytes.Buffer
	if err := read.WritePageSVG(&b, data, "BASE", "page0", read.Options{}); err != nil {
		t.Fatalf("WritePageSVG: %v", err)
	}
	out := map[string][]string{}
	for _, m := range arrowheadRE.FindAllStringSubmatch(b.String(), -1) {
		out[m[1]] = append(out[m[1]], m[2])
	}
	return out, b.String()
}

// shownArrow is the arrow read shows for stored index n: the
// contract's name for 0, 4, 5 and 10, the index otherwise.
func shownArrow(n int) string {
	switch n {
	case 0:
		return ""
	case 4:
		return "triangle"
	case 5:
		return "stealth"
	case 10:
		return "dot"
	}
	return strconv.Itoa(n)
}

// TestLineEndsEveryIndex checks the Line ends rows for every built-in
// index 0 to 45 (vsd.ArrowMax, from Microsoft's BeginArrow page): the
// index string writes BeginArrow and EndArrow with the size, read
// shows the contract's name for 4, 5 and 10 and the index otherwise (no
// end for 0), sending read's value back writes nothing, and the index
// of a named arrow is the same write as its name (a no-op after it).
// The SVG view draws an arrowhead for every index but 0, its
// data-arrow the arrow read shows: stealth (5)
// and dot (10) have their own outlines, triangle (4) its own, and every other index is
// drawn as the triangle's outline (the same path data on the same
// connector) with a note naming it.
func TestLineEndsEveryIndex(t *testing.T) {
	path := lineShadowDrawing(t)
	var triangle []string
	for n := 4; n <= 45; n = next(n) {
		ix := strconv.Itoa(n)
		size := n % 7
		plan := `{"ops":[{"op":"object.set","at":"page0/s2","line":{"w":1,"begin":{"arrow":"` + ix + `","size":` + strconv.Itoa(size) + `},"end":"` + ix + `"}}]}`
		out, changed := refusalOut(t, path, plan)
		if len(changed) != 1 {
			t.Fatalf("arrow %d: changed = %v, want s2", n, changed)
		}
		begin, end, bs, _ := lineEnds(t, out, "page0/s2")
		if begin != shownArrow(n) || end != shownArrow(n) || bs != float64(size) {
			t.Errorf("arrow %d: read begin %q size %v, end %q; want %q size %d both ends", n, begin, bs, end, shownArrow(n), size)
		}
		back := `{"ops":[{"op":"object.set","at":"page0/s2","line":{"begin":{"arrow":"` + begin + `","size":` + strconv.Itoa(size) + `},"end":{"arrow":"` + end + `"}}}]}`
		if _, changed := refusalOut(t, out, back); len(changed) != 0 {
			t.Errorf("arrow %d: sending read's value back changed %v", n, changed)
		}
		if _, changed := refusalOut(t, out, `{"ops":[{"op":"object.set","at":"page0/s2","line":{"begin":"`+ix+`","end":"`+ix+`"}}]}`); len(changed) != 0 {
			t.Errorf("arrow %d: the index string again changed %v", n, changed)
		}
		heads, notes := arrowheads(t, out)
		shown := heads[shownArrow(n)]
		if len(shown) != 2 {
			t.Fatalf("arrow %d: SVG arrowheads %v, want two with data-arrow %q", n, heads, shownArrow(n))
		}
		switch n {
		case 4:
			triangle = shown
		case 5:
			if shown[0] == triangle[0] {
				t.Errorf("stealth drawn as the triangle: %s", shown[0])
			}
		case 10:
			if shown[0] == triangle[0] || shown[1] == triangle[1] {
				t.Errorf("dot drawn as the triangle: %v", shown)
			}
			if strings.Contains(notes, "arrow dot drawn as a triangle") || strings.Contains(notes, "arrow 10 drawn as a triangle") {
				t.Error("dot: the SVG notes name a triangle fallback")
			}
		default:
			if shown[0] != triangle[0] || shown[1] != triangle[1] {
				t.Errorf("arrow %d: path %v, want the triangle fallback %v", n, shown, triangle)
			}
			if !strings.Contains(notes, "arrow "+ix+" drawn as a triangle") {
				t.Errorf("arrow %d: the SVG notes do not name the triangle fallback", n)
			}
		}
	}
	zero, _ := refusalOut(t, path, `{"ops":[{"op":"object.set","at":"page0/s2","line":{"begin":"13","end":"13"}}]}`)
	cleared, changed := refusalOut(t, zero, `{"ops":[{"op":"object.set","at":"page0/s2","line":{"begin":"0","end":"0"}}]}`)
	if len(changed) != 1 {
		t.Fatalf("index 0: changed = %v, want s2", changed)
	}
	if b, e, _, _ := lineEnds(t, cleared, "page0/s2"); b != "" || e != "" {
		t.Errorf("index 0: read begin %q end %q, want no ends", b, e)
	}
	if heads, _ := arrowheads(t, cleared); len(heads) != 0 {
		t.Errorf("index 0: SVG arrowheads %v, want none", heads)
	}
}

// next returns the index after n in TestLineEndsEveryIndex's order:
// 4 (the triangle, whose outline the fallback is compared with) and 5
// first, then 1 to 3 and 6 to 45 (10, the dot, has its own outline).
func next(n int) int {
	switch n {
	case 5:
		return 1
	case 3:
		return 6
	}
	return n + 1
}

// TestLineEndsStoredOutOfRange checks a drawing that stores arrows
// Visio's range does not hold (BeginArrow 46, EndArrow 2.5): read
// shows them as stored, sending them back writes nothing, and a
// different out-of-range value is invalid_operation at the field.
func TestLineEndsStoredOutOfRange(t *testing.T) {
	path := vsdxtest.Patched(t, "v5-glue", map[string][2]string{
		"visio/pages/page1.xml": {"<Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/>", "<Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/><Cell N='BeginArrow' V='46'/><Cell N='EndArrow' V='2.5'/>"},
	})
	begin, end, _, _ := lineEnds(t, path, "page0/s3")
	if begin != "46" || end != "2.5" {
		t.Fatalf("read begin %q end %q, want 46 and 2.5 as stored", begin, end)
	}
	if _, changed := refusalOut(t, path, `{"ops":[{"op":"object.set","at":"page0/s3","line":{"begin":"46","end":{"arrow":"2.5"}}}]}`); len(changed) != 0 {
		t.Errorf("sending read's out-of-range arrows back changed %v", changed)
	}
	expectRefusalCode(t, path, `{"ops":[{"op":"object.set","at":"page0/s3","line":{"begin":"47"}}]}`, "invalid_operation", "line.begin")
	expectRefusalCode(t, path, `{"ops":[{"op":"object.set","at":"page0/s3","line":{"end":"46"}}]}`, "invalid_operation", "line.end")
}

// TestLineEndsClosedConnectorNoNote checks that a connector whose
// path is closed (v5-glue s3 made a triangle) is drawn with no
// arrowheads, and its arrow 13 gets no "drawn as a triangle" note:
// nothing is drawn for it.
func TestLineEndsClosedConnectorNoNote(t *testing.T) {
	path := vsdxtest.Patched(t, "v5-glue", map[string][2]string{
		"visio/pages/page1.xml": {
			"<Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width'/><Cell N='Y' V='0'/></Row>",
			"<Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/><Cell N='BeginArrow' V='13'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='0.5'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>",
		},
	})
	if b, _, _, _ := lineEnds(t, path, "page0/s3"); b != "13" {
		t.Fatalf("read begin %q, want 13", b)
	}
	heads, svg := arrowheads(t, path)
	if len(heads) != 0 {
		t.Errorf("closed connector: arrowheads %v, want none", heads)
	}
	if strings.Contains(svg, "arrow 13 drawn as a triangle") {
		t.Error("closed connector: a note says arrow 13 is drawn as a triangle, but nothing is drawn")
	}
}

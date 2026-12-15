package ops

import (
	"encoding/json"
	"errors"
	"math"
	"os"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// The D12 rows: a box, rot or flip component equal to what read shows
// is unchanged and its cells are not written, whatever they store; a
// component that changes is computed from the other cells' stored
// values. V1 s1 is patched to store PinX 1.23456789 and PinY
// 9.000001, so read rounds both (box [52.89, 26.67, 72, 36] on the
// 11 inch page).

// shownPinX and shownPinY are the patches of the D12 rows:
// V1 s1 storing PinX and PinY with more digits than read shows.
var (
	shownPinX = [2]string{"<Cell N='PinX' V='2'/>", "<Cell N='PinX' V='1.23456789'/>"}
	shownPinY = [2]string{"<Cell N='PinY' V='9'/>", "<Cell N='PinY' V='9.000001'/>"}
)

// shownFixture builds V1 with s1's PinX and PinY patched, and the
// further cell replacements given (old, new pairs), applied in turn.
func shownFixture(t *testing.T, more ...[2]string) string {
	t.Helper()
	member := "visio/pages/page1.xml"
	edits := [][2]string{shownPinX, shownPinY}
	edits = append(edits, more...)
	// vsdxtest.Patched takes one edit per member: fold the edits into
	// one replacement of the transform cell run they touch.
	src := vsdxtest.Fixture(t, "v1-minimal")
	body := propDeletePageXML(t, src)
	start := strings.Index(body, "<Cell N='PinX'")
	end := strings.Index(body, "<Cell N='ResizeMode'")
	if start < 0 || end < start {
		t.Fatalf("v1-minimal page1.xml has no transform cell run")
	}
	old := body[start:end]
	patched := old
	for _, e := range edits {
		if !strings.Contains(patched, e[0]) {
			t.Fatalf("v1-minimal s1 has no %q", e[0])
		}
		patched = strings.Replace(patched, e[0], e[1], 1)
	}
	return vsdxtest.Patched(t, "v1-minimal", map[string][2]string{member: {old, patched}})
}

// shownRead returns s1 of page0 of the drawing at path as read shows
// it in units ("pt" or "in"): its box and rot as numbers and its flips.
func shownRead(t *testing.T, path, units string) ([]float64, float64, bool, bool) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("read %s: %v", path, err)
	}
	got, err := read.Page(data, "B", "page0", read.Options{Units: units})
	if err != nil {
		t.Fatalf("read.Page: %v", err)
	}
	var v struct {
		Objects []struct {
			ID    string        `json:"id"`
			Box   []json.Number `json:"box"`
			Rot   json.Number   `json:"rot"`
			FlipH bool          `json:"flip_h"`
			FlipV bool          `json:"flip_v"`
		} `json:"objects"`
	}
	if err := json.Unmarshal(got, &v); err != nil {
		t.Fatalf("Unmarshal Page: %v", err)
	}
	for _, o := range v.Objects {
		if o.ID != "page0/s1" {
			continue
		}
		box := make([]float64, len(o.Box))
		for i, n := range o.Box {
			if box[i], err = n.Float64(); err != nil {
				t.Fatalf("box %v: %v", o.Box, err)
			}
		}
		rot := 0.0
		if o.Rot != "" {
			if rot, err = o.Rot.Float64(); err != nil {
				t.Fatalf("rot %q: %v", o.Rot, err)
			}
		}
		return box, rot, o.FlipH, o.FlipV
	}
	t.Fatal("no page0/s1 in Page")
	return nil, 0, false, false
}

// shownCell returns the stored value of s1's cell name in the page
// part of the drawing at path, as text, failing when it is absent.
func shownCell(t *testing.T, path, name string) string {
	t.Helper()
	xml := propDeletePageXML(t, path)
	key := "<Cell N='" + name + "' V='"
	i := strings.Index(xml, key)
	if i < 0 {
		t.Fatalf("no %s cell in %s", name, xml)
	}
	rest := xml[i+len(key):]
	return rest[:strings.IndexByte(rest, '\'')]
}

// shownNoWrite runs spec on src and checks it wrote nothing: changed
// and stale empty and the page part byte for byte as the input's.
func shownNoWrite(t *testing.T, src string, spec *ObjectSetSpec, units string) {
	t.Helper()
	changed, stale, out := transformRun(t, src, spec, nil, units)
	if len(changed) != 0 || stale != "" {
		t.Errorf("changed %v stale %q, want nothing", changed, stale)
	}
	if got, want := propDeletePageXML(t, out), propDeletePageXML(t, src); got != want {
		t.Errorf("the page changed:\ngot  %s\nwant %s", got, want)
	}
}

// TestSetTransformShownIdentity checks the D12 identity rows: read's
// box, rot and flips sent back write nothing on a shape storing PinX
// 1.23456789 (in points and in inches), on one whose Width is bound
// to a formula outside the allow list (no refusal), on one storing
// Angle with more digits than read shows, and on a flipped one.
func TestSetTransformShownIdentity(t *testing.T) {
	for _, tc := range []struct {
		name  string
		units string
		more  [][2]string
	}{
		{"pin digits", "pt", nil},
		{"pin digits in inches", "in", nil},
		{"width formula", "pt", [][2]string{{"<Cell N='Width' V='1'/>", "<Cell N='Width' V='1.00001' F='GUARD(1.00001)'/>"}}},
		{"angle digits", "pt", [][2]string{{"<Cell N='Angle' V='0'/>", "<Cell N='Angle' V='0.5235987756'/>"}}},
		{"flipped", "pt", [][2]string{{"<Cell N='FlipX' V='0'/>", "<Cell N='FlipX' V='1'/>"}}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			src := shownFixture(t, tc.more...)
			box, rot, fh, fv := shownRead(t, src, tc.units)
			shownNoWrite(t, src, &ObjectSetSpec{At: "page0/s1", Box: box, Rot: &rot, FlipH: &fh, FlipV: &fv}, tc.units)
			shownNoWrite(t, src, &ObjectSetSpec{At: "page0/s1", Rot: &rot}, tc.units)
			shownNoWrite(t, src, &ObjectSetSpec{At: "page0/s1", FlipH: &fh, FlipV: &fv}, tc.units)
		})
	}
}

// TestSetTransformShownWidth checks the D12 changed-component row:
// read's box with only the width changed to 144 writes Width 2, keeps
// PinY, Height, Angle and the flips byte for byte, and derives PinX
// from the stored 1.23456789 (left edge kept: 1.73456789), not from
// the shown 52.89 points (1.7345833...).
func TestSetTransformShownWidth(t *testing.T) {
	src := shownFixture(t)
	box, _, _, _ := shownRead(t, src, "pt")
	box[2] = 144
	changed, _, out := transformRun(t, src, &ObjectSetSpec{At: "page0/s1", Box: box}, nil, "pt")
	if len(changed) != 1 || changed[0] != "page0/s1" {
		t.Fatalf("changed = %v, want [page0/s1]", changed)
	}
	if got := shownCell(t, out, "Width"); got != "2" {
		t.Errorf("Width = %s, want 2", got)
	}
	for _, name := range []string{"PinY", "Height", "Angle", "FlipX", "FlipY"} {
		if got, want := shownCell(t, out, name), shownCell(t, src, name); got != want {
			t.Errorf("%s = %s, want the input's %s", name, got, want)
		}
	}
	pinX, err := strconv.ParseFloat(shownCell(t, out, "PinX"), 64)
	if err != nil {
		t.Fatal(err)
	}
	if math.Abs(pinX-1.73456789) > 1e-12 {
		t.Errorf("PinX = %v, want 1.73456789 (from the stored PinX, not its rounded box)", pinX)
	}
}

// TestSetTransformShownFormulaKept checks the D12 rows on a Width
// bound to GUARD(1.00001), outside the allow list: read's box with
// only the height changed writes Height and keeps Width and its
// formula, no refusal; a changed width is refused at box in the
// formula form, as before.
func TestSetTransformShownFormulaKept(t *testing.T) {
	width := [2]string{"<Cell N='Width' V='1'/>", "<Cell N='Width' V='1.00001' F='GUARD(1.00001)'/>"}
	src := shownFixture(t, width)
	box, _, _, _ := shownRead(t, src, "pt")
	height := append([]float64(nil), box...)
	height[3] = 72
	changed, _, out := transformRun(t, src, &ObjectSetSpec{At: "page0/s1", Box: height}, nil, "pt")
	if len(changed) != 1 {
		t.Fatalf("changed = %v, want [page0/s1]", changed)
	}
	if xml := propDeletePageXML(t, out); !strings.Contains(xml, width[1]) {
		t.Errorf("Width cell not kept byte for byte: %s", xml)
	}
	if got := shownCell(t, out, "Height"); got != "1" {
		t.Errorf("Height = %s, want 1", got)
	}

	w := append([]float64(nil), box...)
	w[2] = 144
	ws, err := edit.Begin(src)
	if err != nil {
		t.Fatal(err)
	}
	defer ws.Tx().Rollback()
	_, _, err = setTransform(ws, &ObjectSetSpec{At: "page0/s1", Box: w}, nil, "pt")
	var ce *cli.Error
	if !errors.As(err, &ce) || ce.Code != cli.CodeOperationFailed || ce.Path != "box" || !strings.Contains(ce.Detail, "Width F=GUARD(1.00001)") {
		t.Errorf("width change on a formula-bound Width: got %v, want operation_failed at box naming Width", err)
	}
}

// TestSetTransformShownAngleKept checks the D12 rot row with a box
// change: rot sent back as read shows (330) on a shape storing Angle
// with digits read does not show, with only the width changed, keeps
// the Angle cell byte for byte. 0.5235987756 is pi/6 to ten places
// (its box unplaced gives pi/6 in full); 0.52359 is 330.0005 degrees,
// which read shows as 330 but which 330 itself would not give back.
func TestSetTransformShownAngleKept(t *testing.T) {
	for _, angle := range []string{"0.5235987756", "0.52359"} {
		t.Run(angle, func(t *testing.T) {
			src := shownFixture(t, [2]string{"<Cell N='Angle' V='0'/>", "<Cell N='Angle' V='" + angle + "'/>"})
			box, rot, _, _ := shownRead(t, src, "pt")
			if rot != 330 {
				t.Fatalf("read rot = %v, want 330", rot)
			}
			box[2] = 144
			_, _, out := transformRun(t, src, &ObjectSetSpec{At: "page0/s1", Box: box, Rot: &rot}, nil, "pt")
			if got := shownCell(t, out, "Angle"); got != angle {
				t.Errorf("Angle = %s, want the input's %s", got, angle)
			}
			if got := shownCell(t, out, "Width"); got != "2" {
				t.Errorf("Width = %s, want 2", got)
			}
		})
	}
}

// TestSetTransformShownLastDigit checks the D12 row of a value that
// differs from read's in its last shown digit: x one hundredth of a
// point more in points, and half a ten-thousandth of an inch more in
// inches (read shows inches in full; 0.0036 points, which two
// decimals of points would hide), is written, and PinX moves by
// exactly that from the stored 1.23456789.
func TestSetTransformShownLastDigit(t *testing.T) {
	for _, tc := range []struct {
		units string
		step  float64
		inch  float64
	}{
		{"pt", 0.01, 0.01 / 72},
		{"in", 0.00005, 0.00005},
	} {
		t.Run(tc.units, func(t *testing.T) {
			src := shownFixture(t)
			box, _, _, _ := shownRead(t, src, tc.units)
			box[0] += tc.step
			changed, _, out := transformRun(t, src, &ObjectSetSpec{At: "page0/s1", Box: box}, nil, tc.units)
			if len(changed) != 1 {
				t.Fatalf("changed = %v, want [page0/s1]", changed)
			}
			pinX, err := strconv.ParseFloat(shownCell(t, out, "PinX"), 64)
			if err != nil {
				t.Fatal(err)
			}
			want := 1.23456789 + tc.inch
			if tc.units == "pt" {
				// x is the shown 52.89 plus a hundredth: the shown
				// digits are the new value.
				want = (52.89+0.01)/72 + 0.5
			}
			if math.Abs(pinX-want) > 1e-9 {
				t.Errorf("PinX = %v, want %v", pinX, want)
			}
			for _, name := range []string{"PinY", "Width", "Height"} {
				if got, w := shownCell(t, out, name), shownCell(t, src, name); got != w {
					t.Errorf("%s = %s, want the input's %s", name, got, w)
				}
			}
		})
	}
}

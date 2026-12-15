package ops_test

import (
	"encoding/json"
	"errors"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// scaleAxesChild is a child of scaleAxesGroup as group.create writes
// one: ID id, its pin at k of the group's width (stored as pinX), half
// the group wide and its full height (stored as height), with
// LocPinX's formula locX.
func scaleAxesChild(id, k, pinX, height, locX string) string {
	return `<Shape ID='` + id + `' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'>` +
		`<Cell N='PinX' V='` + pinX + `' F='Sheet.3!Width*` + k + `'/>` +
		`<Cell N='PinY' V='0.500000000000005' F='Sheet.3!Height*0.5'/>` +
		`<Cell N='Width' V='1' F='Sheet.3!Width*0.5'/>` +
		`<Cell N='Height' V='` + height + `' F='Sheet.3!Height*1'/>` +
		`<Cell N='LocPinX' V='0.5' F='` + locX + `'/>` +
		`<Cell N='LocPinY' V='0.5' F='Height*0.5'/>` +
		`<Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/>` +
		`<Section N='Geometry' IX='0'><Row T='RelMoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>` +
		`<Row T='RelLineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row></Section></Shape>`
}

// scaleAxesGroup is fixture V1 with a group page0/s3 beside its
// rectangle, in the form group.create writes: two children, page0/s4
// and page0/s5, whose PinX, PinY, Width and Height are bound to the
// group's size by Visio's Sheet.3!Width*k and Sheet.3!Height*k. The
// group's stored Height, 1.00000000000001, has more digits than the
// children's Height 1 (read shows 72 for both), while their PinY is
// the group's half height to the digit, as in the kit's group. Its box is
// [216, 396, 144, 72]; page0/s4's is [216, 396, 72, 72] and
// page0/s5's [288, 396, 72, 72]. A third child, page0/s6, sits at
// the group's left edge (PinX Sheet.3!Width*0, stored with digits read
// does not show, 0.0000000000001) and stores a Height its formula does
// not give (1.25, not the group's 1.00000000000001). locX is
// page0/s4's LocPinX formula.
func scaleAxesGroup(t *testing.T, locX string) string {
	t.Helper()
	group := `<Shape ID='3' Type='Group' LineStyle='3' FillStyle='3' TextStyle='3'>` +
		`<Cell N='PinX' V='4'/><Cell N='PinY' V='5'/><Cell N='Width' V='2'/><Cell N='Height' V='1.00000000000001'/>` +
		`<Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='0.500000000000005' F='Height*0.5'/>` +
		`<Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Shapes>` +
		scaleAxesChild("4", "0.25", "0.5", "1", locX) + scaleAxesChild("5", "0.75", "1.5", "1", "Width*0.5") +
		scaleAxesChild("6", "0", "0.0000000000001", "1.25", "Width*0.5") + `</Shapes></Shape>`
	return vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"</Shape></Shapes>", "</Shape>" + group + "</Shapes>"},
	})
}

// axisCells returns the cells of the shape at addr in the drawing at
// path whose names are given, as stored, in document order.
func axisCells(t *testing.T, path, addr string, names ...string) string {
	t.Helper()
	xml := shapeXML(t, path, addr)
	var b strings.Builder
	for _, n := range names {
		b.WriteString(regexp.MustCompile(`<Cell N='` + n + `'[^>]*/>`).FindString(xml))
	}
	return b.String()
}

// boxNear reports whether object id of path reads box want within
// 0.011 in each component, and the box read shows.
func boxNear(t *testing.T, path, id string, want [4]float64) (bool, []float64) {
	t.Helper()
	var got []float64
	if err := json.Unmarshal(readObj(t, path, id)["box"], &got); err != nil || len(got) != 4 {
		t.Fatalf("%s box %s: %v", id, readObj(t, path, id)["box"], err)
	}
	for i := range want {
		if math.Abs(got[i]-want[i]) > 0.011 {
			return false, got
		}
	}
	return true, got
}

// TestGroupResizeAxes holds ruling C-batch3-5 for the children of a
// group object.set resizes: an axis whose group component D12 leaves
// unwritten writes no child cell of that axis (a width-only resize
// leaves every child's Height, PinY and LocPinY byte for byte, and a
// height-only one every child's Width, PinX and LocPinX), even where
// the group's stored size has more digits than the children's or a
// child stores a value its formula does not give; a child cell is
// written only when its new value differs from the stored one in
// read's form; the
// changed axis scales the children about the group's left or top edge,
// their dependents recomputed (TestMultiPathHatch is the kit's case).
func TestGroupResizeAxes(t *testing.T) {
	xCells := []string{"PinX", "Width", "LocPinX"}
	yCells := []string{"PinY", "Height", "LocPinY"}
	for _, tc := range []struct {
		name   string
		box    string
		kept   []string
		s4, s5 [4]float64
	}{
		{"width only", "[216,396,288,72]", yCells, [4]float64{216, 396, 144, 72}, [4]float64{360, 396, 144, 72}},
		{"height only", "[216,396,144,144]", xCells, [4]float64{216, 396, 72, 144}, [4]float64{288, 396, 72, 144}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			in := scaleAxesGroup(t, "Width*0.5")
			out, _ := refusalOut(t, in, `{"ops":[{"op":"object.set","at":"page0/s3","box":`+tc.box+`}]}`)
			for _, child := range []string{"page0/s4", "page0/s5", "page0/s6"} {
				if before, after := axisCells(t, in, child, tc.kept...), axisCells(t, out, child, tc.kept...); before != after {
					t.Errorf("%s cells of the unchanged axis\n%s\nwant as before\n%s", child, after, before)
				}
			}
			// page0/s6's PinX is 0 before and after: equal in read's
			// form, so not written whatever its stored digits.
			if before, after := axisCells(t, in, "page0/s6", "PinX"), axisCells(t, out, "page0/s6", "PinX"); before != after {
				t.Errorf("page0/s6 PinX %s, want as before %s", after, before)
			}
			for id, want := range map[string][4]float64{"page0/s4": tc.s4, "page0/s5": tc.s5} {
				if ok, got := boxNear(t, out, id, want); !ok {
					t.Errorf("%s box %v, want %v", id, got, want)
				}
			}
		})
	}
}

// TestGroupResizeKitGroupKeepsY: the width-only resize of a group
// group.create made, whose stored Height (1.9444444444444438) differs
// from its children's (1.9444444444444444) only in digits read does
// not show, writes no child's Height, PinY or LocPinY (ruling
// C-batch3-5).
func TestGroupResizeKitGroupKeepsY(t *testing.T) {
	in, _ := refusalOut(t, vsdxtest.Blank(t), `{"ops":[
		{"op":"object.add","at":"page0","geom":"rect","box":[100,100,120,140],"as":"a"},
		{"op":"object.add","at":"page0","geom":"rect","box":[220,100,120,140],"as":"b"},
		{"op":"group.create","at":["$a","$b"],"as":"g"}]}`)
	out, _ := refusalOut(t, in, `{"ops":[{"op":"object.set","at":"page0/s3","box":[100,100,480,140]}]}`)
	for _, child := range []string{"page0/s1", "page0/s2"} {
		if before, after := axisCells(t, in, child, "PinY", "Height", "LocPinY"), axisCells(t, out, child, "PinY", "Height", "LocPinY"); before != after {
			t.Errorf("%s y cells\n%s\nwant as before\n%s", child, after, before)
		}
	}
	for id, want := range map[string][4]float64{"page0/s1": {100, 100, 240, 140}, "page0/s2": {340, 100, 240, 140}} {
		if ok, got := boxNear(t, out, id, want); !ok {
			t.Errorf("%s box %v, want %v", id, got, want)
		}
	}
}

// TestGroupResizeChildUnevaluable: a child whose cell on the changed
// axis is bound to a formula outside the evaluator's list
// (LocPinX MAX(Width*0.5,0), a dependent of the scaled Width) refuses
// the resize as D12 refuses a formula-bound cell it must write:
// operation_failed at ops[0].box naming the child and the cell,
// nothing written; never some of the axis's cells written and the
// rest left stale (ruling C-batch3-5). A resize of the other axis
// does not touch that cell and applies.
func TestGroupResizeChildUnevaluable(t *testing.T) {
	in := scaleAxesGroup(t, "MAX(Width*0.5,0)")
	out := filepath.Join(t.TempDir(), "out.vsdx")
	_, err := apply.Run(in, parsePlan(t, `{"ops":[{"op":"object.set","at":"page0/s3","box":[216,396,288,72]}]}`), apply.Options{Out: out})
	var ce *cli.Error
	if !errors.As(err, &ce) || ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0].box" ||
		ce.Message != "page0/s4 LocPinX is bound to a formula vsdx does not evaluate" || ce.Detail != "LocPinX F=MAX(Width*0.5,0)" {
		t.Errorf("width resize: %v, want operation_failed at ops[0].box naming page0/s4 LocPinX", err)
	}
	if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) {
		t.Error("a refused resize wrote its out file")
	}
	got, _ := refusalOut(t, in, `{"ops":[{"op":"object.set","at":"page0/s3","box":[216,396,144,144]}]}`)
	if ok, box := boxNear(t, got, "page0/s4", [4]float64{216, 396, 72, 144}); !ok {
		t.Errorf("height resize: page0/s4 box %v, want [216 396 72 144]", box)
	}
}

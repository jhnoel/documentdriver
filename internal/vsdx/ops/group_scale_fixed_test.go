package ops_test

import (
	"path/filepath"
	"regexp"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// flatChildGroup is fixture V1 with a group page0/s3 (box [216, 396,
// 144, 72]) whose one child page0/s4 is a flat line as Lucidchart
// writes one (github260.vsdx page0/s61): its Height bound to the
// group's by Sheet.3!Height*0.0, so 0 at any group height, and its
// Geometry Y cells Height*0.0 caching a stale 0.0001, which read shows
// as 0.01 pt where the formula gives 0. Like s61 it stores no FlipX or
// FlipY and its ends in an XForm1D element, so read shows it no box
// and SettleCells cannot see its place come back (placeBack): a cell
// the plan rewrote is only given back when it reads as the input's.
func flatChildGroup(t *testing.T) string {
	t.Helper()
	group := `<Shape ID='3' Type='Group' LineStyle='3' FillStyle='3' TextStyle='3'>` +
		`<Cell N='PinX' V='4'/><Cell N='PinY' V='5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/>` +
		`<Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='0.5' F='Height*0.5'/>` +
		`<Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Shapes>` +
		`<Shape ID='4' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'>` +
		`<Cell N='PinX' V='1' F='Sheet.3!Width*0.5'/>` +
		`<Cell N='PinY' V='0.5' F='Sheet.3!Height*0.5'/>` +
		`<Cell N='Width' V='2' F='Sheet.3!Width*1'/>` +
		`<Cell N='Height' V='0' F='Sheet.3!Height*0.0'/>` +
		`<Cell N='LocPinX' V='1' F='Width*0.5'/>` +
		`<Cell N='LocPinY' V='0' F='Height*0.0'/>` +
		`<Cell N='Angle' V='-0'/>` +
		`<XForm1D><Cell N='BeginX' V='0' F='Sheet.3!Width*0'/><Cell N='BeginY' V='0.5' F='Sheet.3!Height*0.5'/>` +
		`<Cell N='EndX' V='2' F='Sheet.3!Width*1'/><Cell N='EndY' V='0.5' F='Sheet.3!Height*0.5'/></XForm1D>` +
		`<Cell N='ObjType' V='2'/>` +
		`<Section N='Geometry' IX='0'>` +
		`<Row T='MoveTo' IX='1'><Cell N='X' V='0' F='Width*0'/><Cell N='Y' V='0.0001' F='Height*0.0'/></Row>` +
		`<Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width*1'/><Cell N='Y' V='0.0001' F='Height*0.0'/></Row>` +
		`</Section></Shape></Shapes></Shape>`
	return vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"</Shape></Shapes>", "</Shape>" + group + "</Shapes>"},
	})
}

// TestGroupResizeFixedChildCells: a group resize recomputes a child's
// dependents only from the child cells it wrote. A bound cell whose
// value the resize leaves as read shows it (a flat child's Height,
// Sheet.3!Height*0.0) is taken as given, so a Geometry Y that depends
// only on it keeps its input bytes, stale cached value included, while
// the X cells of the written Width are recomputed. A box sent out and
// back then writes nothing (R2), as on github260.vsdx page0/s58.
func TestGroupResizeFixedChildCells(t *testing.T) {
	in := flatChildGroup(t)
	out, _ := refusalOut(t, in, `{"ops":[{"op":"object.set","at":"page0/s3","box":[226,406,288,144]}]}`)
	const ys = `<Cell N='Y' V='0.0001' F='Height*0.0'/>`
	for _, row := range []string{"MoveTo", "LineTo"} {
		cells := axisRow(t, out, "page0/s4", row)
		if want := axisRow(t, in, "page0/s4", row); cells[1] != want[1] || cells[1] != ys {
			t.Errorf("%s Y %s, want as before %s", row, cells[1], ys)
		}
	}
	if got, want := axisRow(t, out, "page0/s4", "LineTo")[0], `<Cell N='X' V='4' F='Width*1'/>`; got != want {
		t.Errorf("LineTo X %s, want %s (recomputed from the written Width)", got, want)
	}
	back := filepath.Join(t.TempDir(), "back.vsdx")
	res, err := apply.Run(in, parsePlan(t, `{"ops":[
		{"op":"object.set","at":"page0/s3","box":[226,406,288,144]},
		{"op":"object.set","at":"page0/s3","box":[216,396,144,72]}]}`), apply.Options{Out: back})
	if err != nil {
		t.Fatalf("out and back: %v", err)
	}
	if len(res.Parts) != 0 {
		t.Errorf("a box sent out and back wrote %v, want nothing", res.Parts)
	}
}

// axisRow returns the X and Y cells, as stored, of the Geometry row of
// type typ of the shape at addr in the drawing at path.
func axisRow(t *testing.T, path, addr, typ string) [2]string {
	t.Helper()
	row := regexp.MustCompile(`<Row T='` + typ + `'[^>]*>.*?</Row>`).FindString(shapeXML(t, path, addr))
	cell := func(n string) string { return regexp.MustCompile(`<Cell N='` + n + `'[^>]*/>`).FindString(row) }
	return [2]string{cell("X"), cell("Y")}
}

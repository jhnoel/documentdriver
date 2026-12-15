package ops_test

import (
	"encoding/json"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// memberCellF returns the formula of cell name on shape id of page0
// in the drawing at path, and whether the cell is stored.
func memberCellF(t *testing.T, path string, id uint32, name string) (string, bool) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	n := textSetShapeNode(t, data, id)
	if n == nil {
		t.Fatalf("no shape %d", id)
	}
	for c := range n.ElementsSeq() {
		if c.Local() != "Cell" {
			continue
		}
		if v, _ := c.Attr("N"); v == name {
			f, _ := c.Attr("F")
			return f, true
		}
	}
	return "", false
}

// shownBox returns the box read shows for object id of page0 in the
// drawing at path.
func shownBox(t *testing.T, path, id string) []float64 {
	t.Helper()
	var box []float64
	if err := json.Unmarshal(readObj(t, path, id)["box"], &box); err != nil {
		t.Fatalf("%s box: %v", id, err)
	}
	return box
}

// boxString formats a box as read shows it.
func boxString(b []float64) string {
	parts := make([]string, len(b))
	for i, v := range b {
		parts[i] = geom.FormatNum(v)
	}
	return "[" + strings.Join(parts, ",") + "]"
}

// TestGroupMemberMove checks hunt2 finding 5: a member of a group whose
// PinX, PinY, Width and Height are bound to the group's size
// (Sheet.<group>!Width*k, as group.create and Visio's Group command
// write them) can be moved, given a box and duplicated with an offset.
// The cells written get the new value with the formula replaced by it
// (a cell written with the value it had keeps its input bytes, ruling
// D8), the cells not written keep their formulas, and read shows the member
// moved by exactly dx, dy on the page. The hatched box's group is s6
// and h1 (s2) is [100, 100, 60, 60].
func TestGroupMemberMove(t *testing.T) {
	src, _ := refusalOut(t, vsdxtest.Blank(t), hatchedBoxPlan)

	moved, changed := refusalOut(t, src, `{"ops":[{"op":"object.move","at":"page0/s2","dx":5,"dy":20}]}`)
	if len(changed) != 1 {
		t.Errorf("move changed = %v, want the member", changed)
	}
	if got := objString(t, moved, "page0/s2", "box"); got != `[105,120,60,60]` {
		t.Errorf("moved member box = %s, want [105,120,60,60]", got)
	}
	for _, c := range []string{"PinX", "PinY"} {
		if f, ok := memberCellF(t, moved, 2, c); !ok || f != "" {
			t.Errorf("moved member %s F = %q (stored %v), want the value with no formula", c, f, ok)
		}
	}
	if f, _ := memberCellF(t, moved, 2, "Width"); f != "Sheet.6!Width*0.3" {
		t.Errorf("moved member Width F = %q, want the group formula kept", f)
	}
	if got := objString(t, moved, "page0/s1", "box"); got != `[100,100,200,120]` {
		t.Errorf("untargeted member s1 box = %s", got)
	}
	if got := objString(t, moved, "page0/s6", "box"); got != `[100,100,200,120]` {
		t.Errorf("group box = %s, want unchanged", got)
	}

	sized, _ := refusalOut(t, src, `{"ops":[{"op":"object.set","at":"page0/s2","box":[110,110,50,40]}]}`)
	if got := objString(t, sized, "page0/s2", "box"); got != `[110,110,50,40]` {
		t.Errorf("member box after object.set = %s, want [110,110,50,40]", got)
	}
	for _, c := range []string{"PinX", "Width", "Height"} {
		if f, _ := memberCellF(t, sized, 2, c); f != "" {
			t.Errorf("member %s F after box = %q, want no formula", c, f)
		}
	}
	// The box keeps the member's centre at y 130, so PinY is written
	// with the input's value: it gets the input's bytes back, its
	// group formula included (ruling D8; the group is unchanged).
	if f, _ := memberCellF(t, sized, 2, "PinY"); f != "Sheet.6!Height*0.75" {
		t.Errorf("member PinY F after box = %q, want the input's Sheet.6!Height*0.75 (value unchanged)", f)
	}

	dup, dupChanged := refusalOut(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s2","dx":10,"dy":-5,"as":"c"}]}`)
	if len(dupChanged) != 1 {
		t.Fatalf("duplicate changed = %v", dupChanged)
	}
	var copyEntry struct {
		ID  string    `json:"id"`
		Box []float64 `json:"box"`
	}
	if err := json.Unmarshal([]byte(dupChanged[0]), &copyEntry); err != nil {
		t.Fatal(err)
	}
	if got := boxString(copyEntry.Box); got != `[110,95,60,60]` {
		t.Errorf("copy box = %s, want [110,95,60,60]", got)
	}
	if got := objString(t, dup, copyEntry.ID, "parent"); got != `"page0/s6"` {
		t.Errorf("copy parent = %s, want the group", got)
	}
	if got := objString(t, dup, "page0/s2", "box"); got != `[100,100,60,60]` {
		t.Errorf("original box after duplicate = %s", got)
	}
}

// TestGroupMemberMoveSequenced checks §3's sequencing for finding 5:
// group.create and a move of one of its members in one plan equal the
// two plans one after the other, and the member reads back moved.
func TestGroupMemberMoveSequenced(t *testing.T) {
	const add = `{"op":"object.add","at":"page0","geom":"rect","box":[72,72,100,50],"as":"x"},` +
		`{"op":"object.add","at":"page0","geom":"ellipse","box":[300,72,80,80],"as":"y"},` +
		`{"op":"group.create","at":["$x","$y"],"name":"G"}`
	const move = `{"op":"object.move","at":"$x","dx":0,"dy":20}`
	one, _ := refusalOut(t, vsdxtest.Blank(t), `{"ops":[`+add+`,`+move+`]}`)
	if got := objString(t, one, "page0/s1", "box"); got != `[72,92,100,50]` {
		t.Errorf("member box = %s, want [72,92,100,50]", got)
	}
	first, _ := refusalOut(t, vsdxtest.Blank(t), `{"ops":[`+add+`]}`)
	two, _ := refusalOut(t, first, `{"ops":[{"op":"object.move","at":"page0/s1","dx":0,"dy":20}]}`)
	if pa, pb := pagePart(t, one), pagePart(t, two); pa != pb {
		t.Errorf("one plan and two plans differ:\n%s\n%s", pa, pb)
	}
}

// TestGroupMemberMoveTransformedGroup checks the round trip of a
// member move inside a rotated and flipped group: the member's pin is
// stored in the group's coordinates, and a move by dx, dy on the page
// shows the member's box moved by dx, dy.
func TestGroupMemberMoveTransformedGroup(t *testing.T) {
	src, _ := refusalOut(t, vsdxtest.Blank(t), hatchedBoxPlan)
	for _, tc := range []struct{ name, set string }{
		{"rotated", `"rot":30`},
		{"flipped", `"flip_h":true`},
		{"rotated-flipped", `"rot":115,"flip_v":true`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			g, _ := refusalOut(t, src, `{"ops":[{"op":"object.set","at":"page0/s6",`+tc.set+`}]}`)
			for _, id := range []string{"page0/s1", "page0/s2", "page0/s5"} {
				before := shownBox(t, g, id)
				out, _ := refusalOut(t, g, `{"ops":[{"op":"object.move","at":"`+id+`","dx":5,"dy":-7}]}`)
				after := shownBox(t, out, id)
				want := []float64{before[0] + 5, before[1] - 7, before[2], before[3]}
				if !closeShown(boxString(after), boxString(want)) {
					t.Errorf("%s: box %v after the move, want %v", id, after, want)
				}
				if a, b := string(readObj(t, g, id)["rot"]), string(readObj(t, out, id)["rot"]); a != b {
					t.Errorf("%s: rot %s became %s", id, a, b)
				}
			}
		})
	}
}

// TestGroupMemberOtherFormulaRefused checks that a member cell bound
// to any other formula is still refused under the Formulas rule: a
// Width*k naming a sheet other than the member's own group says so
// (vsdx evaluates the form, not that binding), and any other formula
// keeps the formula refusal form.
func TestGroupMemberOtherFormulaRefused(t *testing.T) {
	src, _ := refusalOut(t, vsdxtest.Blank(t), hatchedBoxPlan)
	data, err := os.ReadFile(src)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(pageXML(t, data), "Sheet.6!Width*0.15") {
		t.Fatal("fixture: h1's PinX is not Sheet.6!Width*0.15")
	}
	bad := patchedDrawing(t, src, "member", func(page string) string {
		return strings.Replace(page, "Sheet.6!Width*0.15", "Sheet.1!Width*0.075", 1)
	})
	expectRefusal(t, bad, `{"ops":[{"op":"object.move","at":"page0/s2","dx":5}]}`, "at", "page0/s2 PinX is bound to a group's size by a formula that names Sheet.1, not the member's own group")
	other := patchedDrawing(t, src, "member-other", func(page string) string {
		return strings.Replace(page, "Sheet.6!Width*0.15", "Sheet.6!Width*0.15+1", 1)
	})
	expectRefusal(t, other, `{"ops":[{"op":"object.move","at":"page0/s2","dx":5}]}`, "at", "page0/s2 PinX is bound to a formula vsdx does not evaluate")
}

// TestGroupMemberConnector checks finding 5 for a 1-D member: a
// connector grouped by group.create has its ends bound to the group's
// size, and object.move and object.set from move them, the written
// ends losing their formulas.
func TestGroupMemberConnector(t *testing.T) {
	src, _ := refusalOut(t, vsdxtest.Blank(t), `{"ops":[`+
		`{"op":"object.add","at":"page0","geom":"rect","box":[72,72,100,50],"as":"x"},`+
		`{"op":"object.add","at":"page0","kind":"connector","from":[200,100],"to":[300,200],"as":"c"},`+
		`{"op":"group.create","at":["$x","$c"],"name":"G"}]}`)
	if f, _ := memberCellF(t, src, 2, "BeginX"); !strings.HasPrefix(f, "Sheet.3!Width*") {
		t.Fatalf("fixture: connector BeginX F = %q, want the group formula", f)
	}
	moved, _ := refusalOut(t, src, `{"ops":[{"op":"object.move","at":"page0/s2","dx":5,"dy":5}]}`)
	if got := objString(t, moved, "page0/s2", "from") + objString(t, moved, "page0/s2", "to"); got != `[205,105][305,205]` {
		t.Errorf("moved connector ends = %s, want [205,105][305,205]", got)
	}
	for _, c := range []string{"BeginX", "BeginY", "EndX", "EndY"} {
		if f, _ := memberCellF(t, moved, 2, c); f != "" {
			t.Errorf("moved connector %s F = %q, want no formula", c, f)
		}
	}
	set, _ := refusalOut(t, src, `{"ops":[{"op":"object.set","at":"page0/s2","from":[210,90]}]}`)
	if got := objString(t, set, "page0/s2", "from") + objString(t, set, "page0/s2", "to"); got != `[210,90][300,200]` {
		t.Errorf("connector ends after from = %s, want [210,90][300,200]", got)
	}
	if f, _ := memberCellF(t, set, 2, "EndX"); !strings.HasPrefix(f, "Sheet.3!Width*") {
		t.Errorf("untouched EndX F = %q, want the group formula kept", f)
	}
}

// TestGroupMemberInheritedFormulaRefused checks, on a Visio drawing,
// a member of a master instance's group whose PinX inherits the
// master's Sheet.51!Width*k (apache-poi 60973.vsdx page4/s538): the
// move is refused saying the formula is inherited, not that vsdx
// cannot evaluate the form, and a member of a group of the corpus
// that stores the form itself (dave-howard-vsdx test2.vsdx page0/s1,
// the hunt's case) moves.
func TestGroupMemberInheritedFormulaRefused(t *testing.T) {
	f := corpusFile(t, "apache-poi/test-data/diagram/60973.vsdx")
	expectRefusal(t, f, `{"ops":[{"op":"object.move","at":"page4/s538","dx":5}]}`, "at", "page4/s538 PinX is bound to a group's size by a formula that is inherited from its master")
	g := corpusFile(t, "dave-howard-vsdx/tests/test2.vsdx")
	before := shownBox(t, g, "page0/s1")
	out, _ := refusalOut(t, g, `{"ops":[{"op":"object.move","at":"page0/s1","dx":5}]}`)
	after := shownBox(t, out, "page0/s1")
	if want := []float64{before[0] + 5, before[1], before[2], before[3]}; !closeShown(boxString(after), boxString(want)) {
		t.Errorf("test2 s1 box %v after the move, want %v", after, want)
	}
}

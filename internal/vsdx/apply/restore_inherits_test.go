package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
)

// restoreMaster patches the Process master of v2-master (master1.xml)
// to store a text block cell, so read shows its text_block (valign
// top, margins 0 from the style, background #FFFF00), each inherited
// by the instance page0/s1.
var restoreMaster = map[string][2]string{"visio/masters/master1.xml": {
	"<Cell N='FillForegnd' V='#FFFFFF'/>",
	"<Cell N='FillForegnd' V='#FFFFFF'/><Cell N='VerticalAlign' V='0'/><Cell N='TextBkgnd' V='#FFFF00'/>",
}}

// restoreMasterNoBg is restoreMaster with the master's text background
// none (TextBkgnd 0).
var restoreMasterNoBg = map[string][2]string{"visio/masters/master1.xml": {
	"<Cell N='FillForegnd' V='#FFFFFF'/>",
	"<Cell N='FillForegnd' V='#FFFFFF'/><Cell N='VerticalAlign' V='0'/><Cell N='TextBkgnd' V='0'/>",
}}

// restoreS1 is the instance page0/s1 of v2-master as stored: it
// stores only its pin, so every style and geometry cell is inherited
// from its master and the style chain.
const restoreS1 = "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/></Shape>"

// restoreNoneOpen is why a fill or line set and then sent back as
// "none" is not a byte no-op: "none" writes only the pattern (removed
// when it is the inherited one) and keeps the colour, weight or
// pattern cells the earlier op made, as a later op that shows the
// fill or line again without them keeps their value (an owner
// decision whether "none" should drop them, as shadow "none" does).
const restoreNoneOpen = "fill or line none keeps the colour and weight cells the plan made (open question)"

// restoreRows are the set-then-restore pairs (and single identity
// sends) of the vsdx-restore-inherits sweep, one row per object.set
// field that writes style, text block or transform cells: the shape
// stores none of the cells, so the value read showed is inherited,
// and sending it back after a different value writes nothing.
var restoreRows = []madeDeletedRow{
	{name: "fill solid", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#123456"}},
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#FFFFFF"}}]}`},
	{name: "fill pattern then solid", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":{"pattern":"grid","hex":"#123456","bg":"#00FF00"}},
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#FFFFFF"}}]}`},
	{name: "fill clear pattern then solid", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":{"pattern":"dots"}},
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#FFFFFF"}}]}`},
	{name: "fill none then solid", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":"none"},
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#FFFFFF"}}]}`},
	{name: "fill solid then none", fixture: "v3-styles", page: "page0", open: restoreNoneOpen, plan: `{"ops":[
 {"op":"object.set","at":"page0/s4","fill":{"hex":"#123456"}},
 {"op":"object.set","at":"page0/s4","fill":"none"}]}`},
	{name: "fill pattern then none", fixture: "v3-styles", page: "page0", open: restoreNoneOpen, plan: `{"ops":[
 {"op":"object.set","at":"page0/s4","fill":{"pattern":"grid","hex":"#123456","bg":"#00FF00"}},
 {"op":"object.set","at":"page0/s4","fill":"none"}]}`},
	{name: "line w", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":{"w":3}},
 {"op":"object.set","at":"page0/s1","line":{"w":0.75}}]}`},
	{name: "line color", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":{"color":"#123456"}},
 {"op":"object.set","at":"page0/s1","line":{"color":{"hex":"#7F7F7F"}}}]}`},
	{name: "line dash", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":{"dash":"3"}},
 {"op":"object.set","at":"page0/s1","line":{"dash":"1"}}]}`},
	{name: "line none then shown", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":"none"},
 {"op":"object.set","at":"page0/s1","line":{"w":0.75,"color":{"hex":"#7F7F7F"},"dash":"1"}}]}`},
	{name: "line shown then none", fixture: "v3-styles", page: "page0", open: restoreNoneOpen, plan: `{"ops":[
 {"op":"object.set","at":"page0/s4","line":{"w":2,"color":"#123456"}},
 {"op":"object.set","at":"page0/s4","line":"none"}]}`},
	{name: "shadow then none", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","shadow":{"color":"#123456","transparency":50,"offset":[2,2]}},
 {"op":"object.set","at":"page0/s1","shadow":"none"}]}`},
	{name: "text_block valign", fixture: "v2-master", patch: restoreMaster, plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","text_block":{"valign":"bottom"}},
 {"op":"object.set","at":"page0/s1","text_block":{"valign":"top"}}]}`},
	{name: "text_block margins", fixture: "v2-master", patch: restoreMaster, plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","text_block":{"margins":[5,6,7,8]}},
 {"op":"object.set","at":"page0/s1","text_block":{"margins":0}}]}`},
	{name: "text_block background", fixture: "v2-master", patch: restoreMaster, plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","text_block":{"background":{"hex":"#123456","transparency":40}}},
 {"op":"object.set","at":"page0/s1","text_block":{"background":"#FFFF00"}}]}`},
	{name: "text_block background none", fixture: "v2-master", patch: restoreMasterNoBg, plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","text_block":{"background":{"hex":"#123456","transparency":40}}},
 {"op":"object.set","at":"page0/s1","text_block":{"background":"none"}}]}`},
	{name: "rot", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","rot":30},
 {"op":"object.set","at":"page0/s1","rot":0}]}`},
	{name: "flip_h", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","flip_h":true},
 {"op":"object.set","at":"page0/s1","flip_h":false}]}`},
	{name: "flip_v", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","flip_v":true},
 {"op":"object.set","at":"page0/s1","flip_v":false}]}`},
	{name: "identity fill, line, text_block", fixture: "v2-master", patch: restoreMaster, plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#FFFFFF"},"line":{"w":0.75,"color":{"hex":"#7F7F7F"},"dash":"1"},
  "text_block":{"valign":"top","margins":0,"background":"#FFFF00"},"rot":0,"flip_h":false,"flip_v":false}]}`},
}

// TestRestoreInheritedIsNoOp applies each pair of restoreRows and
// checks the contract's no-op (checkMadeDeleted): a value set and then
// sent back as read showed it, when the shape inherits it, leaves the
// input's bytes.
func TestRestoreInheritedIsNoOp(t *testing.T) {
	for _, row := range restoreRows {
		t.Run(row.name, func(t *testing.T) { checkMadeDeleted(t, row) })
	}
}

// restoreGuardRow is a set-then-restore pair on a shape that stores
// the cell itself: the restore writes it as before (the plan's value
// in vsdx's form), so the stored cell is kept, never removed. want
// are substrings the output's member must hold, absent ones it must
// not.
type restoreGuardRow struct {
	name, fixture, plan, member string
	patch                       map[string][2]string
	want, absent                []string
}

// restoreGuardRows are the guard rows of restoreRows: one per field
// family, on a shape that stores the cell.
var restoreGuardRows = []restoreGuardRow{
	{name: "fill stored foreground", fixture: "v1-minimal", member: "visio/pages/page1.xml", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#123456"}},
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#4472C4"}}]}`,
		want: []string{"<Cell N='FillForegnd' V='#4472C4'/>"}, absent: []string{"FillPattern"}},
	{name: "fill stored index", fixture: "v2-master", member: "visio/pages/page1.xml", plan: `{"ops":[
 {"op":"object.set","at":"page0/s2","fill":{"hex":"#123456"}},
 {"op":"object.set","at":"page0/s2","fill":{"hex":"#FF0000"}}]}`,
		want: []string{"<Cell N='FillForegnd' V='#FF0000'/>"}},
	{name: "line stored weight", fixture: "v2-master", member: "visio/pages/page1.xml",
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='LineWeight' V='0.0104'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":{"w":3}},
 {"op":"object.set","at":"page0/s1","line":{"w":0.75}}]}`,
		want: []string{"<Cell N='LineWeight' V='0.010416666666666666'/>"}},
	{name: "line stored pattern", fixture: "v2-master", member: "visio/pages/page1.xml",
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='LinePattern' V='1'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":"none"},
 {"op":"object.set","at":"page0/s1","line":{"dash":"1"}}]}`,
		want: []string{"<Cell N='LinePattern' V='1'/>"}},
	{name: "shadow stored pattern", fixture: "v2-master", member: "visio/pages/page1.xml",
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='ShdwPattern' V='0'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","shadow":{"color":"#123456","transparency":50,"offset":[2,2]}},
 {"op":"object.set","at":"page0/s1","shadow":"none"}]}`,
		want: []string{"<Cell N='ShdwPattern' V='0'/>"}, absent: []string{"ShdwForegnd", "ShapeShdwType"}},
	{name: "text_block stored valign and margin", fixture: "v2-master", member: "visio/pages/page1.xml",
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='VerticalAlign' V='0'/><Cell N='LeftMargin' V='0.0'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","text_block":{"valign":"bottom","margins":4}},
 {"op":"object.set","at":"page0/s1","text_block":{"valign":"top","margins":0}}]}`,
		want: []string{"<Cell N='VerticalAlign' V='0'/>", "<Cell N='LeftMargin' V='0' U='PT'/>"}, absent: []string{"TopMargin"}},
	{name: "rot stored angle", fixture: "v1-minimal", member: "visio/pages/page1.xml", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","rot":30},
 {"op":"object.set","at":"page0/s1","rot":0}]}`,
		want: []string{"<Cell N='Angle' V='0'/>"}},
}

// TestRestoreStoredCellKept applies each pair of restoreGuardRows and
// checks that the cell the input stored is still stored, with the
// restored value.
func TestRestoreStoredCellKept(t *testing.T) {
	for _, row := range restoreGuardRows {
		t.Run(row.name, func(t *testing.T) {
			src := madeDeletedSource(t, madeDeletedRow{fixture: row.fixture, patch: row.patch})
			p, errs := ops.ParsePlan([]byte(row.plan))
			if len(errs) != 0 {
				t.Fatal(errs)
			}
			out := filepath.Join(t.TempDir(), "out.vsdx")
			if _, err := Run(src, p, Options{Out: out}); err != nil {
				t.Fatal(err)
			}
			if _, err := os.Stat(out); os.IsNotExist(err) {
				out = src // a no-op save writes nothing
			}
			body := string(partBytes(t, out, row.member))
			for _, w := range row.want {
				if !strings.Contains(body, w) {
					t.Errorf("%s lacks %s:\n%s", row.member, w, body)
				}
			}
			for _, a := range row.absent {
				if strings.Contains(body, a) {
					t.Errorf("%s holds %s:\n%s", row.member, a, body)
				}
			}
		})
	}
}

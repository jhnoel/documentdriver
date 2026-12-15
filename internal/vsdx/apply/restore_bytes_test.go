package apply

import (
	"encoding/json"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// restoreBytesRows are the rows of rulings D7, D8 and D9 that must be
// byte no-ops (R2): a value set and sent back as read showed it puts
// back the input's own bytes (D8), fill and line "none" take back the
// colour, weight and background the plan made (D7), and a rotation or
// flip set and restored makes no Geometry or Controls cell (D9).
var restoreBytesRows = []madeDeletedRow{
	{name: "D8 stored colour in lower case", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#0000FF"}},
 {"op":"object.set","at":"page0/s1","fill":{"hex":"#4472C4"}}]}`},
	{name: "D8 stored colour index", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s2","fill":{"hex":"#0000FF"}},
 {"op":"object.set","at":"page0/s2","fill":{"hex":"#FF0000"}}]}`},
	{name: "D8 F='Inh' kept", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s2","box":[252,117,144,54]},
 {"op":"object.set","at":"page0/s2","box":[252,117,72,54]}]}`},
	{name: "D8 17-digit PinX, rot", fixture: "v1-minimal",
		patch: map[string][2]string{"visio/pages/page1.xml": {"<Cell N='PinX' V='2'/>", "<Cell N='PinX' V='2.0000000000000004'/>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","rot":90},
 {"op":"object.set","at":"page0/s1","rot":0}]}`},
	{name: "D8 stored weight in another spelling", fixture: "v2-master",
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='LineWeight' V='0.0104'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":{"w":3}},
 {"op":"object.set","at":"page0/s1","line":{"w":0.75}}]}`},
	{name: "D8 stored margin in another spelling", fixture: "v2-master",
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='VerticalAlign' V='0'/><Cell N='LeftMargin' V='0.0'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","text_block":{"valign":"bottom","margins":4}},
 {"op":"object.set","at":"page0/s1","text_block":{"valign":"top","margins":0}}]}`},
	{name: "D7 fill inherited none", fixture: "v3-styles", plan: `{"ops":[
 {"op":"object.set","at":"page0/s4","fill":{"hex":"#FF0000"}},
 {"op":"object.set","at":"page0/s4","fill":"none"}]}`},
	{name: "D7 fill pattern then inherited none", fixture: "v3-styles", plan: `{"ops":[
 {"op":"object.set","at":"page0/s4","fill":{"pattern":"grid","hex":"#123456","bg":"#00FF00"}},
 {"op":"object.set","at":"page0/s4","fill":"none"}]}`},
	{name: "D7 line inherited none", fixture: "v3-styles", plan: `{"ops":[
 {"op":"object.set","at":"page0/s4","line":{"w":2,"color":"#FF0000"}},
 {"op":"object.set","at":"page0/s4","line":"none"}]}`},
	{name: "D7 line none then the input's line, its colour stored", fixture: "v2-master",
		// markInherits writes the whole line (the stored colour is not
		// the master's), so the weight it writes, the master's, goes.
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='LineColor' V='#ff0000'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":"none"},
 {"op":"object.set","at":"page0/s1","line":{"w":0.75,"color":"#FF0000","dash":"1"}}]}`},
	{name: "D9 rot on a master instance", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","rot":30},
 {"op":"object.set","at":"page0/s1","rot":0}]}`},
	{name: "D9 box on a master instance", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","box":[118,127,92,64]},
 {"op":"object.set","at":"page0/s1","box":[108,117,72,54]}]}`},
	{name: "A5 rot restored keeps the stored Angle digits", fixture: "v9-rotation", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","rot":0},
 {"op":"object.set","at":"page0/s1","rot":270}]}`},
	{name: "A5 rot set and restored skips the unchanged size a formula holds", fixture: "v1-minimal",
		// A rotation about the centre leaves PinX, PinY, Width and
		// Height as stored: setTransform skips a cell whose value it
		// would write unchanged, so the GUARD formulas (outside the
		// allow list) are not written and the rotation is not refused.
		patch: map[string][2]string{"visio/pages/page1.xml": {
			"<Cell N='Width' V='1'/><Cell N='Height' V='0.5'/>",
			"<Cell N='Width' V='1' F='GUARD(1)'/><Cell N='Height' V='0.5' F='GUARD(0.5)'/>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","rot":90},
 {"op":"object.set","at":"page0/s1","rot":0}]}`},
	{name: "A5 box restored brings back a group-bound formula", fixture: "v4-groups",
		patch: map[string][2]string{"visio/pages/page1.xml": {"<Shape ID='11' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='PinX' V='0.5'/>", "<Shape ID='11' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='PinX' V='0.5' F='Sheet.10!Width*0.25'/>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s11","box":[226,432,72,72]},
 {"op":"object.set","at":"page0/s11","box":[216,432,72,72]}]}`},
	{name: "A5 box sent back in read's rounding restores the place cells and their dependents", fixture: "v1-minimal",
		patch: map[string][2]string{"visio/pages/page1.xml": {
			"<Cell N='Width' V='1'/><Cell N='Height' V='0.5'/><Cell N='LocPinX' V='0.5' F='Width*0.5'/>",
			"<Cell N='Width' V='1.00007'/><Cell N='Height' V='0.5'/><Cell N='LocPinX' V='0.500035' F='Width*0.5'/>" +
				"<Section N='Connection'><Row IX='0'><Cell N='X' V='0.500035' F='Width*0.5'/><Cell N='Y' V='0' F='Height*0'/></Row></Section>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","box":[118,126,72.01,36]},
 {"op":"object.set","at":"page0/s1","box":[108,126,72.01,36]}]}`},
	{name: "A5 text_block box sent back in read's rounding restores the text cells", fixture: "v1-minimal",
		// TxtPinX reads 29.39pt on its own, but the box read shows is
		// 108.58: sending that back writes 29.383pt.
		patch: map[string][2]string{"visio/pages/page1.xml": {
			"<Cell N='FillForegnd' V='#4472c4'/>",
			"<Cell N='FillForegnd' V='#4472c4'/><Cell N='TxtPinX' V='0.4081263888888889'/><Cell N='TxtPinY' V='0.25'/>" +
				"<Cell N='TxtWidth' V='0.8'/><Cell N='TxtHeight' V='0.3'/><Cell N='TxtLocPinX' V='0.4000416666666667'/>" +
				"<Cell N='TxtLocPinY' V='0.15'/><Cell N='TxtAngle' V='0'/>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","text_block":{"box":[118,133.2,57.6,21.6]}},
 {"op":"object.set","at":"page0/s1","text_block":{"box":[108.58,133.2,57.6,21.6]}}]}`},
	{name: "A5 text set to read's html", fixture: "v7-text", plan: `{"ops":[
 {"op":"text.set","at":"page0/s1","html":"<p>other <opaque data-ref=\"page0/s1/field:1\" data-kind=\"field\" data-text=\"3\"></opaque></p>"},
 {"op":"text.set","at":"page0/s1","html":` + strconv.Quote(v7TextHTML) + `}]}`},
	{name: "A5 group then ungroup across whitespace", fixture: "v9-rotation",
		patch: map[string][2]string{"visio/pages/page1.xml": {"</Shape><Shape ID='2'", "</Shape>\n  <Shape ID='2'"}},
		plan: `{"ops":[
 {"op":"group.create","at":["page0/s1","page0/s2"],"as":"g"},
 {"op":"group.ungroup","at":"$g"}]}`},
}

// v7TextHTML is the html read shows for page0/s1 of the v7-text
// fixture (a list, run formats, a tab and a field). strconv.Quote
// spells it as a JSON string: it has no control character but the tab.
const v7TextHTML = `<p style="text-align:left">Title<b><span style="color:#FF0000" data-color="#FF0000"> red</span></b></p><ul><li style="margin-left:18pt;text-indent:-18pt" data-char="•"><span style="font-size:10pt;font-family:'Arial'">item</span><br/><span style="font-size:10pt;font-family:'Arial'">two` + "\t" + `end </span><opaque data-ref="page0/s1/field:1" data-kind="field" data-text="3"></opaque></li></ul>`

// TestRestoreBytesIsNoOp applies each row of restoreBytesRows and
// checks the contract's no-op (checkMadeDeleted).
func TestRestoreBytesIsNoOp(t *testing.T) {
	for _, row := range restoreBytesRows {
		t.Run(row.name, func(t *testing.T) { checkMadeDeleted(t, row) })
	}
}

// restoreAfterRow is a D7 or D9 row whose plan writes: after it, read
// shows object at in page0 with field holding want (JSON), and the
// output's page1.xml holds each of has and none of lacks.
type restoreAfterRow struct {
	name, fixture, plan string
	patch               map[string][2]string
	at, field, want     string
	has, lacks          []string
	shapeOnly           string
}

// restoreAfterRows are the D7 rows whose plan writes (a later op that
// shows the fill or line again starts from the input's, a stored cell
// stays), the D9 row of a flip on a master instance, and the guard of
// the A5 group-bound restore (a formula on a resized group stays out).
var restoreAfterRows = []restoreAfterRow{
	{name: "A5 a group-bound formula stays replaced once its group is resized", fixture: "v4-groups",
		patch: map[string][2]string{"visio/pages/page1.xml": {"<Shape ID='11' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='PinX' V='0.5'/>", "<Shape ID='11' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='PinX' V='0.5' F='Sheet.10!Width*0.25'/>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s10","box":[216,360,216,144]},
 {"op":"object.set","at":"page0/s11","box":[216,432,72,72]}]}`,
		at: "page0/s11", field: "box", want: `[216,432,72,72]`, lacks: []string{"Sheet.10!Width*0.25"}},
	{name: "D7 fill shown again after none starts from the input", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s5","fill":{"hex":"#FF0000"}},
 {"op":"object.set","at":"page0/s5","fill":"none"},
 {"op":"object.set","at":"page0/s5","fill":{"pattern":"grid"}}]}`,
		at: "page0/s5", field: "fill", want: `{"hex":"#000000","pattern":"grid","bg":"none"}`, lacks: []string{"#FF0000"}},
	{name: "D7 fill none keeps a stored colour", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","fill":"none"}]}`,
		at: "page0/s1", field: "fill", want: `"none"`, has: []string{"<Cell N='FillForegnd' V='#4472c4'/>"}},
	{name: "D7 line shown again after none starts from the input", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":{"w":3,"color":"#FF0000"}},
 {"op":"object.set","at":"page0/s1","line":"none"},
 {"op":"object.set","at":"page0/s1","line":{"dash":"2"}}]}`,
		at: "page0/s1", field: "line", want: `{"w":0.75,"color":{"hex":"#7F7F7F"},"dash":"2"}`, lacks: []string{"#FF0000", "LineWeight", "LineColor"}},
	{name: "D7 line none keeps a stored colour", fixture: "v2-master",
		patch: map[string][2]string{"visio/pages/page1.xml": {restoreS1, "<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='LineColor' V='#FF0000'/></Shape>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","line":"none"}]}`,
		at: "page0/s1", field: "line", want: `"none"`, has: []string{"<Cell N='LineColor' V='#FF0000'/>"}},
	{name: "D9 flip on a master instance makes only the flip local", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","flip_h":true}]}`,
		at: "page0/s1", field: "flip_h", want: `true`,
		shapeOnly: `<Shape ID='1' NameU='Process' Name='Process' Type='Shape' Master='2'><Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N="FlipX" V="1"/></Shape>`},
}

// TestRestoreAfter applies each row of restoreAfterRows and checks
// what read shows of its object and what the output stores.
func TestRestoreAfter(t *testing.T) {
	for _, row := range restoreAfterRows {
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
			data, err := os.ReadFile(out)
			if err != nil {
				t.Fatal(err)
			}
			page, err := read.Page(data, "BASE", "page0", read.Options{})
			if err != nil {
				t.Fatal(err)
			}
			var pg struct {
				Objects []map[string]json.RawMessage `json:"objects"`
			}
			if err := json.Unmarshal(page, &pg); err != nil {
				t.Fatal(err)
			}
			for _, o := range pg.Objects {
				if string(o["id"]) != `"`+row.at+`"` {
					continue
				}
				if got := string(o[row.field]); got != row.want {
					t.Errorf("%s %s = %s, want %s", row.at, row.field, got, row.want)
				}
			}
			body := string(partBytes(t, out, "visio/pages/page1.xml"))
			for _, h := range row.has {
				if !strings.Contains(body, h) {
					t.Errorf("page1.xml lacks %s:\n%s", h, body)
				}
			}
			for _, l := range row.lacks {
				if strings.Contains(body, l) {
					t.Errorf("page1.xml holds %s:\n%s", l, body)
				}
			}
			if row.shapeOnly != "" {
				if got := restoreShapeRe.FindString(body); got != row.shapeOnly {
					t.Errorf("shape stored as\n%s\nwant\n%s", got, row.shapeOnly)
				}
			}
		})
	}
}

// restoreShapeRe matches the first top-level shape of a page part.
var restoreShapeRe = regexp.MustCompile(`<Shape ID='1'.*?</Shape>`)

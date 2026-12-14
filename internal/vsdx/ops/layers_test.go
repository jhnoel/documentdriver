package ops_test

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// layerPage is the part of a read page the layer tests check.
type layerPage struct {
	Layers  []json.RawMessage `json:"layers"`
	Objects []struct {
		ID     string   `json:"id"`
		Layers []string `json:"layers"`
	} `json:"objects"`
}

// readLayers returns page of the drawing at path as read shows it,
// with its layers as JSON text.
func readLayers(t *testing.T, path, page string) (layerPage, string) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	out, err := read.Page(data, "BASE", page, read.Options{})
	if err != nil {
		t.Fatalf("read.Page: %v", err)
	}
	var p layerPage
	if err := json.Unmarshal(out, &p); err != nil {
		t.Fatal(err)
	}
	b, err := json.Marshal(p.Layers)
	if err != nil {
		t.Fatal(err)
	}
	return p, string(b)
}

// membersOf returns the layers read shows for object id of p.
func membersOf(t *testing.T, p layerPage, id string) []string {
	t.Helper()
	for _, o := range p.Objects {
		if o.ID == id {
			return o.Layers
		}
	}
	t.Fatalf("no object %s", id)
	return nil
}

// noOutput fails the test when out exists: a plan that changes
// nothing writes no output file.
func noOutput(t *testing.T, out, what string) {
	t.Helper()
	if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("%s wrote %s (stat %v)", what, out, err)
	}
}

// pagesXML returns the stored pages.xml of the drawing at path.
func pagesXML(t *testing.T, path string) []byte {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	return parts["/visio/pages/pages.xml"]
}

// TestLayersPageSetReadBack checks page.set layers on V8's page0
// (Flowchart index 0, Connector index 1 hidden; s1 a member of both):
// read's list sent back writes nothing; a rename, a visibility change
// and an added layer read back as set, the renamed layer keeping its
// index and its member, the new layer stored as the full row Visio
// writes (vsdx-js tests/Connectors.vsdx's form) with the next index;
// and the stored Layer rows of the untouched page are unchanged.
func TestLayersPageSetReadBack(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	_, got := readLayers(t, src, "page0")
	want := `[{"id":"page0/layer:Flowchart","name":"Flowchart","index":0,"visible":true,"print":true},{"id":"page0/layer:Connector","name":"Connector","index":1,"visible":false,"print":true}]`
	if got != want {
		t.Fatalf("V8 layers = %s, want %s", got, want)
	}
	dir := t.TempDir()
	same := filepath.Join(dir, "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"page.set","at":"page0","layers":`+got+`}]}`); err != nil {
		t.Fatalf("identity: %v", err)
	}
	noOutput(t, same, "read's layers sent back")

	out := filepath.Join(dir, "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":[
		{"index":0,"name":"Process"},{"index":1,"visible":true,"lock":true},{"name":"Notes","print":false}]}]}`); err != nil {
		t.Fatal(err)
	}
	p, got := readLayers(t, out, "page0")
	want = `[{"id":"page0/layer:Process","name":"Process","index":0,"visible":true,"print":true},{"id":"page0/layer:Connector","name":"Connector","index":1,"visible":true,"print":true,"lock":true},{"id":"page0/layer:Notes","name":"Notes","index":2,"visible":true,"print":false}]`
	if got != want {
		t.Errorf("layers = %s, want %s", got, want)
	}
	if m := membersOf(t, p, "page0/s1"); !reflect.DeepEqual(m, []string{"page0/layer:Process", "page0/layer:Connector"}) {
		t.Errorf("s1 layers = %v, want the renamed layer and Connector", m)
	}
	xml := pagesXML(t, out)
	for _, row := range []string{
		`<Row IX='0'><Cell N='Name' V='Process'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='Process'/><Cell N='ColorTrans' V='0'/></Row>`,
		`<Row IX='2'><Cell N='Name' V='Notes'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='0'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='Notes'/><Cell N='ColorTrans' V='0'/></Row>`,
	} {
		if !bytes.Contains(xml, []byte(row)) {
			t.Errorf("pages.xml lacks %s", row)
		}
	}
}

// TestLayersFirstLayer checks a page with no Layer section (V8's
// page1): an added layer creates the section with row 0 and a shape
// added in the same plan joins it through the page's alias; [] then
// deletes the layer once the shape leaves it, giving the page sheet
// back as it was.
func TestLayersFirstLayer(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	dir := t.TempDir()
	out := filepath.Join(dir, "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[
		{"op":"page.set","at":"page1","layers":[{"name":"Annotations"}]},
		{"op":"object.add","at":"page1","geom":"rect","box":[0,0,72,72],"as":"a","layers":["page1/layer:Annotations"]}]}`); err != nil {
		t.Fatal(err)
	}
	p, got := readLayers(t, out, "page1")
	if want := `[{"id":"page1/layer:Annotations","name":"Annotations","index":0,"visible":true,"print":true}]`; got != want {
		t.Errorf("layers = %s, want %s", got, want)
	}
	if m := membersOf(t, p, "page1/s1"); !reflect.DeepEqual(m, []string{"page1/layer:Annotations"}) {
		t.Errorf("new shape layers = %v", m)
	}
	refuse := filepath.Join(dir, "refuse.vsdx")
	err := linkPlan(t, out, refuse, `{"ops":[{"op":"page.set","at":"page1","layers":[]}]}`)
	var ce *cli.Error
	if !errors.As(err, &ce) || ce.Code != cli.CodeOperationFailed || !strings.Contains(ce.Message, "page1/layer:Annotations has members page1/s1") {
		t.Errorf("deleting a layer with members: %v", err)
	}
	back := filepath.Join(dir, "back.vsdx")
	if err := linkPlan(t, out, back, `{"ops":[
		{"op":"object.set","at":"page1/s1","layers":[]},
		{"op":"page.set","at":"page1","layers":[]},
		{"op":"object.delete","at":"page1/s1"}]}`); err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(pagesXML(t, src), pagesXML(t, back)) {
		t.Errorf("add then delete did not give V8's pages.xml back")
	}
}

// TestLayersMembership checks object.set layers on V8's s1: the set
// read shows, in either order, writes nothing; a different list is
// stored as LayerMember indices in the plan's order, ";"-joined, as
// Visio stores it (the corpus's "1;0"); [] stores V=” (Visio's empty
// form, 459 corpus cells); and the shape reads back on the layers set.
func TestLayersMembership(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	dir := t.TempDir()
	for i, plan := range []string{
		`{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:Flowchart","page0/layer:Connector"]}]}`,
		`{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:Connector","page0/layer:Flowchart"]}]}`,
	} {
		same := filepath.Join(dir, "same"+string(rune('a'+i))+".vsdx")
		if err := linkPlan(t, src, same, plan); err != nil {
			t.Fatal(err)
		}
		noOutput(t, same, plan)
	}
	for _, tc := range []struct {
		layers, stored string
		want           []string
	}{
		{`["page0/layer:Connector"]`, `<Cell N='LayerMember' V='1'/>`, []string{"page0/layer:Connector"}},
		{`["page0/layer:Connector","page0/layer:Flowchart","page0/layer:New"]`, `<Cell N='LayerMember' V='1;0;2'/>`, []string{"page0/layer:Connector", "page0/layer:Flowchart", "page0/layer:New"}},
		{`[]`, `<Cell N='LayerMember' V=''/>`, nil},
	} {
		out := filepath.Join(dir, "out.vsdx")
		if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":1},{"name":"New"}]},{"op":"object.set","at":"page0/s1","layers":`+tc.layers+`}]}`); err != nil {
			t.Fatalf("%s: %v", tc.layers, err)
		}
		parts, err := laws.Parts(out)
		if err != nil {
			t.Fatal(err)
		}
		if !bytes.Contains(parts["/visio/pages/page1.xml"], []byte(tc.stored)) {
			t.Errorf("%s: page1.xml lacks %s", tc.layers, tc.stored)
		}
		p, _ := readLayers(t, out, "page0")
		if m := membersOf(t, p, "page0/s1"); !reflect.DeepEqual(m, tc.want) {
			t.Errorf("%s: s1 layers = %v, want %v", tc.layers, m, tc.want)
		}
		if err := os.Remove(out); err != nil {
			t.Fatal(err)
		}
	}
}

// TestLayersInheritedMember checks a LayerMember the master stores
// (V2's master2 shape with LayerMember 0, its page given a layer):
// the instance s1 reads the layer, read's list sent back writes
// nothing, and a different list is stored on the instance (a single
// cell overrides its master's value, as any other cell), reading back
// as set.
func TestLayersInheritedMember(t *testing.T) {
	layer := `<Section N='Layer'><Row IX='0'><Cell N='Name' V='Flowchart'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='Flowchart'/><Cell N='ColorTrans' V='0'/></Row></Section>`
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/pages.xml":     {"<Cell N='DrawingScaleType' V='0'/></PageSheet>", "<Cell N='DrawingScaleType' V='0'/>" + layer + "</PageSheet>"},
		"visio/masters/master1.xml": {"<Cell N='FlipY' V='0'/>", "<Cell N='FlipY' V='0'/><Cell N='LayerMember' V='0'/>"},
	})
	p, _ := readLayers(t, src, "page0")
	if m := membersOf(t, p, "page0/s1"); !reflect.DeepEqual(m, []string{"page0/layer:Flowchart"}) {
		t.Fatalf("instance layers = %v, want the master's", m)
	}
	dir := t.TempDir()
	same := filepath.Join(dir, "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:Flowchart"]}]}`); err != nil {
		t.Fatal(err)
	}
	noOutput(t, same, "an inherited membership sent back")
	out := filepath.Join(dir, "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"object.set","at":"page0/s1","layers":[]}]}`); err != nil {
		t.Fatal(err)
	}
	p, _ = readLayers(t, out, "page0")
	if m := membersOf(t, p, "page0/s1"); len(m) != 0 {
		t.Errorf("after []: instance layers = %v, want none", m)
	}
	if m := membersOf(t, p, "page0/s2"); !reflect.DeepEqual(m, []string{"page0/layer:Flowchart"}) {
		t.Errorf("untargeted instance s2 layers = %v, want the master's", m)
	}
}

// TestLayersRefusals checks every refusal of page.set layers and
// object.set layers on V8, each at its path with its code and no
// output written.
func TestLayersRefusals(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	for _, tc := range []struct{ plan, field, msg string }{
		{`{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0}]}]}`, "layers", "page0/layer:Connector has members page0/s1"},
		{`{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1}]}]}`, "layers", "deleting page0/layer:Flowchart would renumber the layers after it"},
		{`{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1},{"index":0}]}]}`, "layers[1]", "layers keep their order"},
		{`{"ops":[{"op":"page.set","at":"page0","layers":[{"name":"X"},{"index":0},{"index":1}]}]}`, "layers[1]", "layers keep their order"},
		{`{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0,"name":"CONNECTOR"},{"index":1}]}]}`, "layers[0].name", `layer name "CONNECTOR" is already used`},
		{`{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":1},{"name":"flowchart"}]}]}`, "layers[2].name", `layer name "flowchart" is already used`},
		{`{"ops":[{"op":"object.set","at":"page0/s1","layers":["page1/layer:Flowchart"]}]}`, "layers[0]", "is a layer of page1, not of page0/s1's page page0"},
	} {
		expectRefusal(t, src, tc.plan, tc.field, tc.msg)
	}
	for _, tc := range []struct{ plan, field string }{
		{`{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":1},{"index":5}]}]}`, "layers[2].index"},
		{`{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:Nope"]}]}`, "layers[0]"},
	} {
		expectRefusalCode(t, src, tc.plan, cli.CodeNotFound, tc.field)
	}
}

// TestLayersFormulaAndContainer checks the formula and container
// refusals: a local LayerMember bound to a formula refuses a
// different list in the formula refusal form at layers while read's
// list writes nothing; a layer cell bound to a formula refuses a
// change to it; and a container refuses layers at at.
func TestLayersFormulaAndContainer(t *testing.T) {
	src := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/page1.xml": {"<Cell N='LayerMember' V='0;1'/>", "<Cell N='LayerMember' V='0;1' F='User.Layers'/>"},
		"visio/pages/pages.xml": {"<Cell N='Visible' V='0'/>", "<Cell N='Visible' V='0' F='User.Show'/>"},
	})
	same := filepath.Join(t.TempDir(), "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:Flowchart","page0/layer:Connector"]}]}`); err != nil {
		t.Fatal(err)
	}
	noOutput(t, same, "identity on a formula-bound LayerMember")
	expectRefusal(t, src, `{"ops":[{"op":"object.set","at":"page0/s1","layers":[]}]}`, "layers", "page0/s1 LayerMember is bound to a formula vsdx does not evaluate")
	expectRefusal(t, src, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":1,"visible":true}]}]}`, "layers[1]", "page0 Layer[2].Visible is bound to a formula")
	container := v1Structure(t, "Container", false)
	out := filepath.Join(t.TempDir(), "out.vsdx")
	_, err := apply.Run(container, parsePlan(t, `{"ops":[{"op":"page.set","at":"page0","layers":[{"name":"L"}]},{"op":"object.set","at":"page0/s1","layers":["page0/layer:L"]}]}`), apply.Options{Out: out})
	var ce *cli.Error
	if !errors.As(err, &ce) || ce.Code != cli.CodeOperationFailed || ce.Path != "ops[1].at" || !strings.Contains(ce.Message, "is a container") {
		t.Errorf("layers on a container: %v, want operation_failed at ops[1].at", err)
	}
	noOutput(t, out, "a refused plan")
}

// TestLayersDanglingIndex checks a stored layer index with no layer
// row (V1's s1 given LayerMember 0 on a page with no layers, as
// dave-howard-vsdx tests/test7_with_connector.vsdx stores its
// connector): read shows s1 on no layer, and a layer added to the
// page takes index 1, not 0, so s1 does not join it.
func TestLayersDanglingIndex(t *testing.T) {
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"<Cell N='Angle' V='0'/>", "<Cell N='Angle' V='0'/><Cell N='LayerMember' V='0'/>"},
	})
	p, _ := readLayers(t, src, "page0")
	if m := membersOf(t, p, "page0/s1"); len(m) != 0 {
		t.Fatalf("s1 layers = %v, want none", m)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":[{"name":"New"}]}]}`); err != nil {
		t.Fatal(err)
	}
	p, got := readLayers(t, out, "page0")
	if want := `[{"id":"page0/layer:New","name":"New","index":1,"visible":true,"print":true}]`; got != want {
		t.Errorf("layers = %s, want %s", got, want)
	}
	if m := membersOf(t, p, "page0/s1"); len(m) != 0 {
		t.Errorf("s1 joined %v: a dangling index came to mean the new layer", m)
	}
}

// TestLayersHiddenNotDrawn checks the drawing honours a layer hidden
// by page.set: V8's s1 is on Flowchart (visible) and Connector
// (hidden), so read --format svg draws it; hiding Flowchart too
// leaves it out, and taking it off every layer draws it again.
func TestLayersHiddenNotDrawn(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	drawn := func(path string) bool {
		t.Helper()
		data, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		var b bytes.Buffer
		if err := read.WritePageSVG(&b, data, "BASE", "page0", read.Options{}); err != nil {
			t.Fatalf("WritePageSVG: %v", err)
		}
		return bytes.Contains(b.Bytes(), []byte(`id="page0/s1"`))
	}
	if !drawn(src) {
		t.Fatal("V8's s1 is not drawn: it is on a visible layer")
	}
	dir := t.TempDir()
	hidden := filepath.Join(dir, "hidden.vsdx")
	if err := linkPlan(t, src, hidden, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0,"visible":false},{"index":1}]}]}`); err != nil {
		t.Fatal(err)
	}
	if drawn(hidden) {
		t.Error("s1 is drawn with every layer it is on hidden")
	}
	off := filepath.Join(dir, "off.vsdx")
	if err := linkPlan(t, hidden, off, `{"ops":[{"op":"object.set","at":"page0/s1","layers":[]}]}`); err != nil {
		t.Fatal(err)
	}
	if !drawn(off) {
		t.Error("s1 on no layer is not drawn")
	}
}

// TestLayersSkippedRow checks a Layer section with a row read does not
// show (V8's page0 given a third row with no Name): read's list sent
// back writes nothing, and any other list is refused at layers, as
// deleting or renumbering around a row read cannot name is not done.
func TestLayersSkippedRow(t *testing.T) {
	src := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/pages.xml": {"</Row></Section></PageSheet>", "</Row><Row IX='2'><Cell N='Visible' V='1'/></Row></Section></PageSheet>"},
	})
	_, got := readLayers(t, src, "page0")
	same := filepath.Join(t.TempDir(), "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"page.set","at":"page0","layers":`+got+`}]}`); err != nil {
		t.Fatalf("identity: %v", err)
	}
	noOutput(t, same, "read's layers sent back")
	expectRefusal(t, src, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":1},{"name":"X"}]}]}`, "layers", "page0 has 1 Layer rows read does not show")
}

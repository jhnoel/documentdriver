package ops_test

import (
	"bytes"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// v8Row is the stored Layer row of V8's page0 for a layer named name
// with index ix and Visible visible, as the fixture stores it.
func v8Row(ix, name, visible string) string {
	return `<Row IX='` + ix + `'><Cell N='Name' V='` + name + `'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='` + visible + `'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='` + name + `'/><Cell N='ColorTrans' V='0'/></Row>`
}

// TestLayersReorder checks reordering on V8's page0 (Flowchart 0,
// Connector 1 hidden; s1 LayerMember "0;1"): the list in another
// order renumbers the layers 0, 1, ... in its order, the rows are
// stored in that order with their cells, and s1's LayerMember is
// rewritten so that it is on the same layers by name ("1;0"); a new
// layer listed first takes index 0 and the others move up, s1
// storing "1;2".
func TestLayersReorder(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	dir := t.TempDir()
	for _, tc := range []struct {
		name, layers, read, rows, member string
	}{
		{"reverse", `[{"index":1},{"index":0}]`,
			`[{"id":"page0/layer:Connector","name":"Connector","index":0,"visible":false,"print":true},{"id":"page0/layer:Flowchart","name":"Flowchart","index":1,"visible":true,"print":true}]`,
			`<Section N='Layer'>` + v8Row("0", "Connector", "0") + v8Row("1", "Flowchart", "1") + `</Section>`,
			`<Cell N='LayerMember' V='1;0'/>`},
		{"new-first", `[{"name":"New"},{"index":0},{"index":1}]`,
			`[{"id":"page0/layer:New","name":"New","index":0,"visible":true,"print":true},{"id":"page0/layer:Flowchart","name":"Flowchart","index":1,"visible":true,"print":true},{"id":"page0/layer:Connector","name":"Connector","index":2,"visible":false,"print":true}]`,
			`<Section N='Layer'>` + v8Row("0", "New", "1") + v8Row("1", "Flowchart", "1") + v8Row("2", "Connector", "0") + `</Section>`,
			`<Cell N='LayerMember' V='1;2'/>`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			out := filepath.Join(dir, tc.name+".vsdx")
			if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":`+tc.layers+`}]}`); err != nil {
				t.Fatal(err)
			}
			p, got := readLayers(t, out, "page0")
			if got != tc.read {
				t.Errorf("layers =\n%s\nwant\n%s", got, tc.read)
			}
			if m := membersOf(t, p, "page0/s1"); !reflect.DeepEqual(m, []string{"page0/layer:Flowchart", "page0/layer:Connector"}) {
				t.Errorf("s1 layers = %v, want Flowchart and Connector", m)
			}
			if xml := pagesXML(t, out); !bytes.Contains(xml, []byte(tc.rows)) {
				t.Errorf("pages.xml lacks %s", tc.rows)
			}
			parts, err := laws.Parts(out)
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Contains(parts["/visio/pages/page1.xml"], []byte(tc.member)) {
				t.Errorf("page1.xml lacks %s", tc.member)
			}
		})
	}
}

// TestLayersReorderTwice checks sequencing: reversing V8's page0
// layers and reversing them back in one plan leaves every part as the
// input has it, so the plan is a no-op (contract section 4, parts): no
// file is written, parts is empty and new_base equals base.
func TestLayersReorderTwice(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := apply.Run(src, parsePlan(t, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1},{"index":0}]},{"op":"page.set","at":"page0","layers":[{"index":1},{"index":0}]}]}`), apply.Options{Out: out})
	if err != nil {
		t.Fatal(err)
	}
	if res.Saved != "" || len(res.Parts) != 0 || res.NewBase != res.Base {
		t.Errorf("a reorder and its inverse: saved %q, parts %v, new_base %s (base %s); want a no-op", res.Saved, res.Parts, res.NewBase, res.Base)
	}
	if _, err := os.Stat(out); !errors.Is(err, fs.ErrNotExist) {
		t.Errorf("a reorder and its inverse wrote %s (stat: %v)", out, err)
	}
}

// TestLayersReorderRefusals checks the memberships a renumbering
// cannot rewrite, each refused at layers with no output: a
// LayerMember inherited from the master (V2's master2 shape with
// LayerMember 0, the page given two layers), naming the instances; a
// LayerMember bound to a formula; an index with no layer row below
// the new count (V8 with Flowchart stored at IX 2, so s1's 0 dangles);
// and a container on a renumbered layer.
func TestLayersReorderRefusals(t *testing.T) {
	two := `<Section N='Layer'>` + v8Row("0", "A", "1") + v8Row("1", "B", "1") + `</Section>`
	inherited := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/pages.xml":     {"<Cell N='DrawingScaleType' V='0'/></PageSheet>", "<Cell N='DrawingScaleType' V='0'/>" + two + "</PageSheet>"},
		"visio/masters/master1.xml": {"<Cell N='FlipY' V='0'/>", "<Cell N='FlipY' V='0'/><Cell N='LayerMember' V='0'/>"},
	})
	expectRefusal(t, inherited, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1},{"index":0}]}]}`, "layers", "page0/s1, page0/s2 take their layers from their masters")
	formula := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/page1.xml": {"<Cell N='LayerMember' V='0;1'/>", "<Cell N='LayerMember' V='0;1' F='User.Layers'/>"},
	})
	expectRefusal(t, formula, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1},{"index":0}]}]}`, "layers", "page0/s1 LayerMember is bound to a formula")
	dangling := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/pages.xml": {"<Row IX='0'><Cell N='Name' V='Flowchart'/>", "<Row IX='2'><Cell N='Name' V='Flowchart'/>"},
	})
	expectRefusal(t, dangling, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1},{"index":2}]}]}`, "layers", "page0/s1 names layer index 0, which has no layer row")
	container := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/page1.xml": {"</Text></Shape>", "</Text><Section N='User'><Row N='msvStructureType'><Cell N='Value' V='Container' U='STR'/><Cell N='Prompt' V=''/></Row></Section></Shape>"},
	})
	expectRefusal(t, container, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1},{"index":0}]}]}`, "layers", "page0/s1 is a container")
}

// TestLayersReorderKeepsInherited checks that a membership the
// renumbering leaves as it is needs no rewrite: V2's instances
// inherit LayerMember 0 from master2, and swapping the page's layers
// 1 and 2 (A stays index 0) writes the page's rows only, the
// instances reading on A as before.
func TestLayersReorderKeepsInherited(t *testing.T) {
	three := `<Section N='Layer'>` + v8Row("0", "A", "1") + v8Row("1", "B", "1") + v8Row("2", "C", "1") + `</Section>`
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/pages.xml":     {"<Cell N='DrawingScaleType' V='0'/></PageSheet>", "<Cell N='DrawingScaleType' V='0'/>" + three + "</PageSheet>"},
		"visio/masters/master1.xml": {"<Cell N='FlipY' V='0'/>", "<Cell N='FlipY' V='0'/><Cell N='LayerMember' V='0'/>"},
	})
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":2},{"index":1}]}]}`); err != nil {
		t.Fatal(err)
	}
	p, got := readLayers(t, out, "page0")
	if want := `[{"id":"page0/layer:A","name":"A","index":0,"visible":true,"print":true},{"id":"page0/layer:C","name":"C","index":1,"visible":true,"print":true},{"id":"page0/layer:B","name":"B","index":2,"visible":true,"print":true}]`; got != want {
		t.Errorf("layers =\n%s\nwant\n%s", got, want)
	}
	for _, id := range []string{"page0/s1", "page0/s2"} {
		if m := membersOf(t, p, id); !reflect.DeepEqual(m, []string{"page0/layer:A"}) {
			t.Errorf("%s layers = %v, want A", id, m)
		}
	}
	a, err := laws.Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	b, err := laws.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(a["/visio/pages/page1.xml"], b["/visio/pages/page1.xml"]) {
		t.Error("page1.xml changed: no membership names a renumbered layer")
	}
}

// TestLayersDelete checks deleting layers on V8's page0 (Flowchart 0,
// Connector 1; s1 LayerMember "0;1"): deleting the last layer keeps
// Flowchart's index and takes s1 off Connector ("0"); deleting the
// first, below one that stays, renumbers Connector to 0 and s1 stores
// "0" for it; deleting both leaves s1 on no layer ("") and removes the
// section; deleting Connector and adding a layer gives the new layer
// index 1, freed with s1's membership, without s1 joining it. Every
// object stays on its other layers by name.
func TestLayersDelete(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	dir := t.TempDir()
	for _, tc := range []struct {
		name, layers, read, member string
		want                       []string
	}{
		{"last", `[{"index":0}]`, `[{"id":"page0/layer:Flowchart","name":"Flowchart","index":0,"visible":true,"print":true}]`, `<Cell N='LayerMember' V='0'/>`, []string{"page0/layer:Flowchart"}},
		{"first", `[{"index":1}]`, `[{"id":"page0/layer:Connector","name":"Connector","index":0,"visible":false,"print":true}]`, `<Cell N='LayerMember' V='0'/>`, []string{"page0/layer:Connector"}},
		{"both", `[]`, `[]`, `<Cell N='LayerMember' V=''/>`, nil},
		{"replace", `[{"index":0},{"name":"New"}]`, `[{"id":"page0/layer:Flowchart","name":"Flowchart","index":0,"visible":true,"print":true},{"id":"page0/layer:New","name":"New","index":1,"visible":true,"print":true}]`, `<Cell N='LayerMember' V='0'/>`, []string{"page0/layer:Flowchart"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			out := filepath.Join(dir, tc.name+".vsdx")
			if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":`+tc.layers+`}]}`); err != nil {
				t.Fatal(err)
			}
			p, got := readLayers(t, out, "page0")
			if got != tc.read {
				t.Errorf("layers = %s, want %s", got, tc.read)
			}
			if m := membersOf(t, p, "page0/s1"); !reflect.DeepEqual(m, tc.want) {
				t.Errorf("s1 layers = %v, want %v", m, tc.want)
			}
			parts, err := laws.Parts(out)
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Contains(parts["/visio/pages/page1.xml"], []byte(tc.member)) {
				t.Errorf("page1.xml lacks %s", tc.member)
			}
			if tc.name == "first" && !bytes.Contains(parts["/visio/pages/pages.xml"], []byte(`<Section N='Layer'>`+v8Row("0", "Connector", "0")+`</Section>`)) {
				t.Error("pages.xml lacks Connector renumbered to row 0")
			}
		})
	}
}

// TestLayersDeleteInherited checks deleting a layer a master's
// membership names: V2's instances inherit LayerMember 0 from
// master2, so deleting layer A (index 0, the last-but-one) is refused
// naming them, as their membership would have to be stored on each;
// deleting B (index 1), which nothing names, writes the page's rows
// only.
func TestLayersDeleteInherited(t *testing.T) {
	two := `<Section N='Layer'>` + v8Row("0", "A", "1") + v8Row("1", "B", "1") + `</Section>`
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/pages.xml":     {"<Cell N='DrawingScaleType' V='0'/></PageSheet>", "<Cell N='DrawingScaleType' V='0'/>" + two + "</PageSheet>"},
		"visio/masters/master1.xml": {"<Cell N='FlipY' V='0'/>", "<Cell N='FlipY' V='0'/><Cell N='LayerMember' V='0'/>"},
	})
	expectRefusal(t, src, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":1}]}]}`, "layers", "page0/s1, page0/s2 take their layers from their masters")
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0}]}]}`); err != nil {
		t.Fatal(err)
	}
	a, err := laws.Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	b, err := laws.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(a["/visio/pages/page1.xml"], b["/visio/pages/page1.xml"]) {
		t.Error("page1.xml changed: no membership names the deleted layer")
	}
}

package ops_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestLayerColorReadBack checks a layer's colour on V8's page0 (both
// layers Color 255, ColorTrans 0, as Visio stores a layer with no
// colour): read shows no color; a colour with a transparency and a
// bare colour read back as set, stored as Color #RRGGBB and
// ColorTrans the fraction; read's list sent back writes nothing; and
// "none" stores Color 255 again, read showing no colour, while a new
// layer given a colour stores it in its row.
func TestLayerColorReadBack(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	if _, got := readLayers(t, src, "page0"); strings.Contains(got, "color") {
		t.Fatalf("V8 layers show a colour: %s", got)
	}
	dir := t.TempDir()
	out := filepath.Join(dir, "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"page.set","at":"page0","layers":[
		{"index":0,"color":{"hex":"#ff0000","transparency":25}},{"index":1,"color":"#0000FF"},{"name":"Notes","color":"#00FF00"}]}]}`); err != nil {
		t.Fatal(err)
	}
	_, got := readLayers(t, out, "page0")
	want := `[{"id":"page0/layer:Flowchart","name":"Flowchart","index":0,"visible":true,"print":true,"color":{"hex":"#FF0000","transparency":25}},` +
		`{"id":"page0/layer:Connector","name":"Connector","index":1,"visible":false,"print":true,"color":{"hex":"#0000FF"}},` +
		`{"id":"page0/layer:Notes","name":"Notes","index":2,"visible":true,"print":true,"color":{"hex":"#00FF00"}}]`
	if got != want {
		t.Errorf("layers =\n%s\nwant\n%s", got, want)
	}
	xml := pagesXML(t, out)
	for _, cell := range []string{
		`<Cell N='Name' V='Flowchart'/><Cell N='Color' V='#FF0000'/>`,
		`<Cell N='NameUniv' V='Flowchart'/><Cell N='ColorTrans' V='0.25'/>`,
		`<Cell N='Name' V='Connector'/><Cell N='Color' V='#0000FF'/>`,
		`<Cell N='NameUniv' V='Connector'/><Cell N='ColorTrans' V='0'/>`,
		`<Row IX='2'><Cell N='Name' V='Notes'/><Cell N='Color' V='#00FF00'/>`,
	} {
		if !bytes.Contains(xml, []byte(cell)) {
			t.Errorf("pages.xml lacks %s", cell)
		}
	}
	same := filepath.Join(dir, "same.vsdx")
	if err := linkPlan(t, out, same, `{"ops":[{"op":"page.set","at":"page0","layers":`+got+`}]}`); err != nil {
		t.Fatalf("identity: %v", err)
	}
	noOutput(t, same, "read's coloured layers sent back")
	bare := filepath.Join(dir, "bare.vsdx")
	if err := linkPlan(t, out, bare, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":1,"color":{"hex":"#0000FF","transparency":0}},{"index":2,"color":"#00ff00"}]}]}`); err != nil {
		t.Fatalf("identity in other spellings: %v", err)
	}
	noOutput(t, bare, "the same colours in other spellings")

	none := filepath.Join(dir, "none.vsdx")
	if err := linkPlan(t, out, none, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0,"color":"none"},{"index":1},{"index":2}]}]}`); err != nil {
		t.Fatal(err)
	}
	_, got = readLayers(t, none, "page0")
	if strings.Contains(got, `"name":"Flowchart","index":0,"visible":true,"print":true,"color"`) {
		t.Errorf("Flowchart shows a colour after none: %s", got)
	}
	if !bytes.Contains(pagesXML(t, none), []byte(`<Cell N='Name' V='Flowchart'/><Cell N='Color' V='255'/>`)) {
		t.Error("none did not store Color 255")
	}
}

// TestLayerColorIndex checks a layer colour stored as an index (V8's
// Flowchart given Color 2, an index of Visio's palette, and Connector
// Color 99, an index neither the drawing nor the palette holds): read
// shows the palette's colour for the first, that colour sent back
// writes nothing, and the second shows no colour with a note.
func TestLayerColorIndex(t *testing.T) {
	src := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/pages.xml": {
			"<Cell N='Name' V='Flowchart'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='Flowchart'/><Cell N='ColorTrans' V='0'/></Row><Row IX='1'><Cell N='Name' V='Connector'/><Cell N='Color' V='255'/>",
			"<Cell N='Name' V='Flowchart'/><Cell N='Color' V='2'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='Flowchart'/><Cell N='ColorTrans' V='0'/></Row><Row IX='1'><Cell N='Name' V='Connector'/><Cell N='Color' V='99'/>",
		},
	})
	hex, ok := vsd.BuiltinColor(2)
	if !ok {
		t.Fatal("no palette colour 2")
	}
	data, err := os.ReadFile(src)
	if err != nil {
		t.Fatal(err)
	}
	raw, err := read.Page(data, "BASE", "page0", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	var p struct {
		Layers []json.RawMessage `json:"layers"`
		Notes  []struct{ At, Reason string }
	}
	if err := json.Unmarshal(raw, &p); err != nil {
		t.Fatal(err)
	}
	if want := `"color":{"hex":"` + hex + `"}`; !strings.Contains(string(p.Layers[0]), want) {
		t.Errorf("Flowchart = %s, want %s", p.Layers[0], want)
	}
	if strings.Contains(string(p.Layers[1]), "color") {
		t.Errorf("Connector = %s, want no colour", p.Layers[1])
	}
	noted := false
	for _, n := range p.Notes {
		noted = noted || (n.At == "page0/layer:Connector" && n.Reason == "layer colour 99 not derived")
	}
	if !noted {
		t.Errorf("notes %+v lack the underived colour of Connector", p.Notes)
	}
	same := filepath.Join(t.TempDir(), "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0,"color":"`+hex+`"},{"index":1}]}]}`); err != nil {
		t.Fatal(err)
	}
	noOutput(t, same, "an index's colour sent back")
}

// TestLayerColorFormula checks a layer Color bound to a formula (V8's
// Flowchart given F='THEMEGUARD(2)'): read's list writes nothing, and
// a different colour is refused in the formula refusal form at
// layers[0].
func TestLayerColorFormula(t *testing.T) {
	src := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/pages.xml": {"<Cell N='Name' V='Flowchart'/><Cell N='Color' V='255'/>", "<Cell N='Name' V='Flowchart'/><Cell N='Color' V='255' F='THEMEGUARD(255)'/>"},
	})
	expectRefusal(t, src, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0,"color":"#FF0000"},{"index":1}]}]}`, "layers[0]", "page0 Layer[1].Color is bound to a formula")
	same := filepath.Join(t.TempDir(), "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0,"color":"none"},{"index":1}]}]}`); err != nil {
		t.Fatal(err)
	}
	noOutput(t, same, "none on a formula-bound Color 255")
}

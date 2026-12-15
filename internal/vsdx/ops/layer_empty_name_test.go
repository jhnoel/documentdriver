package ops_test

import (
	"path/filepath"
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestLayersEmptyName checks a layer stored with an empty Name (as
// dave-howard-vsdx tests/test4_connectors.vsdx's page7 stores its
// layer 0; here V8's Flowchart with its Name emptied): read shows it as
// page0/layer:, read's list sent back writes nothing, object.set
// takes its address (the set read shows writes nothing, a change is
// stored), and renaming another layer to "" is refused at
// layers[i].name, while a new layer with no name or an empty one is
// still a fault before the document opens.
func TestLayersEmptyName(t *testing.T) {
	src := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/pages.xml": {"<Cell N='Name' V='Flowchart'/>", "<Cell N='Name' V=''/>"},
	})
	p, got := readLayers(t, src, "page0")
	if want := `[{"id":"page0/layer:","name":"","index":0,"visible":true,"print":true},{"id":"page0/layer:Connector","name":"Connector","index":1,"visible":false,"print":true}]`; got != want {
		t.Fatalf("layers = %s, want %s", got, want)
	}
	if m := membersOf(t, p, "page0/s1"); !reflect.DeepEqual(m, []string{"page0/layer:", "page0/layer:Connector"}) {
		t.Fatalf("s1 layers = %v", m)
	}
	dir := t.TempDir()
	same := filepath.Join(dir, "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"page.set","at":"page0","layers":`+got+`},{"op":"object.set","at":"page0/s1","layers":["page0/layer:Connector","page0/layer:"]}]}`); err != nil {
		t.Fatalf("read's layers sent back: %v", err)
	}
	noOutput(t, same, "read's layers and members sent back")
	out := filepath.Join(dir, "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:"]}]}`); err != nil {
		t.Fatal(err)
	}
	if p, _ := readLayers(t, out, "page0"); !reflect.DeepEqual(membersOf(t, p, "page0/s1"), []string{"page0/layer:"}) {
		t.Errorf("s1 layers after object.set = %v, want the empty-named layer", membersOf(t, p, "page0/s1"))
	}
	expectRefusal(t, src, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0},{"index":1,"name":""}]}]}`, "layers[1].name", "a layer name may not be empty")
}

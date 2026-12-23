package ops

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// TestNewSlideUnnamedPlaceholder makes a slide from a layout whose
// placeholder has no p:cNvPr: the new placeholder has an empty name.
func TestNewSlideUnnamedPlaceholder(t *testing.T) {
	doc, err := tree.ParseString(`<p:sldLayout xmlns:p="` + derive.PML[0] + `"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp></p:spTree></p:cSld></p:sldLayout>`)
	if err != nil {
		t.Fatal(err)
	}
	got, err := newSlideXML(doc.Root(), func() string { return "{00000000-0000-4000-8000-000000000001}" })
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(got), `<p:cNvPr id="2" name="">`) || !strings.Contains(string(got), `<p:ph type="title"/>`) {
		t.Errorf("the new slide has no unnamed title:\n%s", got)
	}
}

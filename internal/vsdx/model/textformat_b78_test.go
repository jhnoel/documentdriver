package model

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// openPatchedV2S1 opens V2 with page1.xml patched from from to to and
// returns page0's object page0/s1.
func openPatchedV2S1(t *testing.T, from, to string) *Object {
	t.Helper()
	path := vsdxtest.Patched(t, "v2-master", map[string][2]string{"visio/pages/page1.xml": {from, to}})
	pkg, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = pkg.Close() })
	d, err := doc.Open(pkg)
	if err != nil {
		t.Fatal(err)
	}
	return byID(t, buildPageOf(t, d, inherit.New(d), 0), "page0/s1")
}

// TestTextFormatLocalOverMasterRow is the B78 row for a shape whose
// own Character row 0 overrides one cell (Color) of its master's row
// 0 (Style 2, italic), under the shape's own Text: read shows the
// merged format, red and italic. That Visio resolves a local Text's
// rows through the master this way is Visio unconfirmed.
func TestTextFormatLocalOverMasterRow(t *testing.T) {
	o := openPatchedV2S1(t, "<Cell N='PinY' V='9'/></Shape>",
		"<Cell N='PinY' V='9'/><Section N='Character'><Row IX='0'><Cell N='Color' V='#FF0000'/></Row></Section><Text><cp IX='0'/>Process\n</Text></Shape>")
	if !strings.Contains(o.HTML, "<i>") || !strings.Contains(strings.ToLower(o.HTML), "#ff0000") {
		t.Errorf("html = %q, want italic (master row 0) and color #FF0000 (own row 0)", o.HTML)
	}
}

// TestTextFormatMissingRowNoted is the B78 row for a run naming a
// Character row (cp IX 7) that neither the shape, its master nor the
// text style stores: the run's format is left out, not defaulted,
// and read notes it on html.
func TestTextFormatMissingRowNoted(t *testing.T) {
	o := openPatchedV2S1(t, "<Cell N='PinY' V='9'/></Shape>", "<Cell N='PinY' V='9'/><Text><cp IX='7'/>Process\n</Text></Shape>")
	if o.HTML != "<p>Process</p>" {
		t.Errorf("html = %q, want <p>Process</p>", o.HTML)
	}
	found := false
	for _, om := range o.Omitted {
		if om.Prop == "html" && strings.Contains(om.Reason, "Character row 7") {
			found = true
		}
	}
	if !found {
		t.Errorf("omitted = %v, want a note on html naming Character row 7", o.Omitted)
	}
}

// TestTextFormatInheritedCellOverMaster is the B78 row for a local
// Character row whose Style cell is stored F="Inh" (the form text.set
// writes) over the master's row 0 (Style 2): the cell stands for the
// master's, so read shows the text italic. Visio unconfirmed.
func TestTextFormatInheritedCellOverMaster(t *testing.T) {
	o := openPatchedV2S1(t, "<Cell N='PinY' V='9'/></Shape>",
		"<Cell N='PinY' V='9'/><Section N='Character'><Row IX='0'><Cell N='Style' V='2' F='Inh'/></Row></Section><Text><cp IX='0'/>Process\n</Text></Shape>")
	if o.HTML != "<p><i>Process</i></p>" {
		t.Errorf("html = %q, want <p><i>Process</i></p>", o.HTML)
	}
}

// TestTextFormatLocalEqualStyleOverMaster is the B90 row for a local
// cell that equals the text style's value but not its master's: V2
// s1's own Character row 0 Style 0 (no italic) over the master's
// Style 2 (italic). Read compares the effective cell with the text
// style only, so it shows the text upright and plain, `<p>Process</p>`
// (text.set of it keeps the cell; ops TestTextSetReadHTMLKeepsLocal-
// OverMaster). Visio unconfirmed.
func TestTextFormatLocalEqualStyleOverMaster(t *testing.T) {
	o := openPatchedV2S1(t, "<Cell N='PinY' V='9'/></Shape>",
		"<Cell N='PinY' V='9'/><Section N='Character'><Row IX='0'><Cell N='Style' V='0'/></Row></Section><Text><cp IX='0'/>Process\n</Text></Shape>")
	if o.HTML != "<p>Process</p>" {
		t.Errorf("html = %q, want <p>Process</p>", o.HTML)
	}
}

// TestTextFormatLocalEqualMaster is the B78 row for a local cell equal
// to its master's and different from the style chain (the github260
// s7 pattern): V2 s1's own Character row 0 Style 2 (italic, as the
// master's) under its own Text shows the italic, the effective
// format, rather than nothing for "same as the master". Visio
// unconfirmed.
func TestTextFormatLocalEqualMaster(t *testing.T) {
	o := openPatchedV2S1(t, "<Cell N='PinY' V='9'/></Shape>",
		"<Cell N='PinY' V='9'/><Section N='Character'><Row IX='0'><Cell N='Style' V='2'/></Row></Section><Text><cp IX='0'/>Process\n</Text></Shape>")
	if o.HTML != "<p><i>Process</i></p>" {
		t.Errorf("html = %q, want <p><i>Process</i></p>", o.HTML)
	}
}

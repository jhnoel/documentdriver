package ops_test

import (
	"encoding/json"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// textBlockOmitted returns the text_block of object id of page0 of
// the drawing at path as read --detail full shows it, and the reasons
// read gives for text_block.box in omitted.
func textBlockOmitted(t *testing.T, path, id string) (string, []string) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	out, err := read.Page(data, "BASE", "page0", read.Options{Detail: "full"})
	if err != nil {
		t.Fatal(err)
	}
	var page struct {
		Objects []struct {
			ID        string          `json:"id"`
			TextBlock json.RawMessage `json:"text_block"`
			Omitted   []struct {
				Prop   string `json:"prop"`
				Reason string `json:"reason"`
			} `json:"omitted"`
		} `json:"objects"`
	}
	if err := json.Unmarshal(out, &page); err != nil {
		t.Fatal(err)
	}
	for _, o := range page.Objects {
		if o.ID != id {
			continue
		}
		var reasons []string
		for _, om := range o.Omitted {
			if om.Prop == "text_block.box" {
				reasons = append(reasons, om.Reason)
			}
		}
		return string(o.TextBlock), reasons
	}
	t.Fatalf("%s: no %s", path, id)
	return "", nil
}

// TestTextBlockBoxUnparsable checks a text block whose TxtWidth holds a
// formula vsdx does not evaluate and no value (V="" with
// F="TEXTWIDTH(TheText)", as the Lucidchart exports in the corpus
// store it; Visio computes it on open): read leaves box out with
// text_block.box "not a number" in omitted instead of taking the
// shape's Width for it (a negative width on github260.vsdx s12, which
// object.set refused), and read's text_block sent back writes nothing.
// The patched V1 rectangle is 1 in wide, so the old read showed a box
// 72 pt wide.
func TestTextBlockBoxUnparsable(t *testing.T) {
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {
			"<Cell N='ResizeMode' V='0'/>",
			"<Cell N='ResizeMode' V='0'/><Cell N='TxtWidth' V='' F='TEXTWIDTH(TheText)'/><Cell N='TxtLocPinX' V='0.267' F='TxtWidth*0.5'/><Cell N='VerticalAlign' V='1'/>",
		},
	})
	tb, reasons := textBlockOmitted(t, src, "page0/s1")
	if strings.Contains(tb, `"box"`) || len(reasons) != 1 || reasons[0] != "not a number" {
		t.Fatalf("text_block = %s, omitted text_block.box %q, want no box and one not a number", tb, reasons)
	}
	if _, changed := refusalOut(t, src, `{"ops":[{"op":"object.set","at":"page0/s1","text_block":`+tb+`}]}`); len(changed) != 0 {
		t.Errorf("writing back read's text_block %s: changed = %v, want none", tb, changed)
	}
}

// TestTextBlockBoxUnparsableCorpus checks the corpus case of
// TestTextBlockBoxUnparsable: apache-poi github260.vsdx s12, a
// Lucidchart connector with a negative Width and TxtWidth
// TEXTWIDTH(TheText) with no value, shows no text_block box (it showed
// [250.35, 213.99, -36.98, 8.4]), and its text_block and every other
// member read shows sent back writes nothing.
func TestTextBlockBoxUnparsableCorpus(t *testing.T) {
	src := corpusFile(t, "apache-poi/test-data/diagram/github260.vsdx")
	tb, reasons := textBlockOmitted(t, src, "page0/s12")
	if strings.Contains(tb, `"box"`) || len(reasons) != 1 {
		t.Fatalf("text_block = %s, omitted text_block.box %q, want no box and one reason", tb, reasons)
	}
	if _, changed := refusalOut(t, src, `{"ops":[{"op":"object.set","at":"page0/s12","text_block":`+tb+`}]}`); len(changed) != 0 {
		t.Errorf("writing back read's text_block %s: changed = %v, want none", tb, changed)
	}
}

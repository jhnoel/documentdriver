package ops_test

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// The rows of ruling B90 (task T70b): text.set makes the effective
// format what the html says, a field the html leaves out meaning the
// shape's text style value, and writes a local cell only where the
// wanted value differs from what the shape shows without one. That
// Visio reads a local row holding one cell over a master row this way
// is the format's per-cell inheritance as the design uses it: Visio
// unconfirmed. V2's s1 shows master2 shape 5's text, whose Character
// row 0 stores Style 2 (italic); its text style chain (3, 6, 0) gives
// Calibri, colour 0, Style 0, 12 pt and HorzAlign 1.

// b90Master1 is the master shape's Character row 0 of V2's master1.xml,
// which the rows patch.
const b90Master1 = "<Section N='Character'><Row IX='0'><Cell N='Style' V='2'/></Row></Section>"

// b90Patched returns V2 with master1.xml's Character row 0 replaced by
// row (and, when doc is set, document.xml patched by it).
func b90Patched(t *testing.T, row string, doc [2]string) string {
	t.Helper()
	edits := map[string][2]string{"visio/masters/master1.xml": {b90Master1, row}}
	if doc[0] != "" {
		edits["visio/document.xml"] = doc
	}
	return vsdxtest.Patched(t, "v2-master", edits)
}

// b90Set applies text.set of html at page0/s1 to the drawing at src
// and returns the output bytes (nil when nothing was written) and the
// result's parts.
func b90Set(t *testing.T, src, html string) ([]byte, []string) {
	t.Helper()
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := apply.Run(src, textSetPlan("page0/s1", html), apply.Options{Out: out})
	if err != nil {
		t.Fatalf("text.set %s: %v", html, err)
	}
	data, err := os.ReadFile(out)
	if errors.Is(err, os.ErrNotExist) {
		return nil, res.Parts
	}
	if err != nil {
		t.Fatal(err)
	}
	return data, res.Parts
}

// b90OwnCells returns the cells of section on page0/s1 of data that
// hold a value of their own (no F="Inh"), keyed "row/cell".
func b90OwnCells(t *testing.T, data []byte, section string) map[string]string {
	t.Helper()
	out := map[string]string{}
	shape := textSetShapeNode(t, data, 1)
	for c := range shape.ElementsSeq() {
		if n, _ := c.Attr("N"); c.Local() != vsd.ElemSection || n != section {
			continue
		}
		for r := range c.ElementsSeq() {
			ix, _ := r.Attr("IX")
			for cell := range r.ElementsSeq() {
				if f, _ := cell.Attr("F"); f == vsd.FormulaInherited {
					continue
				}
				name, _ := cell.Attr("N")
				v, _ := cell.Attr("V")
				out[ix+"/"+name] = v
			}
		}
	}
	return out
}

// b90Check fails the test unless data's page0/s1 reads back html and
// holds exactly the own Character and Paragraph cells given.
func b90Check(t *testing.T, data []byte, html string, char, para map[string]string) {
	t.Helper()
	if data == nil {
		t.Fatal("nothing written")
	}
	if got, _ := textSetObject(t, data, "page0", "page0/s1")["html"].(string); got != html {
		t.Errorf("read html = %q, want %q", got, html)
	}
	if got := b90OwnCells(t, data, vsd.SectionCharacter); !maps.Equal(got, char) {
		t.Errorf("own Character cells = %v, want %v", got, char)
	}
	if got := b90OwnCells(t, data, vsd.SectionParagraph); !maps.Equal(got, para) {
		t.Errorf("own Paragraph cells = %v, want %v", got, para)
	}
}

// TestTextSetB90Plain is the row: V2 s1, text.set `<p>Law 1</p>` reads
// back `<p>Law 1</p>`, with local Character row 0 Style 0 the only cell
// with a value of its own (the master's italic turned off).
func TestTextSetB90Plain(t *testing.T) {
	data, _ := b90Set(t, vsdxtest.Fixture(t, "v2-master"), "<p>Law 1</p>")
	b90Check(t, data, "<p>Law 1</p>", map[string]string{"0/Style": "0"}, map[string]string{})
}

// TestTextSetB90Italic is the row: the same shape, `<p><i>Law 1</i></p>`
// writes local Text only (no Character or Paragraph section) and reads
// back `<p><i>Law 1</i></p>`.
func TestTextSetB90Italic(t *testing.T) {
	data, _ := b90Set(t, vsdxtest.Fixture(t, "v2-master"), "<p><i>Law 1</i></p>")
	b90Check(t, data, "<p><i>Law 1</i></p>", map[string]string{}, map[string]string{})
	if rows := textSetSectionRows(t, data, 1, vsd.SectionCharacter); len(rows) != 0 {
		t.Errorf("Character rows = %v, want no section (local Text only)", rows)
	}
	if got := textSetText(t, data, 1); got != "<Text><cp IX='0'/>Law 1\n</Text>" {
		t.Errorf("local Text = %q", got)
	}
}

// TestTextSetB90StyleBits is the rows: master Style 3 (bold, italic)
// with `<p><b>x</b></p>` writes Style 1; master Style 10 (italic, small
// caps) with plain html writes Style 8 (bits 1, 2 and 4 as the html
// says, every other bit kept).
func TestTextSetB90StyleBits(t *testing.T) {
	for _, tc := range []struct {
		master, html, read, style string
	}{
		{"3", "<p><b>x</b></p>", "<p><b>x</b></p>", "1"},
		{"10", "<p>x</p>", "<p>x</p>", "8"},
	} {
		src := b90Patched(t, "<Section N='Character'><Row IX='0'><Cell N='Style' V='"+tc.master+"'/></Row></Section>", [2]string{})
		data, _ := b90Set(t, src, tc.html)
		b90Check(t, data, tc.read, map[string]string{"0/Style": tc.style}, map[string]string{})
	}
}

// TestTextSetB90Size is the row: master Size 10 pt under a style of
// 12 pt, html without a size writes a local Size holding the style's
// stored string, and read shows no size.
func TestTextSetB90Size(t *testing.T) {
	src := b90Patched(t, "<Section N='Character'><Row IX='0'><Cell N='Style' V='2'/><Cell N='Size' V='0.1388888888888889'/></Row></Section>", [2]string{})
	data, _ := b90Set(t, src, "<p><i>x</i></p>")
	b90Check(t, data, "<p><i>x</i></p>", map[string]string{"0/Size": "0.1666666666666667"}, map[string]string{})
}

// TestTextSetB90Align is the row: master HorzAlign 1 under a style of
// 0, html without text-align writes local HorzAlign 0.
func TestTextSetB90Align(t *testing.T) {
	src := b90Patched(t, b90Master1+"<Section N='Paragraph'><Row IX='0'><Cell N='HorzAlign' V='1'/></Row></Section>",
		[2]string{"<Cell N='HorzAlign' V='1'/>", "<Cell N='HorzAlign' V='0'/>"})
	data, _ := b90Set(t, src, "<p><i>x</i></p>")
	b90Check(t, data, "<p><i>x</i></p>", map[string]string{}, map[string]string{"0/HorzAlign": "0"})
}

// TestTextSetB90NoStyleValue is the row: a field the style chain has
// no value for (Font, removed from style 0) that the master supplies
// (Arial), left out of the html, is invalid_operation at ops[0].html
// naming the field; read shows that field.
func TestTextSetB90NoStyleValue(t *testing.T) {
	src := b90Patched(t, "<Section N='Character'><Row IX='0'><Cell N='Font' V='Arial'/><Cell N='Style' V='2'/></Row></Section>",
		[2]string{"<Cell N='Font' V='Calibri'/>", ""})
	in, err := os.ReadFile(src)
	if err != nil {
		t.Fatal(err)
	}
	if got, _ := textSetObject(t, in, "page0", "page0/s1")["html"].(string); !strings.Contains(got, "font-family:'Arial'") {
		t.Errorf("read html = %q, want the master's font shown", got)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	_, err = apply.Run(src, textSetPlan("page0/s1", "<p><i>x</i></p>"), apply.Options{Out: out})
	var ce *cli.Error
	if !errors.As(err, &ce) {
		t.Fatalf("error %v, want *cli.Error", err)
	}
	if ce.Code != cli.CodeInvalidOperation || ce.Path != "ops[0].html" || ce.Detail != "the text's style gives no font; state one" {
		t.Errorf("got %s at %q: %q, want invalid_operation at ops[0].html naming the font", ce.Code, ce.Path, ce.Detail)
	}
}

// TestTextSetB90OffForm is the row: an off form sent explicitly
// (`font-style:normal`) writes the same cells as leaving it out.
func TestTextSetB90OffForm(t *testing.T) {
	src := vsdxtest.Fixture(t, "v2-master")
	plain, _ := b90Set(t, src, "<p>Law 1</p>")
	off, _ := b90Set(t, src, `<p><span style="font-style:normal">Law 1</span></p>`)
	for _, sec := range []string{vsd.SectionCharacter, vsd.SectionParagraph} {
		if a, b := b90OwnCells(t, plain, sec), b90OwnCells(t, off, sec); !maps.Equal(a, b) {
			t.Errorf("%s own cells: plain %v, off form %v", sec, a, b)
		}
		if a, b := textSetSectionRows(t, plain, 1, sec), textSetSectionRows(t, off, 1, sec); !slices.Equal(a, b) {
			t.Errorf("%s rows: plain %v, off form %v", sec, a, b)
		}
	}
}

// TestTextSetB90Back is the rows: plain then read's original html in
// one plan writes nothing (R2); on the saved output of the plain set,
// read's original html puts the Style cell back in its inherited form
// and reads `<p><i>Process</i></p>`.
func TestTextSetB90Back(t *testing.T) {
	src := vsdxtest.Fixture(t, "v2-master")
	p := &ops.Plan{Ops: []ops.Spec{
		&ops.TextSetSpec{At: "page0/s1", HTML: "<p>Law 1</p>"},
		&ops.TextSetSpec{At: "page0/s1", HTML: "<p><i>Process</i></p>"},
	}}
	if parts, _ := replaceBackPage(t, src, p); len(parts) != 0 {
		t.Errorf("plain and back wrote %v, want nothing", parts)
	}
	plain, _ := b90Set(t, src, "<p>Law 1</p>")
	saved := filepath.Join(t.TempDir(), "saved.vsdx")
	if err := os.WriteFile(saved, plain, 0o600); err != nil {
		t.Fatal(err)
	}
	data, _ := b90Set(t, saved, "<p><i>Process</i></p>")
	b90Check(t, data, "<p><i>Process</i></p>", map[string]string{}, map[string]string{})
}

// TestTextSetB90V2Identity is the rows for V2 s1: read's html sent back
// writes nothing, and with only the words changed writes the Text and
// no Character or Paragraph section.
func TestTextSetB90V2Identity(t *testing.T) {
	src := vsdxtest.Fixture(t, "v2-master")
	if data, parts := b90Set(t, src, "<p><i>Process</i></p>"); data != nil || len(parts) != 0 {
		t.Errorf("read's html wrote %v, want nothing", parts)
	}
	data, _ := b90Set(t, src, "<p><i>Prozess</i></p>")
	b90Check(t, data, "<p><i>Prozess</i></p>", map[string]string{}, map[string]string{})
	for _, sec := range []string{vsd.SectionCharacter, vsd.SectionParagraph} {
		if rows := textSetSectionRows(t, data, 1, sec); len(rows) != 0 {
			t.Errorf("%s rows = %v, want none", sec, rows)
		}
	}
}

// TestTextSetB90BulletOff is the Bullet cell of B90's written cells:
// master Bullet 1 under a style of 0, html without a bullet writes a
// local Bullet 0 (html cannot state "no bullet"; the writer's
// ParaFormat.BulletOff), and reads back without one.
func TestTextSetB90BulletOff(t *testing.T) {
	src := b90Patched(t, b90Master1+"<Section N='Paragraph'><Row IX='0'><Cell N='Bullet' V='1'/></Row></Section>", [2]string{})
	data, _ := b90Set(t, src, "<p><i>x</i></p>")
	b90Check(t, data, "<p><i>x</i></p>", map[string]string{}, map[string]string{"0/Bullet": "0"})
}

// TestTextSetB90StyleEqualInherited is D9 under B90: master Style 10
// (italic, small caps) with `<p><i>x</i><b>y</b></p>` (two rows, so the
// rows are written) wants 10 on row 0, what the shape shows there
// without a local cell, so row 0's Style gets no value of its own (the
// non-format bit 8 counts in that comparison); row 1, which nothing
// below stores past the style's row 0 (Style 0), gets Style 1.
func TestTextSetB90StyleEqualInherited(t *testing.T) {
	src := b90Patched(t, "<Section N='Character'><Row IX='0'><Cell N='Style' V='10'/></Row></Section>", [2]string{})
	data, _ := b90Set(t, src, "<p><i>x</i><b>y</b></p>")
	b90Check(t, data, "<p><i>x</i><b>y</b></p>", map[string]string{"1/Style": "1"}, map[string]string{})
}

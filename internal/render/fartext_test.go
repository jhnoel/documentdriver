package render

import (
	"bytes"
	"image"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// TestRasteriseFarText checks that text far off the page on any side
// changes no pixel and that its glyphs give no outline, while a glyph
// just past an edge still does.
func TestRasteriseFarText(t *testing.T) {
	line := func(x, y float64) Item {
		return Item{Kind: TextItem, Text: &TextLine{Frame: geom.Identity, X: x, Y: y, Anchor: "start", Spans: []Span{{Text: "Vag", Family: "Arial", Size: 20, Color: "#000000"}}}}
	}
	draw := func(items ...Item) []uint8 {
		img, notes, err := Rasterise(&Scene{W: 40, H: 30, Background: "#FFFFFF", Groups: []Group{{Items: items}}}, 1)
		if err != nil || len(notes) > 0 {
			t.Fatalf("Rasterise: %v %v", err, notes)
		}
		return img.Pix
	}
	want := draw(line(-5, 20))
	if bytes.Equal(want, draw()) {
		t.Error("text over the left edge shows nothing")
	}
	got := draw(line(1e6, 20), line(-1e6, 20), line(-5, 20), line(4, 1e6), line(4, -1e6))
	if !bytes.Equal(got, want) {
		t.Error("text far off the page changes the picture")
	}
	c := &canvas{img: image.NewRGBA(image.Rect(0, 0, 40, 30))}
	f, g := glyphFor(faceClass("Arial"), false, false, 'V')
	for _, tc := range []struct {
		x, y float64
		kept bool
	}{{4, 20, true}, {45, 20, true}, {-25, 20, true}, {90, 20, false}, {-70, 20, false}, {4, 90, false}, {4, -40, false}} {
		m := geom.Affine{A: 0.01, D: -0.01, E: tc.x, F: tc.y}
		if kept := c.glyph(glyphKey{f, g}, m) != nil; kept != tc.kept {
			t.Errorf("glyph at (%v, %v) kept %v, want %v", tc.x, tc.y, kept, tc.kept)
		}
	}
}

package render

import (
	"bytes"
	"image"
	"image/color"
	"image/png"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// TestPictureKept checks that pictures drawn in turn each show their own
// pixels, and that the last one, or the note it gave, is reused for the
// same bytes and dropped for others.
func TestPictureKept(t *testing.T) {
	dot := func(v uint8) []byte {
		m := image.NewGray(image.Rect(0, 0, 1, 1))
		m.SetGray(0, 0, color.Gray{Y: v})
		var b bytes.Buffer
		if err := png.Encode(&b, m); err != nil {
			t.Fatal(err)
		}
		return b.Bytes()
	}
	c := &canvas{img: image.NewRGBA(image.Rect(0, 0, 4, 1)), scale: 1}
	for i, tc := range []struct {
		data []byte
		note string
		want uint8
		kept bool
	}{
		{dot(50), "", 50, false},
		{dot(50), "", 50, true},
		{dot(90), "", 90, false},
		{nil, "picture of type image/png not drawn (not PNG, JPEG or GIF)", 0, false},
	} {
		last := c.picSrc
		note := c.image(&Image{Frame: geom.Affine{A: 1, D: 1, E: float64(i)}, Type: "image/png", Data: tc.data})
		if note != tc.note {
			t.Errorf("picture %d: note %q, want %q", i, note, tc.note)
		}
		if got := c.img.RGBAAt(i, 0).R; got != tc.want {
			t.Errorf("picture %d: pixel %d, want %d", i, got, tc.want)
		}
		if kept := c.picSrc == last; kept != tc.kept {
			t.Errorf("picture %d: kept %v, want %v", i, kept, tc.kept)
		}
	}
}

package render

import (
	"bytes"
	"image"
	"image/jpeg"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// scansJPEG returns a gray progressive JPEG of side by side pixels, side
// at most 1024, whose n scans hold no coefficient but zero.
func scansJPEG(side, n int) []byte {
	b := []byte{0xff, 0xd8, 0xff, 0xdb, 0, 67, 0}
	b = append(b, bytes.Repeat([]byte{1}, 64)...)
	b = append(b, 0xff, 0xc2, 0, 11, 8, byte(side>>8), byte(side), byte(side>>8), byte(side), 1, 1, 0x22, 0)
	// One AC code, 0: a run of 2^14 and 14 more bits of ended blocks.
	b = append(b, 0xff, 0xc4, 0, 20, 0x10, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xe0)
	scan := []byte{0xff, 0xda, 0, 8, 1, 1, 0, 1, 63, 0, 0x7f, 0xff, 0}
	return append(append(b, bytes.Repeat(scan, n)...), 0xff, 0xd9)
}

// TestTooManyScans checks the bound on a JPEG's scanned blocks: a
// picture of 1024 by 1024 pixels has 16,384 blocks a scan, so 2,048
// scans are its most, and a small one may have more.
func TestTooManyScans(t *testing.T) {
	for _, tc := range []struct {
		side, scans int
		want        bool
	}{{1024, 10, false}, {1024, 2048, false}, {1024, 2049, true}, {16, 5000, false}} {
		if got := tooManyScans(scansJPEG(tc.side, tc.scans)); got != tc.want {
			t.Errorf("%d scans of side %d: %v, want %v", tc.scans, tc.side, got, tc.want)
		}
	}
	// Three components, 4:2:0: 6 blocks to an MCU of 16 by 16.
	seg := []byte{8, 0, 33, 0, 16, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1}
	var per [256]int64
	if n := frameUnits(seg, &per); n != 3 || per[1] != 4 || per[2] != 1 || per[3] != 1 {
		t.Errorf("frameUnits = %d, %v", n, per[1:4])
	}
	if _, err := jpeg.Decode(bytes.NewReader(scansJPEG(1024, 10))); err != nil {
		t.Errorf("the test's JPEG does not decode: %v", err)
	}
	draw := func(scans int) string {
		c := &canvas{img: image.NewRGBA(image.Rect(0, 0, 4, 4)), scale: 1}
		return c.image(&Image{Frame: geom.Scale(4, 4), Type: "image/jpeg", Data: scansJPEG(1024, scans)})
	}
	if n := draw(10); n != "" {
		t.Errorf("10 scans: note %q", n)
	}
	if n := draw(2049); !strings.HasPrefix(n, "picture not drawn: ") {
		t.Errorf("2049 scans: note %q", n)
	}
	for i := range scansJPEG(16, 2) {
		tooManyScans(scansJPEG(16, 2)[:i])
	}
}

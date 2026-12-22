package read

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestMediaReaderTotal checks that the pictures of one drawing share one
// allowance, each use counted, and that one that no longer fits is left
// out whole.
func TestMediaReaderTotal(t *testing.T) {
	pkg := vsdxtest.OpenPackage(t, "v15-foreign")
	const part = "/visio/media/image1.png"
	data, typ, ok := mediaReader(pkg, maxDrawingPictureBytes)(part)
	if !ok || len(data) == 0 || typ != "image/png" {
		t.Fatalf("%s: %d bytes, %q, %v", part, len(data), typ, ok)
	}
	media := mediaReader(pkg, 2*len(data)+1)
	for i, want := range []bool{true, true, false} {
		if b, _, ok := media(part); ok != want || ok && len(b) != len(data) {
			t.Errorf("use %d: %d bytes, %v; want %v", i+1, len(b), ok, want)
		}
	}
}

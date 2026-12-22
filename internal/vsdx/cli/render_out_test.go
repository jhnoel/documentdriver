package vsdxcli

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestRenderOut checks that render replaces the file -o names: a link
// becomes the picture and the file it named stays as it was, and a
// folder that does not exist is an io error at --out.
func TestRenderOut(t *testing.T) {
	dir := t.TempDir()
	kept, out := filepath.Join(dir, "kept.txt"), filepath.Join(dir, "p.png")
	if err := os.WriteFile(kept, []byte("kept"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(kept, out); err != nil {
		t.Skip(err)
	}
	render := func(out string) (int, string) {
		var stdout, stderr bytes.Buffer
		code := run([]string{"render", vsdxtest.Fixture(t, "v1-minimal"), "--page", "page0", "--renderer", "svg", "-o", out}, &stdout, &stderr)
		return code, stderr.String()
	}
	if code, msg := render(out); code != 0 {
		t.Fatalf("render: exit %d: %s", code, msg)
	}
	if b, err := os.ReadFile(kept); err != nil || string(b) != "kept" {
		t.Errorf("the file the link named = %q, %v", b, err)
	}
	if st, err := os.Lstat(out); err != nil || !st.Mode().IsRegular() {
		t.Errorf("-o is no regular file: %v, %v", st, err)
	}
	if code, msg := render(filepath.Join(dir, "none", "p.png")); code != 1 || !strings.Contains(msg, `"code":"io","path":"--out"`) {
		t.Errorf("render into a missing folder: exit %d: %s", code, msg)
	}
}

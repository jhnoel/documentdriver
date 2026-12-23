//go:build unix

package vsdxcli

import (
	"crypto/sha256"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestMediaIntoAPipe checks that media writes into a named pipe a link
// given as -o names: its reader gets the whole image, and pipe and link
// stay what they were.
func TestMediaIntoAPipe(t *testing.T) {
	dir := t.TempDir()
	pipe, link := filepath.Join(dir, "pipe"), filepath.Join(dir, "link")
	if err := syscall.Mkfifo(pipe, 0o600); err != nil {
		t.Skip(err)
	}
	if err := os.Symlink(pipe, link); err != nil {
		t.Fatal(err)
	}
	read := make(chan []byte, 1)
	go func() {
		b, err := os.ReadFile(pipe)
		if err != nil {
			t.Error(err)
		}
		read <- b
	}()
	code, res, _ := runCLI(t, "media", vsdxtest.Fixture(t, "v18-jpeg"), "page0/s5", "-o", link)
	if code != 0 {
		t.Fatalf("media: exit %d", code)
	}
	select {
	case b := <-read:
		if sum := fmt.Sprintf(`"sha256":"%x"`, sha256.Sum256(b)); len(b) == 0 || !strings.Contains(res, sum) {
			t.Errorf("result %s does not match the %d bytes in the pipe", res, len(b))
		}
	case <-time.After(10 * time.Second):
		t.Fatal("nothing was written into the pipe")
	}
	for path, kind := range map[string]os.FileMode{pipe: os.ModeNamedPipe, link: os.ModeSymlink} {
		if st, err := os.Lstat(path); err != nil || st.Mode()&kind == 0 {
			t.Errorf("%s is now %v, %v", path, st, err)
		}
	}
	if entries, err := os.ReadDir(dir); err != nil || len(entries) != 2 {
		t.Errorf("the folder holds %v, %v", entries, err)
	}
}

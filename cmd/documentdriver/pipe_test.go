//go:build unix

package main

import (
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestOutIsAPipe checks that render (vsdx: pptx needs LibreOffice), apply
// and create write into a named pipe -o names, itself or through a link:
// its reader gets the whole document, whose hash is new_base, and pipe
// and link stay what they were.
func TestOutIsAPipe(t *testing.T) {
	files := fixtures(t)
	title := `"ops":[{"op":"document.set_properties","title":"T"}]}`
	plan := write(t, "plan.json", `{`+title)
	commands := map[string][]string{
		"docx create": {"docx", "create", write(t, "in.html", "<p>One</p>")},
		"xlsx create": {"xlsx", "create"},
		"vsdx create": {"vsdx", "create"},
		"docx apply":  {"docx", "apply", files["docx"], write(t, "direct.json", `{"change_mode":"direct",`+title)},
		"pptx apply":  {"pptx", "apply", files["pptx"], plan},
		"xlsx apply":  {"xlsx", "apply", files["xlsx"], plan},
		"vsdx apply":  {"vsdx", "apply", files["vsdx"], plan},
		"vsdx render": {"vsdx", "render", files["vsdx"], "--page", "page0", "--renderer", "svg"},
	}
	for name, args := range commands {
		for _, linked := range []bool{false, true} {
			t.Run(fmt.Sprintf("%s linked=%v", name, linked), func(t *testing.T) {
				intoPipe(t, args, linked)
			})
		}
	}
}

// intoPipe runs args with -o a new named pipe, or a link to one, and
// checks what its reader gets and what is there afterwards.
func intoPipe(t *testing.T, args []string, linked bool) {
	t.Helper()
	dir := t.TempDir()
	pipe := filepath.Join(dir, "pipe")
	if err := syscall.Mkfifo(pipe, 0o600); err != nil {
		t.Skip(err)
	}
	out, want := pipe, []string{"pipe"}
	if linked {
		out, want = filepath.Join(dir, "link"), []string{"link", "pipe"}
		if err := os.Symlink(pipe, out); err != nil {
			t.Fatal(err)
		}
	}
	read := make(chan []byte, 1)
	go func() {
		b, err := os.ReadFile(pipe)
		if err != nil {
			t.Error(err)
		}
		read <- b
	}()
	code, stdout, stderr := exec(append(args[:len(args):len(args)], "-o", out)...)
	if code != cli.ExitOK {
		t.Fatalf("exit %d: %s", code, stderr)
	}
	var got []byte
	select {
	case got = <-read:
	case <-time.After(10 * time.Second):
		t.Fatal("nothing was written into the pipe")
	}
	var res struct {
		Saved   string `json:"saved"`
		NewBase string `json:"new_base"`
	}
	if err := json.Unmarshal([]byte(stdout), &res); err != nil || res.Saved != out {
		t.Errorf("saved %q, %v; want %q", res.Saved, err, out)
	}
	start := "PK"
	if args[1] == "render" {
		start = "\x89PNG"
	} else if sum := fmt.Sprintf("sha256:%x", sha256.Sum256(got)); res.NewBase != sum {
		t.Errorf("new_base %s, want %s", res.NewBase, sum)
	}
	if !strings.HasPrefix(string(got), start) {
		t.Errorf("the pipe got %d bytes, not a whole file", len(got))
	}
	if st, err := os.Lstat(pipe); err != nil || st.Mode()&os.ModeNamedPipe == 0 {
		t.Errorf("the pipe is now %v, %v", st, err)
	}
	if st, err := os.Lstat(out); err != nil || (st.Mode()&os.ModeSymlink != 0) != linked {
		t.Errorf("-o is now %v, %v", st, err)
	}
	entries, err := os.ReadDir(dir)
	if err != nil || len(entries) != len(want) {
		t.Errorf("the folder holds %v, %v; want %v", entries, err, want)
	}
}

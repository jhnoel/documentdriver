package main

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestMalformedCoreProps (contract section 10): a deck whose
// docProps/core.xml is not well formed, or has another root, is read
// with its slides and a note that says what is wrong, and
// document.set_properties is unreadable_target saying it, with no
// internal error chain.
func TestMalformedCoreProps(t *testing.T) {
	dir := t.TempDir()
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	base := filepath.Join(dir, "base.pptx")
	var stdout, stderr bytes.Buffer
	if code := run([]string{"apply", testdeck.Minimal(t), plan, "-o", base}, &stdout, &stderr); code != 0 {
		t.Fatalf("set_properties: exit %d %s", code, stderr.String())
	}
	for _, out := range laws.MalformedCoreProps(t, run, base, plan) {
		if !strings.Contains(out, `"slide1"`) {
			t.Errorf("read does not show the slide: %s", out)
		}
	}
}

// TestUnreadablePartNotes (contract section 10): a deck whose slide
// master or layout is not well formed is read with notes that name the
// part and the line, without the tool's internal error chain.
func TestUnreadablePartNotes(t *testing.T) {
	for _, part := range []string{"ppt/slideMasters/slideMaster1.xml", "ppt/slideLayouts/slideLayout1.xml"} {
		in := testdeck.MinimalWith(t, map[string][]byte{part: []byte("<a>\n&bad;</a>")})
		for _, args := range [][]string{{"read", in}, {"read", in, "--slide", "slide1"}} {
			var stdout, stderr bytes.Buffer
			if code := run(args, &stdout, &stderr); code != 0 {
				t.Fatalf("%s %v: exit %d %s", part, args, code, stderr.String())
			}
			if p := laws.Unexplained(stdout.String()); p != "" {
				t.Errorf("%s %v: read carries %q: %s", part, args, p, stdout.String())
			}
			if !strings.Contains(stdout.String(), part+" is not well-formed XML (line 2: ") {
				t.Errorf("%s %v: no note says the part is not well formed: %s", part, args, stdout.String())
			}
		}
	}
}

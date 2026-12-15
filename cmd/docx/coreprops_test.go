package main

import (
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestMalformedCoreProps (contract section 10): a document whose
// docProps/core.xml cannot be read (not well formed, another root, or
// related but missing) or holds a bad date is read
// with its body and a note that says what is wrong, and
// document.set_properties is unreadable_target saying it (message in
// the agent's terms, detail what is wrong with the part), with no
// internal error chain; an op elsewhere applies and leaves the part's
// bytes alone.
func TestMalformedCoreProps(t *testing.T) {
	dir := t.TempDir()
	html := filepath.Join(dir, "body.html")
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(html, []byte("<p>Hello body</p>"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(plan, []byte(`{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	other := filepath.Join(dir, "other.json")
	if err := os.WriteFile(other, []byte(`{"change_mode":"direct","ops":[{"op":"document.set_even_odd_headers","even_and_odd":true}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	made, base := filepath.Join(dir, "made.docx"), filepath.Join(dir, "base.docx")
	if code, _, errs := runCLI(t, "create", html, "-o", made); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	if code, _, errs := runCLI(t, "apply", made, plan, "-o", base); code != 0 {
		t.Fatalf("set_properties: exit %d %+v", code, errs)
	}
	cmd := func(args []string, stdout, stderr io.Writer) int { return run(args, stdout, stderr, options()) }
	for _, out := range laws.MalformedCoreProps(t, cmd, base, plan, other) {
		if !strings.Contains(out, "Hello body") {
			t.Errorf("read does not show the body: %s", out)
		}
	}
}

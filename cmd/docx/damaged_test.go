package main

import (
	"io"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestDamagedMemberSave (contract sections 2 and 10): a zip member no
// operation reads is copied through when only its checksum is wrong,
// and a save that cannot copy it is invalid_document naming it, not io.
func TestDamagedMemberSave(t *testing.T) {
	dir := t.TempDir()
	html := filepath.Join(dir, "body.html")
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(html, []byte("<p>Hello body</p>"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(plan, []byte(`{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	made := filepath.Join(dir, "made.docx")
	if code, _, errs := runCLI(t, "create", html, "-o", made); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	cmd := func(args []string, stdout, stderr io.Writer) int { return run(args, stdout, stderr, options()) }
	laws.DamagedMemberSave(t, cmd, made, plan, "word/settings.xml")
}

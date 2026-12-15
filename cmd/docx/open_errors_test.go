package main

import (
	"io"
	"os"
	"path/filepath"
	"regexp"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// docxFiles writes the files the open tests use into a new temporary
// directory: a document made by create from one paragraph ("Hello
// body", with no core properties part), a direct plan that edits that
// paragraph's text and registers no part, and a direct plan of
// document.set_properties, which must add the core properties part.
// It returns their paths and the command line as a laws.CLI.
func docxFiles(t *testing.T) (base, edit, register string, cmd laws.CLI) {
	t.Helper()
	dir := t.TempDir()
	html := filepath.Join(dir, "body.html")
	base, edit, register = filepath.Join(dir, "base.docx"), filepath.Join(dir, "edit.json"), filepath.Join(dir, "register.json")
	if err := os.WriteFile(html, []byte("<p>Hello body</p>"), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := runCLI(t, "create", html, "-o", base); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	code, out, errs := runCLI(t, "read", base)
	id := regexp.MustCompile(`<p id=\\"([0-9A-F]{8})\\"`).FindStringSubmatch(out)
	if code != 0 || id == nil {
		t.Fatalf("read: exit %d %+v %s", code, errs, out)
	}
	for path, body := range map[string]string{
		edit:     `{"change_mode":"direct","ops":[{"op":"text.replace","at":"` + id[1] + `","select":"Hello","with":"Howdy"}]}`,
		register: `{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"T"}]}`,
	} {
		if err := os.WriteFile(path, []byte(body), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	cmd = func(args []string, stdout, stderr io.Writer) int { return run(args, stdout, stderr, options()) }
	return base, edit, register, cmd
}

// TestOpenFailures (rules R7, A8, A9): every way a file fails to open
// as a Word document is invalid_document from read and apply, in opc's
// words, which the four tools share: not a zip, an OLE compound file,
// a safety limit, package relationships that are not well formed, and a
// document part that is not related, missing, not well formed or under
// another root (rulings B67, C-batch3-2 and 3). No message carries an
// internal error chain or the file's directory.
func TestOpenFailures(t *testing.T) {
	base, edit, _, cmd := docxFiles(t)
	laws.OpenFailures(t, cmd, edit, append(laws.PackageCases(t, ".docx"), laws.MainPartCases(t, base, "word/document.xml", "document", "document")...))
}

// TestContentTypesDefects (rules R7, C6): a document whose content
// types stream is missing, truncated or under another root is read
// with a note, an edit that registers no part applies and copies the
// stream through, and document.set_properties, which must add the core
// properties part, is unreadable_target at ops[0].
func TestContentTypesDefects(t *testing.T) {
	base, edit, register, cmd := docxFiles(t)
	laws.ContentTypesDefects(t, cmd, base, edit, register)
}

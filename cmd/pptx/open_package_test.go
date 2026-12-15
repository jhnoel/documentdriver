package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// relsWith is a package relationships part whose one relationship is
// officeDocument to target.
func relsWith(target string) []byte {
	return []byte(`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="` + target + `"/></Relationships>`)
}

// manyEntries writes a zip of n tiny members to a file in dir and
// returns its path.
func manyEntries(t *testing.T, n int) string {
	t.Helper()
	ms := make([]opc.ZipMember, n)
	for i := range ms {
		ms[i] = opc.ZipMember{Name: fmt.Sprintf("x/%d.xml", i), Body: "<a/>"}
	}
	b, err := opc.BuildZip(ms...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "many.pptx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// rawFile writes data to a file in a fresh directory and returns its path.
func rawFile(t *testing.T, data []byte) string {
	t.Helper()
	path := filepath.Join(t.TempDir(), "deck.pptx")
	if err := os.WriteFile(path, data, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// internalChains are the starts of the engine's Go error chains, which
// an agent never sees in an open failure.
var internalChains = []string{"model:", "opc:", "pptx:", "zip:", "edit:", "render:", "tree:", "xml: line", "(offset "}

// TestOpenFailuresSayWhatIsWrong: every way a file fails to open as a
// deck (not a zip, an OLE compound file, no presentation relationship,
// a presentation part that is missing, not well formed or under another
// root, a safety limit) is invalid_document from read, read --slide,
// apply and render, with a message naming what is wrong in package
// terms and without an internal error chain or the file's directory.
func TestOpenFailuresSayWhatIsWrong(t *testing.T) {
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"object.move","at":"slide1/s2","dx":1}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	compound := append([]byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}, make([]byte, 504)...)
	deep := strings.Repeat("<a>", 600) + strings.Repeat("</a>", 600)
	for _, c := range []struct {
		name, in, want string
	}{
		{"not a zip", rawFile(t, []byte("not a zip")), "the file is not a zip package"},
		{"OLE compound file", rawFile(t, compound), "the file is an OLE compound file (a legacy .ppt, or an encrypted or password-protected deck), not a zip package"},
		{"no presentation relationship", testdeck.MinimalWith(t, map[string][]byte{"_rels/.rels": []byte(`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>`)}), "the package has no presentation part"},
		{"external presentation relationship", testdeck.MinimalWith(t, map[string][]byte{"_rels/.rels": []byte(`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="http://example.com/p.xml" TargetMode="External"/></Relationships>`)}), "the package has no presentation part"},
		{"presentation part missing", testdeck.MinimalWith(t, map[string][]byte{"_rels/.rels": relsWith("ppt/missing.xml")}), "the package has no presentation part: its relationship names ppt/missing.xml, which is not in the package"},
		{"package relationships not well formed", testdeck.MinimalWith(t, map[string][]byte{"_rels/.rels": []byte(`<Relationships`)}), "_rels/.rels is not well-formed XML (line 1: "},
		{"presentation not well formed", testdeck.MinimalWith(t, map[string][]byte{"ppt/presentation.xml": []byte(`<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">`)}), "ppt/presentation.xml is not well-formed XML (line 1: "},
		{"presentation too deep", testdeck.MinimalWith(t, map[string][]byte{"ppt/presentation.xml": []byte(deep)}), "ppt/presentation.xml is not well-formed XML (line 1: "},
		{"presentation under another root", testdeck.MinimalWith(t, map[string][]byte{"ppt/presentation.xml": []byte(`<Other xmlns="x"/>`)}), "ppt/presentation.xml has no presentation root"},
		{"too many entries", manyEntries(t, 20001), "the package exceeds a safety limit: 20001 zip entries (limit 20000)"},
	} {
		dir := filepath.Dir(c.in)
		for _, args := range [][]string{
			{"read", c.in},
			{"read", c.in, "--slide", "slide1"},
			{"apply", c.in, plan, "--dry-run"},
			{"render", c.in, "--slide", "slide1", "-o", filepath.Join(t.TempDir(), "x.png")},
		} {
			code, errs := runErr(t, args...)
			if code != 1 || len(errs) != 1 {
				t.Errorf("%s: %s: exit %d %+v", c.name, args[0], code, errs)
				continue
			}
			e := errs[0]
			text := e.Message + " " + e.Detail
			bad := ""
			for _, p := range internalChains {
				if strings.Contains(text, p) {
					bad = p
				}
			}
			if strings.Contains(text, dir) {
				bad = dir
			}
			if e.Code != cli.CodeInvalidDocument || e.Path != "" || !strings.Contains(e.Message, c.want) || bad != "" {
				t.Errorf("%s: %v: %s %q %q, want invalid_document saying %q (internal: %q)", c.name, args[0], e.Code, e.Message, e.Detail, c.want, bad)
			}
		}
	}
}

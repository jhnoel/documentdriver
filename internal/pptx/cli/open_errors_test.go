package pptxcli

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestOpenErrorsSayWhatIsWrong: a file that is not a zip package (an
// OLE compound file, as apache-poi 58616.xlsx, a legacy or encrypted
// workbook; random bytes) is invalid_document from read and apply, and
// the message and detail say what is wrong without the tool's internal
// error chain or the file's directory, whether the caller gave a
// relative or an absolute path.
func TestOpenErrorsSayWhatIsWrong(t *testing.T) {
	dir := t.TempDir()
	compound := append([]byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}, make([]byte, 504)...)
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	t.Chdir(dir)
	for name, c := range map[string]struct {
		data []byte
		want string
	}{
		"compound.pptx": {compound, "OLE compound file"},
		"noise.pptx":    {[]byte("not a package at all"), "not a zip package"},
	} {
		if err := os.WriteFile(filepath.Join(dir, name), c.data, 0o600); err != nil {
			t.Fatal(err)
		}
		for _, path := range []string{name, filepath.Join(dir, name)} {
			for _, args := range [][]string{{"read", path}, {"apply", path, plan, "--dry-run"}} {
				var stdout, stderr bytes.Buffer
				code := run(args, &stdout, &stderr)
				var v struct {
					Errors []struct{ Code, Message, Detail string } `json:"errors"`
				}
				if err := json.Unmarshal(stderr.Bytes(), &v); err != nil || code != 1 || len(v.Errors) != 1 {
					t.Fatalf("%v: exit %d %s", args, code, stderr.String())
				}
				e := v.Errors[0]
				text := e.Message + " " + e.Detail
				if e.Code != "invalid_document" || !strings.Contains(text, c.want) || strings.Contains(text, "opc:") || strings.Contains(text, "zip:") || strings.Contains(text, dir) {
					t.Errorf("%v: %+v", args, e)
				}
			}
		}
	}
}

// TestOpenFailures (rules R7, A8, A9): every way a file fails to open
// as a deck is invalid_document from read, read --slide, apply and
// render, in opc's words, which the four tools share: not a zip, an OLE
// compound file, a safety limit, and a presentation part that is not
// related, missing, not well formed or under another root; also the
// pptx-only cases below. No message carries an internal error chain or
// the file's directory.
func TestOpenFailures(t *testing.T) {
	dir := t.TempDir()
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"object.move","at":"slide1/s2","dx":1}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	const relsNS = `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">`
	deep := strings.Repeat("<a>", 600) + strings.Repeat("</a>", 600)
	cases := append(laws.PackageCases(t, ".pptx"), laws.MainPartCases(t, testdeck.Minimal(t), "ppt/presentation.xml", "presentation", "presentation")...)
	cases = append(cases,
		laws.OpenCase{Name: "external presentation relationship", In: testdeck.MinimalWith(t, map[string][]byte{"_rels/.rels": []byte(relsNS + `<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="http://example.com/p.xml" TargetMode="External"/></Relationships>`)}), Message: "the package has no presentation part"},
		laws.OpenCase{Name: "package relationships not well formed", In: testdeck.MinimalWith(t, map[string][]byte{"_rels/.rels": []byte(`<Relationships`)}), Message: "_rels/.rels is not well-formed XML (line 1: ", Prefix: true},
		laws.OpenCase{Name: "presentation too deep", In: testdeck.MinimalWith(t, map[string][]byte{"ppt/presentation.xml": []byte(deep)}), Message: "ppt/presentation.xml is not well-formed XML (line 1: ", Prefix: true},
	)
	laws.OpenFailures(t, run, plan, cases)
	for _, c := range cases {
		for _, args := range [][]string{
			{"read", c.In, "--slide", "slide1"},
			{"render", c.In, "--slide", "slide1", "-o", filepath.Join(dir, "x.png")},
		} {
			code, errs := runErr(t, args...)
			if code != 1 || len(errs) != 1 {
				t.Errorf("%s: %v: exit %d %+v", c.Name, args[0], code, errs)
				continue
			}
			e := errs[0]
			match := e.Message == c.Message || c.Prefix && strings.HasPrefix(e.Message, c.Message)
			if e.Code != cli.CodeInvalidDocument || e.Path != "" || !match || laws.Unexplained(e.Message+" "+e.Detail) != "" || strings.Contains(e.Message+e.Detail, filepath.Dir(c.In)) {
				t.Errorf("%s: %s %s: %s %q %q, want invalid_document %q", c.Name, args[0], args[len(args)-1], e.Code, e.Message, e.Detail, c.Message)
			}
		}
	}
}

// TestContentTypesDefects (rules R7, C6): a deck whose content types
// stream is missing, truncated or under another root is read with a
// note, an edit that registers no part applies and copies the stream
// through, and document.set_properties, which must add the core
// properties part, is unreadable_target at ops[0].
func TestContentTypesDefects(t *testing.T) {
	dir := t.TempDir()
	edit, register := filepath.Join(dir, "edit.json"), filepath.Join(dir, "register.json")
	if err := os.WriteFile(edit, []byte(`{"ops":[{"op":"object.move","at":"slide1/s2","dx":1}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(register, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	laws.ContentTypesDefects(t, run, testdeck.Minimal(t), edit, register)
}

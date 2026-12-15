package laws

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// OpenCase is one file a tool cannot open (contract section 10, rule
// R7): read and apply both give one invalid_document error, with no
// path, whose message is Message.
type OpenCase struct {
	// Name names the row.
	Name string
	// In is the file's path.
	In string
	// Message is the whole message, or its start when Prefix is set
	// (a tokenizer's words follow).
	Message string
	// Prefix makes Message the start of the message.
	Prefix bool
}

// toolPrefixes are the Go package prefixes of the four tools' own
// error chains, which no open failure carries (rule R6).
var toolPrefixes = []string{"model:", "vsdx:", "pptx:", "docx:", "xlsx:", "read:", "apply:"}

// PackageCases returns the open failures the four tools word alike,
// as files named with extension ext (".docx", ...) in a new temporary
// directory: a text file, an OLE compound file (a legacy binary or an
// encrypted file) and a zip of 20,001 entries. The messages are opc's
// Explain texts.
func PackageCases(t testing.TB, ext string) []OpenCase {
	t.Helper()
	dir := t.TempDir()
	write := func(name string, b []byte) string {
		path := filepath.Join(dir, name+ext)
		if err := os.WriteFile(path, b, 0o600); err != nil {
			t.Fatal(err)
		}
		return path
	}
	ms := make([]opc.ZipMember, 20001)
	for i := range ms {
		ms[i] = opc.ZipMember{Name: fmt.Sprintf("x/%d.xml", i), Body: "<a/>"}
	}
	many, err := opc.BuildZip(ms...)
	if err != nil {
		t.Fatal(err)
	}
	compound := append([]byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}, make([]byte, 504)...)
	return []OpenCase{
		{Name: "text file", In: write("text", []byte("not a package, just text\n")), Message: "the file is not a zip package"},
		{Name: "OLE compound file", In: write("compound", compound), Message: "the file is not a zip package but an OLE compound file: a legacy binary Office file, or an encrypted or password-protected one"},
		{Name: "20,001 entries", In: write("many", many), Message: "the package exceeds a safety limit: 20001 zip entries (limit 20000)"},
	}
}

// MainPartCases returns the open failures of a main part (rule R7)
// for the package at src, whose main part is the zip member part,
// related from _rels/.rels, a kind part ("presentation", "Visio
// document", ...) with the root element root: no main relationship,
// the part missing, not well formed, and under another root, and package
// relationships that are not well formed (nothing then names the main
// part, rule R7), and package relationships that give the main
// relationship twice (it may be given once, ruling C-batch3-8).
func MainPartCases(t testing.TB, src, part, kind, root string) []OpenCase {
	t.Helper()
	const noRels = `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>`
	two, relName := twoMainRels(t, src, part)
	return []OpenCase{
		{Name: "no main relationship", In: WithParts(t, src, map[string]string{"_rels/.rels": noRels}), Message: "the package has no " + kind + " part"},
		{Name: "package relationships not well formed", In: WithParts(t, src, map[string]string{"_rels/.rels": "<Relationships"}), Message: "_rels/.rels is not well-formed XML (line ", Prefix: true},
		{Name: "two main relationships", In: WithParts(t, src, map[string]string{opc.PackageRelsName[1:]: two}), Message: "the package has 2 " + relName + " relationships; it may have one"},
		{Name: "main part missing", In: WithoutParts(t, src, part), Message: "the package has no " + kind + " part: its relationship names " + part + ", which is not in the package"},
		{Name: "main part not well formed", In: WithParts(t, src, map[string]string{part: "<a"}), Message: part + " is not well-formed XML (line 1: ", Prefix: true},
		{Name: "main part under another root", In: WithParts(t, src, map[string]string{part: "<x/>"}), Message: part + " has no " + root + " root"},
	}
}

// OpenFailures checks each case through a tool's command line: read of
// the file and a dry-run apply of plan (a plan file the tool accepts)
// exit 1 with one invalid_document error, with no path, whose message
// is the case's, and neither message nor detail holds an internal
// error prefix, a tool's package prefix or the file's directory.
func OpenFailures(t *testing.T, run CLI, plan string, cases []OpenCase) {
	t.Helper()
	for _, c := range cases {
		dir := filepath.Dir(c.In)
		for _, args := range [][]string{{"read", c.In}, {"apply", c.In, plan, "--dry-run"}} {
			var stdout, stderr bytes.Buffer
			code := run(args, &stdout, &stderr)
			var v struct {
				Errors []struct{ Code, Path, Message, Detail string } `json:"errors"`
			}
			if err := json.Unmarshal(stderr.Bytes(), &v); err != nil || code != 1 || len(v.Errors) != 1 {
				t.Errorf("%s: %s: exit %d %s", c.Name, args[0], code, stderr.String())
				continue
			}
			e := v.Errors[0]
			text := e.Message + " " + e.Detail
			bad := Unexplained(text)
			for _, p := range toolPrefixes {
				if strings.Contains(text, p) {
					bad = p
				}
			}
			if strings.Contains(text, dir) {
				bad = dir
			}
			match := e.Message == c.Message || c.Prefix && strings.HasPrefix(e.Message, c.Message)
			if e.Code != "invalid_document" || e.Path != "" || !match || bad != "" {
				t.Errorf("%s: %s: %s at %q: %q (detail %q), want invalid_document %q (carries %q)", c.Name, args[0], e.Code, e.Path, e.Message, e.Detail, c.Message, bad)
			}
		}
	}
}

// ContentTypesDefects checks rule R7 and contract section 10 for a
// content types stream that is missing, truncated or under another
// root, in a copy of the package at src: read exits 0 with a note at
// [Content_Types].xml; apply of edit (a plan file whose operations
// register no part) exits 0 and leaves the stream's bytes as they were
// (absent stays absent); and a dry-run apply of register (a plan file
// holding one operation that must register a part) is
// unreadable_target at ops[0]. No note or error carries an internal
// error prefix.
func ContentTypesDefects(t *testing.T, run CLI, src, edit, register string) {
	t.Helper()
	parts, err := Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	ct := string(parts[opc.ContentTypesName])
	for _, c := range []struct{ name, in string }{
		{"missing", WithoutParts(t, src, opc.ContentTypesName[1:])},
		{"truncated", WithParts(t, src, map[string]string{opc.ContentTypesName[1:]: ct[:len(ct)/2]})},
		{"another root", WithParts(t, src, map[string]string{opc.ContentTypesName[1:]: `<x xmlns="y"/>`})},
	} {
		var stdout, stderr bytes.Buffer
		if code := run([]string{"read", c.in}, &stdout, &stderr); code != 0 {
			t.Errorf("%s: read: exit %d %s", c.name, code, stderr.String())
		} else if reason := noteAt(t, stdout.Bytes(), opc.ContentTypesName[1:]); reason == "" || Unexplained(reason) != "" {
			t.Errorf("%s: read: no note at %s, or one with an internal prefix: %s", c.name, opc.ContentTypesName[1:], stdout.String())
		}
		out := filepath.Join(t.TempDir(), "out"+filepath.Ext(src))
		stdout.Reset()
		stderr.Reset()
		if code := run([]string{"apply", c.in, edit, "-o", out}, &stdout, &stderr); code != 0 {
			t.Errorf("%s: apply of an edit that registers no part: exit %d %s", c.name, code, stderr.String())
		} else {
			before, err := Parts(c.in)
			if err != nil {
				t.Fatal(err)
			}
			after, err := Parts(out)
			if err != nil {
				t.Fatal(err)
			}
			b, inBefore := before[opc.ContentTypesName]
			a, inAfter := after[opc.ContentTypesName]
			if inBefore != inAfter || !bytes.Equal(a, b) {
				t.Errorf("%s: apply changed the content types stream: %q, was %q", c.name, a, b)
			}
		}
		stdout.Reset()
		stderr.Reset()
		code := run([]string{"apply", c.in, register, "--dry-run"}, &stdout, &stderr)
		var v struct {
			Errors []struct{ Code, Path, Message, Detail string } `json:"errors"`
		}
		if err := json.Unmarshal(stderr.Bytes(), &v); err != nil || code != 1 || len(v.Errors) != 1 {
			t.Errorf("%s: apply of an op that registers a part: exit %d %s%s", c.name, code, stdout.String(), stderr.String())
			continue
		}
		if e := v.Errors[0]; e.Code != "unreadable_target" || e.Path != "ops[0]" || Unexplained(e.Message+" "+e.Detail) != "" {
			t.Errorf("%s: apply of an op that registers a part: %+v, want unreadable_target at ops[0]", c.name, e)
		}
	}
}

// noteAt returns the reason of the first note, anywhere in the JSON
// document out, whose "at" is at, or "".
func noteAt(t testing.TB, out []byte, at string) string {
	t.Helper()
	var v any
	if err := json.Unmarshal(out, &v); err != nil {
		t.Fatalf("read: %v", err)
	}
	stack := []any{v}
	for len(stack) > 0 {
		x := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		switch x := x.(type) {
		case map[string]any:
			if a, _ := x["at"].(string); a == at {
				if r, ok := x["reason"].(string); ok {
					return r
				}
			}
			for _, y := range x {
				stack = append(stack, y)
			}
		case []any:
			stack = append(stack, x...)
		}
	}
	return ""
}

// twoMainRels returns the package relationships of the package at src
// with its main relationship (the one whose target is part) given twice,
// under a second Id, and that relationship's type name as a message says
// it (the last segment of its Type: "officeDocument", "document").
func twoMainRels(t testing.TB, src, part string) (rels, relName string) {
	t.Helper()
	parts, err := Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	body := string(parts[opc.PackageRelsName])
	doc, err := tree.ParseString(body)
	if err != nil {
		t.Fatalf("%s: %v", opc.PackageRelsName, err)
	}
	var main *tree.Node
	doc.Node().Walk(func(n *tree.Node) bool {
		if target, ok := n.Attr("Target"); ok && main == nil && n.Local() == "Relationship" && strings.TrimPrefix(target, "/") == part {
			main = n
		}
		return main == nil
	})
	if main == nil {
		t.Fatalf("%s: no relationship targets %s", opc.PackageRelsName, part)
	}
	typ, _ := main.Attr("Type")
	id, _ := main.Attr("Id")
	raw := main.RawString()
	dup := strings.Replace(raw, `Id="`+id+`"`, `Id="`+id+`Again"`, 1)
	if dup == raw {
		t.Fatalf("%s: cannot give %s a second Id", opc.PackageRelsName, raw)
	}
	i := strings.Index(body, raw) + len(raw)
	return body[:i] + dup + body[i:], typ[strings.LastIndexByte(typ, '/')+1:]
}

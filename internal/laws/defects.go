package laws

import (
	"bytes"
	"encoding/json"
	"io"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// CLI is a tool's command line run in process: its arguments, stdout
// and stderr, and its exit code (cmd/<tool>'s run).
type CLI func(args []string, stdout, stderr io.Writer) int

// WithParts returns the path of a copy of the package at src, in a new
// temporary directory, with the parts named in over (zip names, such as
// "docProps/core.xml") replaced or added. The bytes need not be well
// formed.
func WithParts(t testing.TB, src string, over map[string]string) string {
	t.Helper()
	return rezip(t, src, func(members map[string]string) { maps.Copy(members, over) })
}

// WithoutParts returns the path of a copy of the package at src, in a
// new temporary directory, without the parts named (zip names, such as
// "[Content_Types].xml").
func WithoutParts(t testing.TB, src string, names ...string) string {
	t.Helper()
	return rezip(t, src, func(members map[string]string) {
		for _, n := range names {
			delete(members, n)
		}
	})
}

// rezip writes the parts of the package at src, changed by edit (zip
// names to bytes), as a new package in a new temporary directory, in
// name order, and returns its path.
func rezip(t testing.TB, src string, edit func(map[string]string)) string {
	t.Helper()
	parts, err := Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	members := map[string]string{}
	for name, b := range parts {
		members[strings.TrimPrefix(name, "/")] = string(b)
	}
	edit(members)
	var ms []opc.ZipMember
	for _, name := range slices.Sorted(maps.Keys(members)) {
		ms = append(ms, opc.ZipMember{Name: name, Body: members[name]})
	}
	b, err := opc.BuildZip(ms...)
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(t.TempDir(), filepath.Base(src))
	if err := os.WriteFile(out, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return out
}

// internalPrefixes are the starts of the engine's Go error chains
// (package prefixes and the tokenizer's offset form), which an agent
// never sees.
var internalPrefixes = []string{"opc:", "zip:", "tree:", "edit:", "xml: line", "(offset "}

// Unexplained returns the first internal error prefix s holds, or "".
func Unexplained(s string) string {
	for _, p := range internalPrefixes {
		if strings.Contains(s, p) {
			return p
		}
	}
	return ""
}

// The wording every tool gives for core properties that cannot be read
// (contract section 10, rules R6 and R7): read's note and
// document.set_properties's refusal say it in the agent's terms, and
// what is wrong with the part follows (a note's reason) or is the
// error's detail.
const (
	corePropsLeftOut = "the document's properties cannot be read and are left out: "
	corePropsRefused = "the document's properties cannot be read, so document.set_properties cannot set them"
)

// corePropsCase is one damaged core properties part: how the package is
// changed, where read's note is, and the detail that says what is wrong
// ("" for a part read shows: no note, and set_properties applies).
type corePropsCase struct {
	name   string
	edit   func(t testing.TB, src string) string
	noteAt string
	detail string
}

// coreHead starts a core properties part, on two lines, with the
// namespaces the cases use.
const coreHead = `<?xml version="1.0"?>` + "\n" + `<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">` + "\n"

// badDate is a created property whose value is not a W3CDTF date.
const badDate = `<dcterms:created xsi:type="dcterms:W3CDTF">not a date</dcterms:created>`

// withCore returns an edit replacing docProps/core.xml with body.
func withCore(body string) func(testing.TB, string) string {
	return func(t testing.TB, src string) string {
		return WithParts(t, src, map[string]string{"docProps/core.xml": body})
	}
}

// corePropsCases are the damaged parts MalformedCoreProps runs.
var corePropsCases = []corePropsCase{
	{"not well formed", withCore(coreHead + `<dc:title>&bad;</dc:title></cp:coreProperties>`), "docProps/core.xml",
		"docProps/core.xml is not well-formed XML (line 3: invalid or undefined reference)"},
	{"another root", withCore(`<Properties xmlns="x"/>`), "docProps/core.xml",
		"docProps/core.xml has no cp:coreProperties root (its root is <Properties>)"},
	{"missing part", func(t testing.TB, src string) string { return WithoutParts(t, src, "docProps/core.xml") }, "_rels/.rels",
		"the package relationship to the core properties names docProps/core.xml, which is not in the package"},
	{"bad date", withCore(coreHead + `<dc:title>old</dc:title>` + badDate + `</cp:coreProperties>`), "", ""},
}

// MalformedCoreProps checks contract section 10 for a core properties
// part that cannot be read (not well formed, another root, a package
// relationship to a part the package does not hold) and for one with a
// property whose value is not what its type allows (a created date that
// is not a date), through a tool's command line, on copies of the
// package at src (which relates docProps/core.xml as its core
// properties):
//
//   - read succeeds; for an unreadable part with one note at the part
//     (or at _rels/.rels) saying the properties are left out and what
//     is wrong; for the bad date with no note and the value as stored;
//   - apply of setProps (a plan file holding one
//     document.set_properties setting title to "T") is
//     unreadable_target at ops[0] whose message says the properties
//     cannot be read, naming no part, and whose detail says what is
//     wrong; on the bad date it applies and keeps the date's bytes;
//   - apply of other (a plan that does not touch core properties)
//     applies and leaves docProps/core.xml as it was (absent stays
//     absent).
//
// No field carries an internal error prefix. It returns read's stdout
// for each case, so the caller can check the rest of the document is
// shown.
func MalformedCoreProps(t *testing.T, run CLI, src, setProps, other string) []string {
	t.Helper()
	var reads []string
	for _, c := range corePropsCases {
		in := c.edit(t, src)
		var stdout, stderr bytes.Buffer
		if code := run([]string{"read", in}, &stdout, &stderr); code != 0 {
			t.Fatalf("%s: read: exit %d %s", c.name, code, stderr.String())
		}
		var r struct {
			Properties map[string]string             `json:"properties"`
			Notes      []struct{ At, Reason string } `json:"notes"`
		}
		if err := json.Unmarshal(stdout.Bytes(), &r); err != nil {
			t.Fatalf("%s: read: %v", c.name, err)
		}
		var notes []string
		for _, n := range r.Notes {
			at := strings.TrimPrefix(n.At, "/")
			if at == "docProps/core.xml" || at == "_rels/.rels" {
				notes = append(notes, at+": "+n.Reason)
			}
		}
		if c.detail == "" {
			if len(notes) != 0 || r.Properties["created"] != "not a date" {
				t.Errorf("%s: read shows %v with notes %q, want created as stored and no note", c.name, r.Properties, notes)
			}
		} else if want := c.noteAt + ": " + corePropsLeftOut + c.detail; len(notes) != 1 || notes[0] != want {
			t.Errorf("%s: read's notes %q, want [%q]", c.name, notes, want)
		}
		if p := Unexplained(stdout.String()); p != "" {
			t.Errorf("%s: read carries %q: %s", c.name, p, stdout.String())
		}
		reads = append(reads, stdout.String())

		out := filepath.Join(t.TempDir(), filepath.Base(in))
		stdout.Reset()
		stderr.Reset()
		code := run([]string{"apply", in, setProps, "-o", out}, &stdout, &stderr)
		if c.detail == "" {
			if code != 0 {
				t.Errorf("%s: set_properties: exit %d %s", c.name, code, stderr.String())
			} else if b, _ := corePart(t, out); !strings.Contains(b, "<dc:title>T</dc:title>"+badDate) {
				t.Errorf("%s: set_properties wrote %s, want the title set and the date's bytes kept", c.name, b)
			}
		} else {
			var e struct {
				Errors []struct{ Code, Path, Message, Detail string } `json:"errors"`
			}
			if code != 1 {
				t.Fatalf("%s: set_properties: exit %d %s", c.name, code, stdout.String())
			}
			if err := json.Unmarshal(stderr.Bytes(), &e); err != nil || len(e.Errors) != 1 {
				t.Fatalf("%s: set_properties: %v %s", c.name, err, stderr.String())
			}
			got := e.Errors[0]
			if got.Code != "unreadable_target" || got.Path != "ops[0]" || got.Message != corePropsRefused || got.Detail != c.detail {
				t.Errorf("%s: set_properties: %+v\nwant unreadable_target at ops[0], message %q, detail %q", c.name, got, corePropsRefused, c.detail)
			}
			if p := Unexplained(stderr.String()); p != "" {
				t.Errorf("%s: set_properties's error carries %q: %s", c.name, p, stderr.String())
			}
		}

		out = filepath.Join(t.TempDir(), filepath.Base(in))
		stdout.Reset()
		stderr.Reset()
		if code := run([]string{"apply", in, other, "-o", out}, &stdout, &stderr); code != 0 {
			t.Errorf("%s: an op elsewhere: exit %d %s", c.name, code, stderr.String())
			continue
		}
		was, had := corePart(t, in)
		now, has := corePart(t, out)
		if had != has || was != now {
			t.Errorf("%s: an op elsewhere changed docProps/core.xml:\n%s\nto\n%s", c.name, was, now)
		}
	}
	return reads
}

// corePart returns the bytes of docProps/core.xml of the package at
// path (its name compared case-insensitively, as OPC part names are)
// and whether it has the part.
func corePart(t testing.TB, path string) (string, bool) {
	t.Helper()
	parts, err := Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	for name, b := range parts {
		if ascii.EqualFold(name, "/docProps/core.xml") {
			return string(b), true
		}
	}
	return "", false
}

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

// MalformedCoreProps checks contract section 10 for a core properties
// part that is not well formed (an undefined entity on line 3) or has
// another root, through a tool's command line: read of the package at
// src with docProps/core.xml replaced succeeds with a note at the part
// that says what is wrong, and apply of setProps (a plan file holding
// one document.set_properties) is unreadable_target at ops[0] saying
// what is wrong; neither carries an internal error prefix. src must
// relate docProps/core.xml as its core properties. It returns read's
// stdout for each case, so the caller can check the rest of the
// document is shown.
func MalformedCoreProps(t *testing.T, run CLI, src, setProps string) []string {
	t.Helper()
	head := `<?xml version="1.0"?>` + "\n" + `<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">` + "\n"
	var reads []string
	for _, c := range []struct{ name, body, want string }{
		{"undefined entity", head + `<dc:title>&bad;</dc:title></cp:coreProperties>`, "docProps/core.xml is not well-formed XML (line 3: "},
		{"another root", `<Properties xmlns="x"/>`, "root is <Properties>, not cp:coreProperties"},
	} {
		in := WithParts(t, src, map[string]string{"docProps/core.xml": c.body})
		var stdout, stderr bytes.Buffer
		if code := run([]string{"read", in}, &stdout, &stderr); code != 0 {
			t.Fatalf("%s: read: exit %d %s", c.name, code, stderr.String())
		}
		var r struct {
			Notes []struct{ At, Reason string } `json:"notes"`
		}
		if err := json.Unmarshal(stdout.Bytes(), &r); err != nil {
			t.Fatalf("%s: read: %v", c.name, err)
		}
		noted := false
		for _, n := range r.Notes {
			if strings.TrimPrefix(n.At, "/") != "docProps/core.xml" {
				continue
			}
			noted = strings.Contains(n.Reason, c.want)
			if p := Unexplained(n.Reason); p != "" {
				t.Errorf("%s: read's note carries %q: %s", c.name, p, n.Reason)
			}
		}
		if !noted {
			t.Errorf("%s: read's notes do not say %q: %+v", c.name, c.want, r.Notes)
		}
		reads = append(reads, stdout.String())
		stdout.Reset()
		stderr.Reset()
		if code := run([]string{"apply", in, setProps, "--dry-run"}, &stdout, &stderr); code != 1 {
			t.Fatalf("%s: apply: exit %d %s", c.name, code, stdout.String())
		}
		var e struct {
			Errors []struct{ Code, Path, Message, Detail string } `json:"errors"`
		}
		if err := json.Unmarshal(stderr.Bytes(), &e); err != nil || len(e.Errors) != 1 {
			t.Fatalf("%s: apply: %v %s", c.name, err, stderr.String())
		}
		got := e.Errors[0]
		if got.Code != "unreadable_target" || got.Path != "ops[0]" || !strings.Contains(got.Message, c.want) {
			t.Errorf("%s: apply: %+v, want unreadable_target at ops[0] saying %q", c.name, got, c.want)
		}
		if p := Unexplained(got.Message + " " + got.Detail); p != "" {
			t.Errorf("%s: apply's error carries %q: %+v", c.name, p, got)
		}
	}
	return reads
}

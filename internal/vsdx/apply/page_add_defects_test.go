package apply

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestPageAddDefectivePages: page.add on a drawing whose page list
// (/visio/pages/pages.xml) or its relationships part is missing, empty
// or not well formed is refused as unreadable_target at the op, with a
// message free of the package layer's chains and the parse error in
// detail (contract §10; hunt5 finding 2b: it was internal, "page.add:
// opc: no such part: /visio/pages/pages.xml"). A drawing whose pages
// part has no relationships part at all is no defect: the page is added.
func TestPageAddDefectivePages(t *testing.T) {
	const pages, rels = "/visio/pages/pages.xml", "/visio/pages/_rels/pages.xml.rels"
	half := func(s string) string { return s[:len(s)/2] }
	for _, c := range []struct {
		name   string
		edit   func(map[string][]byte)
		refuse bool
	}{
		{"pages missing", func(m map[string][]byte) { delete(m, pages) }, true},
		{"pages empty", func(m map[string][]byte) { m[pages] = nil }, true},
		{"pages truncated", func(m map[string][]byte) { m[pages] = []byte(half(string(m[pages]))) }, true},
		{"rels empty", func(m map[string][]byte) { m[rels] = nil }, true},
		{"rels truncated", func(m map[string][]byte) { m[rels] = []byte(half(string(m[rels]))) }, true},
		{"rels missing", func(m map[string][]byte) { delete(m, rels) }, false},
	} {
		t.Run(c.name, func(t *testing.T) {
			src := withParts(t, vsdxtest.Fixture(t, "v8-pages"), c.edit)
			p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"page.add","name":"Zed"}]}`))
			if len(errs) > 0 {
				t.Fatal(errs)
			}
			_, err := Run(src, p, Options{DryRun: true})
			if !c.refuse {
				if err != nil {
					t.Fatalf("page.add: %v, want it applied", err)
				}
				return
			}
			ce, ok := errors.AsType[*cli.Error](err)
			if !ok {
				t.Fatalf("page.add: %v, want a *cli.Error", err)
			}
			if ce.Code != cli.CodeUnreadableTarget || ce.Path != "ops[0]" || ce.Detail == "" ||
				strings.Contains(ce.Message, "opc:") || strings.Contains(ce.Message, "vsdx") {
				t.Errorf("page.add: %s at %q: %q (detail %q), want unreadable_target at ops[0] with a clean message and a detail", ce.Code, ce.Path, ce.Message, ce.Detail)
			}
		})
	}
}

// withParts copies the drawing at path into a new file, with edit
// applied to its parts (part name to bytes; a deleted key drops the
// part), and returns the new file's path.
func withParts(t *testing.T, path string, edit func(map[string][]byte)) string {
	t.Helper()
	src, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	edit(src)
	names := make([]string, 0, len(src))
	for n := range src {
		if n != "/[Content_Types].xml" {
			names = append(names, n)
		}
	}
	slices.Sort(names)
	members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: string(src["/[Content_Types].xml"])}}
	for _, n := range names {
		members = append(members, opc.ZipMember{Name: strings.TrimPrefix(n, "/"), Body: string(src[n])})
	}
	data, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(t.TempDir(), "defect.vsdx")
	if err := os.WriteFile(out, data, 0o600); err != nil {
		t.Fatal(err)
	}
	return out
}

package xlsxcli

import (
	"go/ast"
	"go/parser"
	"go/token"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// findingKinds returns the value of every constant of type Kind that
// internal/xlsx/integrity/findings.go declares, read from its source.
func findingKinds(t *testing.T) []string {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	f, err := parser.ParseFile(token.NewFileSet(), filepath.Join(root, "internal", "xlsx", "integrity", "findings.go"), nil, 0)
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, d := range f.Decls {
		g, ok := d.(*ast.GenDecl)
		if !ok || g.Tok != token.CONST {
			continue
		}
		for _, s := range g.Specs {
			v := s.(*ast.ValueSpec)
			if id, ok := v.Type.(*ast.Ident); !ok || id.Name != "Kind" {
				continue
			}
			for _, e := range v.Values {
				lit, ok := e.(*ast.BasicLit)
				if !ok {
					t.Fatalf("a Kind constant is not a string literal: %#v", e)
				}
				s, err := strconv.Unquote(lit.Value)
				if err != nil {
					t.Fatal(err)
				}
				out = append(out, s)
			}
		}
	}
	if len(out) < 50 {
		t.Fatalf("findings.go read as %d kinds", len(out))
	}
	return out
}

// TestHelpHazards (ruling C13): `xlsx help hazards` lists every finding
// kind internal/xlsx/integrity/findings.go declares, each on a line of
// its own with what it means, and the tool's own kinds.
func TestHelpHazards(t *testing.T) {
	code, out, _ := runCLI(t, "help", "hazards")
	if code != cli.ExitOK {
		t.Fatalf("help hazards: exit %d", code)
	}
	lines := map[string]string{}
	for line := range strings.SplitSeq(out, "\n") {
		if k, doc, ok := strings.Cut(strings.TrimSpace(line), " "); ok {
			lines[k] = strings.TrimSpace(doc)
		}
	}
	for _, k := range append(findingKinds(t), "stale-values", "ref-error") {
		if lines[k] == "" {
			t.Errorf("help hazards lacks %s", k)
		}
	}
	if code, out, _ := runCLI(t, "help"); code != cli.ExitOK || !strings.Contains(out, "hazards") {
		t.Errorf("help does not name the hazards topic: %s", out)
	}
}

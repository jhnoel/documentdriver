package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// inputsForFiles returns the resolved XSD path and corpus file paths
// for a test, skipping (as the chunk requires) when the XSD cache is
// not present or VSDX_CORPUS is unset; with VSDX_CORPUS set, a corpus
// that cannot be resolved or holds no drawings fails the test.
func inputsForFiles(t *testing.T) (string, []string, []string) {
	t.Helper()
	xsdPath, err := resolveXSD("")
	if err != nil {
		t.Skip("no schema cache: make vsdx-schema", err)
	}
	if _, err := os.Stat(xsdPath); err != nil {
		t.Skip("no schema cache: make vsdx-schema (run eval/corpus/fetch-vsdx-schema.sh)", err)
	}
	if os.Getenv("VSDX_CORPUS") == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS; eval/corpus/fetch-vsdx.sh)")
	}
	root, err := resolveCorpus("")
	if err != nil {
		t.Fatalf("VSDX_CORPUS=%s: %v", os.Getenv("VSDX_CORPUS"), err)
	}
	files, err := listCorpusFiles(root)
	if err != nil || len(files) == 0 {
		t.Fatalf("VSDX_CORPUS=%s: no drawings under %s (%v)", os.Getenv("VSDX_CORPUS"), root, err)
	}
	var paths, ids []string
	for _, rel := range files {
		paths = append(paths, filepath.Join(root, filepath.FromSlash(rel)))
		ids = append(ids, rel)
	}
	return xsdPath, paths, ids
}

// TestGeneratedMatchesCommitted is the drift check: regenerating in
// memory must reproduce the committed table and provenance exactly.
// It skips without the schema cache or the corpus.
func TestGeneratedMatchesCommitted(t *testing.T) {
	xsdPath, paths, ids := inputsForFiles(t)
	table, prov, err := generate(xsdPath, paths, ids)
	if err != nil {
		t.Fatal(err)
	}
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		rel  string
		want []byte
	}{{tableFile, table}, {provenanceFile, prov}} {
		got, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(tc.rel)))
		if err != nil {
			t.Fatalf("%s: %v", tc.rel, err)
		}
		if !bytes.Equal(got, tc.want) {
			t.Errorf("%s is stale: run go run ./tools/vsdorder", tc.rel)
		}
	}
}

// TestGeneratedRows checks the designer's cross-check rows over a
// fresh generation: exactly two disagreements, exactly 52
// refinements, the Shape/PageSheet/Section/Text orders, the page
// roots and lookup forms, the provenance hash, and the committed
// file counts (65 scanned, 53 accepted).
func TestGeneratedRows(t *testing.T) {
	xsdPath, paths, ids := inputsForFiles(t)
	table, prov, err := generate(xsdPath, paths, ids)
	if err != nil {
		t.Fatal(err)
	}
	var p struct {
		XSD  string   `json:"xsd_sha256"`
		Scan []string `json:"scanned_files"`
		Acc  []string `json:"accepted_files"`
		Dis  []struct {
			Parent  string `json:"parent"`
			Child   string `json:"child"`
			Kind    string `json:"kind"`
			Files   int    `json:"files"`
			Parents int    `json:"parent_occurrences"`
			Occurs  int    `json:"occurrences"`
		} `json:"disagreements"`
		Refs []struct {
			Parent string `json:"parent"`
			First  string `json:"first"`
			Second string `json:"second"`
			Before int    `json:"before"`
			After  int    `json:"after"`
		} `json:"refinements"`
	}
	if err := json.Unmarshal(prov, &p); err != nil {
		t.Fatal(err)
	}
	if p.XSD != "29caea2b747dcc560cca0b112de30e3cbefe751ccd0e874618ff7dfb3ba0db76" {
		t.Errorf("xsd sha256 = %q, want 29caea2b...ba0db76", p.XSD)
	}
	if len(p.Scan) != 65 || len(p.Acc) != 53 {
		t.Errorf("scanned %d, accepted %d files; want 65 scanned and 53 accepted", len(p.Scan), len(p.Acc))
	}
	if len(p.Dis) != 2 {
		t.Fatalf("disagreements = %d, want exactly 2: %+v", len(p.Dis), p.Dis)
	}
	if d := p.Dis[0]; d.Parent != "v:PageSheet" || d.Child != "Trigger" || d.Kind != "wildcard_only" || d.Occurs != 36 || d.Parents != 33 || d.Files != 32 {
		t.Errorf("wildcard disagreement = %+v, want PageSheet>Trigger wildcard_only occurs 36 parents 33 files 32", d)
	}
	if d := p.Dis[1]; d.Child != "Trigger" || d.Kind != "undeclared" || d.Occurs != 36 {
		t.Errorf("undeclared disagreement = %+v, want Trigger undeclared with 36 occurrences", d)
	}
	if len(p.Refs) != 52 {
		t.Fatalf("refinements = %d, want exactly 52", len(p.Refs))
	}
	wantRef := map[[3]string][2]int{
		{"v:Shape", "Cell", "Section"}:         {73587, 0},
		{"v:Shape", "Section", "Text"}:         {1399, 0},
		{"v:Shape", "Text", "ForeignData"}:     {1, 0},
		{"v:Section", "Cell", "Row"}:           {25418, 0},
		{"v:Page", "PageSheet", "Rel"}:         {82, 0},
		{"v:Master", "PageSheet", "Icon"}:      {231, 0},
		{"v:Master", "Icon", "Rel"}:            {231, 0},
		{"v:DocumentSheet", "Cell", "Section"}: {510, 0},
		{"v:StyleSheet", "Cell", "Section"}:    {103155, 0},
		{"v:PageSheet", "Cell", "Section"}:     {3949, 0},
		{"v:PageSheet", "Cell", "Trigger"}:     {352, 515},
	}
	for key, w := range wantRef {
		found := false
		for _, r := range p.Refs {
			if r.Parent == key[0] && r.First == key[1] && r.Second == key[2] {
				found = true
				if r.Before != w[0] || r.After != w[1] {
					t.Errorf("refinement %v = before %d after %d, want %v", key, r.Before, r.After, w)
				}
			}
		}
		if !found {
			t.Errorf("refinement %v not in provenance", key)
		}
	}
	docSettings := 0
	for _, r := range p.Refs {
		if r.Parent == "v:DocumentSettings" {
			docSettings++
		}
	}
	if docSettings != 36 {
		t.Errorf("DocumentSettings refinements = %d, want 36 pairs", docSettings)
	}
	for _, name := range []string{`"v:Shape":`, `"v:PageContents":`, `"v:Text":`} {
		if !bytes.Contains(table, []byte(name)) {
			t.Errorf("table lacks %s", name)
		}
	}
}

// unitsPerCopy is how many laws units one listed file copy stands for
// in TestScaling: laws.Small and laws.Large (1000 and 4000 units) are 8
// and 32 copies, the sizes the row has always named.
const unitsPerCopy = 125

// TestScaling checks generation over a copied file list is linear:
// the same corpus file listed N and 4N times (N = laws.Small /
// unitsPerCopy = 8 copies). laws.Scales holds bytes and allocations to
// at most 5.5 times in every run; laws.TimeScales holds the time ratio
// to at most 8, a verdict only in make scaling (LAWS_TIME_VERDICT=1).
// It skips without the schema cache or the corpus.
func TestScaling(t *testing.T) {
	xsdPath, paths, _ := inputsForFiles(t)
	file := paths[0]
	setup := func(n int) (func() error, error) {
		copies := n / unitsPerCopy
		ps := make([]string, 0, copies)
		ids := make([]string, 0, copies)
		for i := range copies {
			ps = append(ps, file)
			ids = append(ids, fmt.Sprintf("rep%d.vsdx", i))
		}
		return func() error {
			if _, _, err := generate(xsdPath, ps, ids); err != nil {
				return fmt.Errorf("generate over %d copies: %w", copies, err)
			}
			return nil
		}, nil
	}
	laws.Scales(t, "vsdorder generate", setup)
	laws.TimeScales(t, "vsdorder generate", setup)
}

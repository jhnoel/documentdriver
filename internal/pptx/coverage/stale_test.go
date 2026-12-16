package coverage

import (
	"bytes"
	"os"
	"path/filepath"
	"testing"
)

// TestCommittedReportIsCurrent fails when eval/coverage/coverage.json or
// coverage.md differ from what the registry, the operation matrix, the
// committed universe and the committed corpus counts give. It needs
// neither the schemas nor the corpus. Regenerate with
// `go run ./tools/coverage`.
func TestCommittedReportIsCurrent(t *testing.T) {
	dir := filepath.Join(repoRoot(), "eval", "coverage")
	u, err := LoadUniverse(filepath.Join(dir, UniverseFile))
	if err != nil {
		t.Fatal(err)
	}
	c, err := LoadCounts(filepath.Join(dir, CountsFile))
	if err != nil {
		t.Fatal(err)
	}
	r, err := Build(u, c)
	if err != nil {
		t.Fatal(err)
	}
	want, err := MarshalStable(r)
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range []struct {
		name string
		want []byte
	}{{ReportFile, want}, {MarkdownFile, r.Markdown()}} {
		got, err := os.ReadFile(filepath.Join(dir, f.name))
		if err != nil {
			t.Fatal(err)
		}
		if !bytes.Equal(got, f.want) {
			t.Errorf("eval/coverage/%s is stale: run go run ./tools/coverage", f.name)
		}
	}
}

// TestCountsMatchUniverse fails when the committed corpus counts name
// paths the committed universe does not have: the universe was
// regenerated without recounting.
func TestCountsMatchUniverse(t *testing.T) {
	dir := filepath.Join(repoRoot(), "eval", "coverage")
	u := loadUniverse(t)
	c, err := LoadCounts(filepath.Join(dir, CountsFile))
	if err != nil {
		t.Fatal(err)
	}
	by := u.ByPath()
	for p := range c.Paths {
		if by[p] == nil {
			t.Errorf("corpus.json counts %s, which is not in universe.json: recount with --corpus", p)
		}
	}
}

// TestProbedAgreesWithBuild checks that the report and the probes agree
// on which items are probed: Build takes statuses from claims only for
// those.
func TestProbedAgreesWithBuild(t *testing.T) {
	u := loadUniverse(t)
	for i := range u.Items {
		it := &u.Items[i]
		if got, want := Probed(it, u), probeable(it); got != want {
			t.Errorf("%s: Build says probed=%v, the probes %v", it.Path, got, want)
		}
	}
}

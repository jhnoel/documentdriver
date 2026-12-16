package integrity

import (
	"maps"
	"slices"
	"strconv"
	"strings"
	"testing"

	_ "embed"
)

// ruleFindings is testdata/findings.tsv: this repository's expected
// findings on ruleCases, a fixed file. Its columns are the case, the
// part, the finding, its count and the finding's basis (findingBases).
//
//go:embed testdata/findings.tsv
var ruleFindings string

// findingBases are what a finding may rest on. A row of the last kind
// follows no standard this repository has checked: it is in use, and it
// is the list to confirm in Word.
var findingBases = []string{"schema", "XML 1.0", "OPC", "Word behaviour, unconfirmed"}

// TestRuleFindings: each package written to break a rule has exactly the
// findings testdata/findings.tsv lists, and each listed finding names its
// basis.
func TestRuleFindings(t *testing.T) {
	want := map[string]map[Finding]int{}
	bases := map[string]int{}
	for line := range strings.Lines(ruleFindings) {
		f := strings.Split(strings.TrimSuffix(line, "\n"), "\t")
		if len(f) != 5 || !slices.Contains(findingBases, f[4]) {
			t.Fatalf("findings.tsv: want five columns and a known basis: %q", line)
		}
		n, err := strconv.Atoi(f[3])
		if err != nil {
			t.Fatalf("findings.tsv: %q: %v", line, err)
		}
		if want[f[0]] == nil {
			want[f[0]] = map[Finding]int{}
		}
		want[f[0]][Finding{f[1], f[2]}] = n
		bases[f[4]]++
	}
	for _, c := range ruleCases {
		got := map[Finding]int{}
		findings := Check(zipParts(t, c.parts))
		for _, k := range findings.Kinds() {
			got[k] = findings.Count(k)
		}
		if len(want[c.name]) == 0 {
			t.Errorf("%s: no expected finding", c.name)
		}
		if !maps.Equal(got, want[c.name]) {
			missing, extra := diffFindings(want[c.name], got)
			t.Errorf("%s: missing %q, unexpected %q", c.name, missing, extra)
		}
		delete(want, c.name)
	}
	for name := range want {
		t.Errorf("findings.tsv: %s is no case", name)
	}
	t.Logf("findings by basis: %v", bases)
}

// diffFindings returns the kinds (with counts folded in) only want and
// only got have.
func diffFindings(want, got map[Finding]int) (wantOnly, gotOnly []Finding) {
	for k, n := range want {
		if got[k] != n {
			wantOnly = append(wantOnly, k)
		}
	}
	for k, n := range got {
		if want[k] != n {
			gotOnly = append(gotOnly, k)
		}
	}
	slices.SortFunc(wantOnly, compareFindings)
	slices.SortFunc(gotOnly, compareFindings)
	return wantOnly, gotOnly
}

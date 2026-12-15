package apply

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestLawsPageSizeCorpus runs the page size law suites, in points and
// in inches (pageSizeUnitsSuite), on every VSDX_CORPUS drawing: each
// page's size as read shows it (595.28 x 841.89 pt for A4) sent back
// writes nothing, a varied size reads back, untargeted units keep
// their bytes, plans are atomic and sequence. It requires identity
// plans over the corpus as a whole and skips without VSDX_CORPUS.
func TestLawsPageSizeCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *[2]laws.Report) {
		for i, units := range []string{"pt", "in"} {
			pageSizeUnitsSuite(units).Check(t, f.Path, 35, &r[i])
		}
	})
	var total [2]laws.Report
	for _, r := range res {
		total[0].Add(r.Value[0])
		total[1].Add(r.Value[1])
	}
	for i, units := range []string{"pt", "in"} {
		t.Logf("page size (%s): %s", units, total[i].String())
		if !corpustest.Sharded() && total[i].IdentityPlans == 0 {
			t.Errorf("page size (%s): no identity plan over the corpus", units)
		}
	}
}

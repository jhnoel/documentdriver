package apply

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// pageSizeCorpusCounts are one corpus file's page size law reports,
// stored and as read shows it, and the pages among the targets whose
// print orientation differs from their size's.
type pageSizeCorpusCounts struct {
	stored, shown laws.Report
	printDiffers  int
}

// TestPageSizeLawsCorpus runs the page size suite (stored inches) and
// its shown form (points to two decimals, as read shows them) over
// every VSDX_CORPUS drawing: identity, inverse, atomicity and
// sequencing on every page with a derived size, including the pages
// whose print orientation differs from their size's, which the suite
// used to skip (hunt finding 7). Visio is not available: that Visio
// opens the outputs is not checked here. It skips without
// VSDX_CORPUS.
func TestPageSizeLawsCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *pageSizeCorpusCounts) {
		pages, err := lawPages(f.Path)
		if err != nil {
			return
		}
		for _, lp := range pages {
			if lp.page.HasSize && !lawThePageDependent(lp) && lp.page.Orientation != "" &&
				lp.page.PrintOrientation != "" && lp.page.PrintOrientation != lp.page.Orientation {
				r.printDiffers++
			}
		}
		pageSizeSuite().Check(t, f.Path, 22, &r.stored)
		shownPageSizeSuite().Check(t, f.Path, 61, &r.shown)
	}, corpustest.MaxParallel(2))
	if corpustest.Sharded() {
		return
	}
	var stored, shown laws.Report
	printDiffers := 0
	for _, r := range res {
		stored.Add(r.Value.stored)
		shown.Add(r.Value.shown)
		printDiffers += r.Value.printDiffers
	}
	t.Logf("page-size: %s", stored.String())
	t.Logf("page-size-shown: %s", shown.String())
	t.Logf("targets whose print orientation differs: %d", printDiffers)
	if stored.Targets == 0 || printDiffers == 0 {
		t.Errorf("page-size: %d targets, %d with a differing print orientation, want some of each", stored.Targets, printDiffers)
	}
}

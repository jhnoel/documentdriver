package apply

import (
	"crypto/sha256"
	"encoding/hex"
	"maps"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// insertCopyFiles is how many corpus files (in walk order) the insert
// copy sweep reads.
const insertCopyFiles = 60

// insertCopyOutcome counts, for one file, what paragraph.insert of
// read's own markup of each paragraph, after that paragraph, did
// (direct mode, previewed): the copy read the same as the paragraph,
// read differently, or was refused; and what the same insert followed
// by paragraph.delete of the copy wrote.
type insertCopyOutcome struct {
	Same, Different, Refused int
	// Clean, Repaired and Kept count the insert-then-delete plans that
	// wrote nothing; wrote into a document whose paragraphs lack stored
	// ids (read's id_repairs_needed: any write stores them); and wrote
	// into one that has them (an R2 failure).
	Clean, Repaired, Kept int
	// Last counts the plans that wrote where the paragraph copied is
	// the last of its story: deleting the copy then joins backward
	// (paragraph.delete's rule for a mark that cannot join forward),
	// which rewrites the anchor; pre-existing, reported with T27.
	Last int
	// Refusals counts the refusals by code, path and the start of the
	// message; DifferentByKind the copies that read differently by what
	// the paragraph holds; Diffs and KeptBy hold the first cases seen.
	Refusals, DifferentByKind map[string]int
	Diffs, KeptBy             []string
}

// TestInsertCopyCorpus is the rulings B30 sweep: read's own markup of a
// paragraph, inserted after it, makes a paragraph that reads the same
// (the block element states the paragraph), and inserting then deleting
// it writes nothing (R2) where the document's paragraphs have stored
// ids. Differences are logged by kind, as is every refusal; an
// insert-then-delete that writes a part of a document with stored ids
// fails the test. Needs DOCX_CORPUS.
func TestInsertCopyCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	paths = paths[:min(len(paths), insertCopyFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *insertCopyOutcome) {
		o.Refusals, o.DifferentByKind = map[string]int{}, map[string]int{}
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return // a package read refuses has no paragraphs to copy
		}
		res, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatal(err)
		}
		obj := res.Object()
		repairs, _ := obj["id_repairs_needed"].(int)
		markup, _ := obj["markup"].(string)
		sum := sha256.Sum256(b)
		base := ops.SourceHash("sha256:" + hex.EncodeToString(sum[:]))
		ids, els := paragraphElements(markup)
		for _, id := range ids {
			ins := &ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "after", HTML: ops.ParagraphContent{Items: []string{els[id]}}, Alias: new("n")}
			if !o.copyReads(t, f, base, ins, id, els[id]) {
				continue
			}
			p, d := ops.NewPlan(base, "Ann", ops.ChangeMode("direct"), ins, &ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}})
			if d != nil {
				t.Fatalf("%s: insert then delete: %s %s", id, d.Code, d.Path)
			}
			r, err := Run(f.Path, p, Options{View: viewOpt})
			if err != nil {
				t.Fatalf("%s: %v", id, err)
			}
			switch {
			case r.Outcome == Rejected:
				o.refused("delete: ", r.Diagnostic)
			case len(r.Parts) == 0:
				o.Clean++
			case repairs > 0:
				o.Repaired++
			case lastOfStory(markup, id, els[id]):
				o.Last++
			default:
				o.Kept++
				if len(o.KeptBy) < 10 {
					o.KeptBy = append(o.KeptBy, f.Name+" "+id+": "+strings.Join(r.Parts, ","))
				}
			}
		}
	})
	var sum insertCopyOutcome
	refusals, kinds := map[string]int{}, map[string]int{}
	var diffs, kept []string
	for _, r := range results {
		v := r.Value
		sum.Same += v.Same
		sum.Different += v.Different
		sum.Refused += v.Refused
		sum.Clean += v.Clean
		sum.Repaired += v.Repaired
		sum.Kept += v.Kept
		sum.Last += v.Last
		for k, n := range v.Refusals {
			refusals[k] += n
		}
		for k, n := range v.DifferentByKind {
			kinds[k] += n
		}
		diffs = append(diffs, v.Diffs...)
		kept = append(kept, v.KeptBy...)
	}
	t.Logf("%d files: %d paragraphs copied: %d read the same, %d read differently, %d refused; insert then delete: %d wrote nothing, %d wrote id repairs, %d wrote after the last paragraph of a story, %d wrote otherwise",
		len(results), sum.Same+sum.Different+sum.Refused, sum.Same, sum.Different, sum.Refused, sum.Clean, sum.Repaired, sum.Last, sum.Kept)
	for _, k := range slices.Sorted(maps.Keys(kinds)) {
		t.Logf("  differs %5d %s", kinds[k], k)
	}
	for _, k := range slices.Sorted(maps.Keys(refusals)) {
		t.Logf("  refused %5d %s", refusals[k], k)
	}
	for _, d := range diffs {
		t.Logf("  differs %s", d)
	}
	for _, k := range kept {
		t.Errorf("insert then delete wrote: %s", k)
	}
}

// copyReads previews ins (the paragraph id's own markup want, inserted
// after it) and counts whether the copy reads as want; it reports
// whether the insert applied.
func (o *insertCopyOutcome) copyReads(t *testing.T, f corpustest.File, base ops.SourceHash, ins *ops.InsertParagraph, id, want string) bool {
	t.Helper()
	p, d := ops.NewPlan(base, "Ann", ops.ChangeMode("direct"), ins)
	if d != nil {
		o.Refused++
		o.Refusals["plan "+d.Code+" "+d.Path]++
		return false
	}
	r, err := Run(f.Path, p, Options{View: viewOpt})
	if err != nil {
		t.Fatalf("%s: %v", id, err)
	}
	if r.Outcome == Rejected {
		o.Refused++
		o.refused("", r.Diagnostic)
		return false
	}
	n := r.Aliases["n"]
	_, after := paragraphElements(r.Markup[n])
	got := assetSrc.ReplaceAllString(strings.ReplaceAll(after[n], n, id), "")
	if want = assetSrc.ReplaceAllString(want, ""); got == want {
		o.Same++
		return true
	}
	o.Different++
	o.DifferentByKind[copyDifferenceKind(want)]++
	if len(o.Diffs) < 10 {
		o.Diffs = append(o.Diffs, f.Name+" "+id+": "+firstDifference(want, got))
	}
	return true
}

// refused counts refusal d under its code, path and the start of its
// message, prefixed with what was refused.
func (o *insertCopyOutcome) refused(what string, d *Diagnostic) {
	msg := d.Message
	o.Refusals[what+d.Code+" "+d.Path+" "+msgParaIDs.ReplaceAllString(msg[:min(len(msg), 60)], "P")]++
}

// copyDifferenceKind names what a paragraph's markup holds that a copy
// is not expected to keep: list membership or a number (list.set's), a
// field (fields cannot be written through html), or neither ("other").
func copyDifferenceKind(markup string) string {
	open := markup[:strings.IndexByte(markup, '>')+1]
	switch {
	case strings.Contains(open, "data-list") || strings.Contains(open, "data-num"):
		return "list paragraph"
	case strings.Contains(markup, "data-field="):
		return "field"
	}
	return "other"
}

// lastOfStory reports whether the paragraph id, whose element in read's
// markup is el, is the last block of its story there: the next thing
// after it is an end tag (of its section, header, footer or cell).
func lastOfStory(markup, id, el string) bool {
	i := strings.Index(markup, `id="`+id+`"`)
	if i < 0 {
		return false
	}
	start := strings.LastIndexByte(markup[:i], '<')
	rest := strings.TrimSpace(markup[start+len(el):])
	return strings.HasPrefix(rest, "</")
}

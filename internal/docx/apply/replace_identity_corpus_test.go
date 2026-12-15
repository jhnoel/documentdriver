package apply

import (
	"crypto/sha256"
	"encoding/hex"
	"maps"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// identityFiles is how many corpus files (in walk order) the identity
// sweep reads.
const identityFiles = 300

// identityOutcome counts what sending read's own markup of each body
// paragraph back through paragraph.replace (direct mode) did in one
// file.
type identityOutcome struct {
	// NoOp: nothing written. Same: written, the paragraph reads the
	// same. Different: written, it reads differently. Refused: the
	// plan was refused.
	NoOp, Same, Different, Refused int
	// Refusals counts the refusals by code, path and the start of the
	// message; Diffs holds the first differences seen.
	Refusals map[string]int
	Diffs    []string
}

// assetSrc matches an image's src, which names the asset by index in
// read's markup and by hash in an operation's changed markup.
var assetSrc = regexp.MustCompile(` src="assets/[^"]*"`)

// paraOpen matches the start tag of a paragraph element of read's
// markup with its address.
var paraOpen = regexp.MustCompile(`<(p|h[1-6]) id="([0-9A-F]{8})"`)

// paragraphElements returns each addressed paragraph element (<p> or a
// heading, with its content) of markup by address, in order.
func paragraphElements(markup string) (ids []string, els map[string]string) {
	els = map[string]string{}
	for _, m := range paraOpen.FindAllStringSubmatchIndex(markup, -1) {
		tag, id := markup[m[2]:m[3]], markup[m[4]:m[5]]
		if _, seen := els[id]; seen {
			continue
		}
		if el, ok := elementAt(markup, m[0], tag); ok {
			ids = append(ids, id)
			els[id] = el
		}
	}
	return ids, els
}

// elementAt returns the element with tag starting at markup[start:],
// through its matching end tag (same-tag elements nested in it
// counted).
func elementAt(markup string, start int, tag string) (string, bool) {
	open, end := "<"+tag, "</"+tag+">"
	depth := 0
	for i := start; i < len(markup); {
		switch {
		case strings.HasPrefix(markup[i:], end):
			depth--
			i += len(end)
			if depth == 0 {
				return markup[start:i], true
			}
		case strings.HasPrefix(markup[i:], open) && i+len(open) < len(markup) && (markup[i+len(open)] == ' ' || markup[i+len(open)] == '>'):
			depth++
			i += len(open)
		default:
			i++
		}
	}
	return "", false
}

// firstDifference is a short view of where a and b first differ.
func firstDifference(a, b string) string {
	i := 0
	for i < len(a) && i < len(b) && a[i] == b[i] {
		i++
	}
	from := max(0, i-60)
	return "was …" + a[from:min(len(a), i+80)] + "… now …" + b[from:min(len(b), i+80)] + "…"
}

// TestReplaceIdentityCorpus sends read's own markup of every addressed
// paragraph of the first identityFiles corpus files back through a
// direct paragraph.replace, one plan per paragraph, and logs how many
// wrote nothing, wrote but read the same, read differently, or were
// refused (with the refusals by reason and the first differences).
// It is the measure of docs/contract.md section 7's round trip and
// section 3's no-op on real documents. Needs DOCX_CORPUS.
func TestReplaceIdentityCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	paths = paths[:min(len(paths), identityFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *identityOutcome) {
		o.Refusals = map[string]int{}
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return // a package read refuses has no paragraphs to send back
		}
		sum := sha256.Sum256(b)
		base := ops.SourceHash("sha256:" + hex.EncodeToString(sum[:]))
		ids, els := paragraphElements(readMarkup(t, f.Path))
		for _, id := range ids {
			p, d := ops.NewPlan(base, "Ann", ops.ChangeMode("direct"), &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]})
			if d != nil {
				o.Refused++
				o.Refusals["plan "+d.Code+" "+d.Path]++
				continue
			}
			r, err := Run(f.Path, p, Options{View: viewOpt})
			if err != nil {
				t.Fatalf("%s: %v", id, err)
			}
			switch {
			case r.Outcome == Rejected:
				msg := r.Diagnostic.Message
				o.Refused++
				o.Refusals[r.Diagnostic.Code+" "+r.Diagnostic.Path+" "+msgParaIDs.ReplaceAllString(msg[:min(len(msg), 60)], "P")]++
			case len(r.Parts) == 0:
				o.NoOp++
			default:
				_, after := paragraphElements(r.Markup[id])
				if assetSrc.ReplaceAllString(after[id], "") == assetSrc.ReplaceAllString(els[id], "") {
					o.Same++
					continue
				}
				o.Different++
				if len(o.Diffs) < 20 {
					o.Diffs = append(o.Diffs, f.Name+" "+id+": "+firstDifference(els[id], after[id]))
				}
			}
		}
	})
	var sum identityOutcome
	refusals := map[string]int{}
	var diffs []string
	for _, r := range results {
		sum.NoOp += r.Value.NoOp
		sum.Same += r.Value.Same
		sum.Different += r.Value.Different
		sum.Refused += r.Value.Refused
		for k, n := range r.Value.Refusals {
			refusals[k] += n
		}
		diffs = append(diffs, r.Value.Diffs...)
	}
	t.Logf("%d files: %d paragraphs sent back: %d no-op, %d written but read the same, %d read differently, %d refused",
		len(results), sum.NoOp+sum.Same+sum.Different+sum.Refused, sum.NoOp, sum.Same, sum.Different, sum.Refused)
	for _, k := range slices.Sorted(maps.Keys(refusals)) {
		t.Logf("  refused %5d %s", refusals[k], k)
	}
	for _, d := range diffs {
		t.Logf("  differs %s", d)
	}
}

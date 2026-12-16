package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// withoutText returns the shape XML src with every Text element left
// out, so two versions of a shape compare on everything else.
func withoutText(src string) (string, error) {
	var b strings.Builder
	last := 0
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return "", err
		}
		if t.Kind == xmlscan.StartTag && t.Name(src) == vsd.ElemText {
			_, end, err := xmlscan.ElementEnd(src, t)
			if err != nil {
				return "", err
			}
			b.WriteString(src[last:t.Start])
			last, i = end, end
			continue
		}
		i = t.End
	}
	b.WriteString(src[last:])
	return b.String(), nil
}

// TestTextSetB90CorpusShapes is ruling B90's rows on 60489.vsdx s2 (own
// Size over its master's) and github260.vsdx s7 (own Paragraph row
// equal to its master's): read's html sent back with text.set writes
// nothing, and with only one word changed writes the Text and leaves
// every other part of the shape as stored (no Character or Paragraph
// cell added, removed or changed). Visio unconfirmed. It skips without
// VSDX_CORPUS; with it set, a missing file fails.
func TestTextSetB90CorpusShapes(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	for _, tc := range []struct{ file, page, id string }{
		{"repos/apache-poi/test-data/diagram/60489.vsdx", "page0", "page0/s2"},
		{"repos/apache-poi/test-data/diagram/github260.vsdx", "page0", "page0/s7"},
	} {
		t.Run(tc.file, func(t *testing.T) {
			src := filepath.Join(dir, filepath.FromSlash(tc.file))
			input, err := os.ReadFile(src)
			if err != nil {
				t.Fatalf("corpus file: %v", err)
			}
			page, err := read.PageModel(input, tc.page, read.Options{Detail: "full"})
			if err != nil {
				t.Fatal(err)
			}
			html := ""
			for _, o := range page.Objects {
				if o.ID == tc.id {
					html = o.HTML
				}
			}
			t.Logf("%s read html %s", tc.id, html)
			out := filepath.Join(t.TempDir(), "same.vsdx")
			res, err := Run(src, &ops.Plan{Ops: []ops.Spec{&ops.TextSetSpec{At: tc.id, HTML: html}}}, Options{Out: out})
			if err != nil {
				t.Fatal(err)
			}
			if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) || len(res.Parts) != 0 {
				t.Errorf("read's html wrote %v, want nothing", res.Parts)
			}
			word := ""
			for _, o := range page.Objects {
				if o.ID == tc.id {
					word = masterTextWord.FindString(o.Text)
				}
			}
			changed, n := htmlTextReplace(html, word, "QQZ")
			if word == "" || n == 0 {
				t.Fatalf("no word to change in %q", html)
			}
			out = filepath.Join(t.TempDir(), "words.vsdx")
			if _, err := Run(src, &ops.Plan{Ops: []ops.Spec{&ops.TextSetSpec{At: tc.id, HTML: changed}}}, Options{Out: out}); err != nil {
				t.Fatal(err)
			}
			data, err := os.ReadFile(out)
			if err != nil {
				t.Fatal(err)
			}
			before, err := read.XML(input, tc.id)
			if err != nil {
				t.Fatal(err)
			}
			after, err := read.XML(data, tc.id)
			if err != nil {
				t.Fatal(err)
			}
			b, errB := withoutText(string(before))
			a, errA := withoutText(string(after))
			if errB != nil || errA != nil {
				t.Fatalf("withoutText: %v %v", errB, errA)
			}
			if a != b {
				t.Errorf("shape outside its Text changed:\nbefore %s\nafter  %s", b, a)
			}
			if string(after) == string(before) {
				t.Error("the Text did not change")
			}
		})
	}
}

// setBackCounts are one corpus file's tally for the text.set-of-read's-
// html property: shapes with text tried, and those refused.
type setBackCounts struct {
	shapes, refused int
}

// TestTextSetReadHTMLCorpus is ruling B90's property over every
// VSDX_CORPUS drawing: for every shape showing text on every readable
// page, text.set of the html read shows writes nothing (R8). The
// shapes of a page are tried in one plan; when that plan is refused
// (a shape text.set does not take) each is tried alone and a refusal
// is counted. Visio unconfirmed. It skips without VSDX_CORPUS.
func TestTextSetReadHTMLCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *setBackCounts) {
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil {
			return
		}
		for _, pe := range sum.Pages {
			page, err := read.PageModel(input, pe.ID, read.Options{Detail: "full"})
			if err != nil {
				continue
			}
			var specs []ops.Spec
			for _, o := range page.Objects {
				if o.HasText && lawWritableKind(o.Kind) {
					specs = append(specs, &ops.TextSetSpec{At: o.ID, HTML: o.HTML})
				}
			}
			r.shapes += len(specs)
			if len(specs) == 0 {
				continue
			}
			plans := [][]ops.Spec{specs}
			for k := 0; k < len(plans); k++ {
				p := plans[k]
				out := filepath.Join(t.TempDir(), "set"+filepath.Ext(f.Path))
				res, err := Run(f.Path, &ops.Plan{Ops: p}, Options{Out: out})
				if err != nil {
					if len(p) == 1 {
						r.refused++
						continue
					}
					for _, s := range p {
						plans = append(plans, []ops.Spec{s})
					}
					continue
				}
				if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) || len(res.Parts) != 0 {
					var at []string
					for _, s := range p {
						at = append(at, s.(*ops.TextSetSpec).At)
					}
					t.Errorf("%s %s: text.set of read's html on %v wrote %v, want nothing", f.Name, pe.ID, at, res.Parts)
				}
			}
		}
	})
	var total setBackCounts
	for _, x := range res {
		total.shapes += x.Value.shapes
		total.refused += x.Value.refused
	}
	t.Logf("shapes with text %d, refused %d", total.shapes, total.refused)
	if !corpustest.Sharded() && total.shapes == 0 {
		t.Error("no shape with text: the property was not exercised")
	}
}

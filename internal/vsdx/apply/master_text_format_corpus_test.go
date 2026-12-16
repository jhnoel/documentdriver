package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// masterTextCounts are one corpus file's tally for the B78 property:
// shapes showing their master's text, those a word was replaced in,
// and the plans refused.
type masterTextCounts struct {
	shapes, replaced, refused int
}

// masterTextWord is a run of letters or digits, the words
// the property replaces.
var masterTextWord = regexp.MustCompile(`[\pL\pN]+`)

// masterTextTag is an HTML tag of read's html.
var masterTextTag = regexp.MustCompile(`<[^>]*>`)

// htmlTextReplace returns html with the first occurrence of w in its
// text (outside tags) replaced by with, and how many times w occurs in
// that text.
func htmlTextReplace(html, w, with string) (string, int) {
	parts := masterTextTag.Split(html, -1)
	tags := masterTextTag.FindAllString(html, -1)
	n, done := 0, false
	var b strings.Builder
	for i, p := range parts {
		n += strings.Count(p, w)
		if !done && strings.Contains(p, w) {
			p, done = strings.Replace(p, w, with, 1), true
		}
		b.WriteString(p)
		if i < len(tags) {
			b.WriteString(tags[i])
		}
	}
	return b.String(), n
}

// TestMasterTextFormatCorpus is ruling B78's property over every
// VSDX_CORPUS drawing: on every readable page, each shape showing its
// master's text gets a text.replace of one word its text holds once
// (a run of letters or digits, to "QQZ"); the first local write of its
// text must leave read's html as it was apart from that word, so the text
// keeps the format read showed (the master's rows, now under a local
// Text), and every other object's html on the page is unchanged. (An
// identity replace of a word by itself writes nothing, so the
// property replaces the word with another.) A refused plan (a
// container, a match crossing a break) is counted, and the shapes are
// then tried one plan each. That Visio formats a local Text by the
// master's rows is Visio unconfirmed. It skips without VSDX_CORPUS.
func TestMasterTextFormatCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *masterTextCounts) {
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
			want := map[string]string{}
			var specs []ops.Spec
			for _, o := range page.Objects {
				if !o.HasText || o.Origins["html"] != inherit.Master {
					continue
				}
				r.shapes++
				for _, w := range masterTextWord.FindAllString(o.Text, -1) {
					if strings.Count(o.Text, w) != 1 {
						continue
					}
					exp, n := htmlTextReplace(o.HTML, w, "QQZ")
					if n != 1 {
						continue
					}
					want[o.ID] = exp
					specs = append(specs, &ops.TextReplaceSpec{At: o.ID, Select: w, With: "QQZ"})
					break
				}
			}
			if len(specs) == 0 {
				continue
			}
			plans := [][]ops.Spec{specs}
			out := filepath.Join(t.TempDir(), "all"+filepath.Ext(f.Path))
			if _, err := Run(f.Path, &ops.Plan{Ops: specs}, Options{Out: out}); err != nil {
				plans = plans[:0]
				for _, s := range specs {
					plans = append(plans, []ops.Spec{s})
				}
			} else {
				masterTextCheck(t, f.Name, pe.ID, page, out, want, r)
				continue
			}
			for _, p := range plans {
				out := filepath.Join(t.TempDir(), "one"+filepath.Ext(f.Path))
				if _, err := Run(f.Path, &ops.Plan{Ops: p}, Options{Out: out}); err != nil {
					r.refused++
					continue
				}
				at := p[0].(*ops.TextReplaceSpec).At
				masterTextCheck(t, f.Name, pe.ID, page, out, map[string]string{at: want[at]}, r)
			}
		}
	})
	var total masterTextCounts
	for _, x := range res {
		total.shapes += x.Value.shapes
		total.replaced += x.Value.replaced
		total.refused += x.Value.refused
	}
	t.Logf("shapes showing their master's text %d, replaced %d, refused %d", total.shapes, total.replaced, total.refused)
	if !corpustest.Sharded() && total.replaced == 0 {
		t.Error("no shape showing its master's text was replaced: the property was not exercised")
	}
}

// masterTextCheck reads page pageID of the output out and fails the
// test for each object whose html is not want's (the replaced shapes)
// or, for every other object, not the input page's; it counts the
// replaced shapes in r.
func masterTextCheck(t *testing.T, name, pageID string, in *model.Page, out string, want map[string]string, r *masterTextCounts) {
	t.Helper()
	data, err := os.ReadFile(out)
	if err != nil {
		t.Errorf("%s %s: no output: %v", name, pageID, err)
		return
	}
	after, err := read.PageModel(data, pageID, read.Options{Detail: "full"})
	if err != nil {
		t.Errorf("%s %s: read of the output: %v", name, pageID, err)
		return
	}
	got := map[string]string{}
	for _, o := range after.Objects {
		got[o.ID] = o.HTML
	}
	for _, o := range in.Objects {
		exp, replaced := want[o.ID]
		if !replaced {
			exp = o.HTML
		}
		if got[o.ID] != exp {
			t.Errorf("%s %s: %s html = %q, want %q", name, pageID, o.ID, got[o.ID], exp)
			continue
		}
		if replaced {
			r.replaced++
		}
	}
}

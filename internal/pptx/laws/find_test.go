package laws

import (
	"encoding/json"
	"errors"
	"maps"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// foundWith is what the find law writes over a match.
const foundWith = "Zq\u00e9"

// findDeck runs pptx find on the deck at path.
func findDeck(path string, req model.FindRequest) (*model.FindResult, error) {
	p, d, err := model.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	return d.Find("", req), nil
}

// matchAt returns the match at an address.
func matchAt(res *model.FindResult, at string) (model.Match, bool) {
	i := slices.IndexFunc(res.Matches, func(m model.Match) bool { return m.At == at })
	if i < 0 {
		return model.Match{}, false
	}
	return res.Matches[i], true
}

// findProbes are the queries the find law tries on a text: its first and
// its last word, and for a text of several lines the two characters around
// its first line end.
func findProbes(s string) []string {
	words := strings.FieldsFunc(s, func(c rune) bool { return c <= ' ' || c == '\ufffc' || c == '\ufffd' })
	var out []string
	if len(words) > 0 {
		out = append(out, words[0], words[len(words)-1])
	}
	if a, b, ok := strings.Cut(s, "\n"); ok && a != "" && b != "" {
		ra, rb := []rune(a), []rune(b)
		out = append(out, string(ra[len(ra)-1:])+"\n"+string(rb[:1]))
	}
	return slices.Compact(out)
}

// checkFind is the law of pptx find on the deck at src: a match without
// not_replaceable is one text.replace takes at the match's address with
// the query as select, after which find shows the new text there; one with
// it is one text.replace refuses. It tries budget matches of each kind and
// counts them.
func checkFind(t *testing.T, src string, budget int, counts map[string]int) {
	t.Helper()
	all, err := findDeck(src, model.FindRequest{})
	if err != nil {
		t.Fatal(err)
	}
	tried := map[string]int{}
	dst := filepath.Join(t.TempDir(), "out.pptx")
	for _, m := range all.Matches {
		if m.NotReplaceable == model.RefusedNotes {
			counts[m.NotReplaceable]++
			continue
		}
		if tried["probed"]++; tried["probed"] > 40*budget {
			break
		}
		for _, q := range findProbes(m.Text) {
			res, err := findDeck(src, model.FindRequest{Query: q})
			if err != nil {
				t.Fatal(err)
			}
			hit, ok := matchAt(res, m.At)
			if !ok || hit.Text != m.Text {
				t.Errorf("%s: find %q gives %q, find of everything %q", m.At, q, hit.Text, m.Text)
				continue
			}
			kind := "replaced"
			if hit.NotReplaceable != "" {
				kind = hit.NotReplaceable
			}
			if tried[kind]++; tried[kind] > budget {
				continue
			}
			counts[kind]++
			if err := replaceFound(src, dst, m.At, q); hit.NotReplaceable != "" {
				if !errors.Is(err, text.ErrCrossing) && !errors.Is(err, text.ErrNoMatch) {
					t.Errorf("%s: %q is not_replaceable (%s), but text.replace gives %v", m.At, q, kind, err)
				}
				continue
			} else if err != nil {
				t.Errorf("%s: text.replace refuses the match %q: %v", m.At, q, err)
				continue
			}
			after, err := findDeck(dst, model.FindRequest{Query: foundWith})
			if err != nil {
				t.Fatal(err)
			}
			want := strings.ReplaceAll(m.Text, q, foundWith)
			if got, _ := matchAt(after, m.At); got.Text != want {
				t.Errorf("%s: after replacing %q find shows %q, want %q", m.At, q, got.Text, want)
			}
		}
	}
}

// replaceFound replaces every match of q at an address by foundWith.
func replaceFound(src, dst, at, q string) error {
	plan, err := json.Marshal(map[string]any{"ops": []any{map[string]any{"op": "text.replace", "at": at, "select": q, "with": foundWith, "all": true}}})
	if err != nil {
		return err
	}
	p, err := ops.ParsePlan(plan)
	if err != nil {
		return err
	}
	list, err := p.Compile()
	if err != nil {
		return err
	}
	return ops.ApplyTo(src, dst, list...)
}

// findSlide holds a text of every kind find marks.
func findSlide() []byte {
	run := func(s string) string { return `<a:r><a:t>` + s + `</a:t></a:r>` }
	field := `<a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:t>42</a:t></a:fld>`
	math := `<a14:m xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>secret</m:t></m:r></m:oMath></a14:m>`
	mc := `<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Fallback>` + run("inside") + `</mc:Fallback></mc:AlternateContent>`
	shape := func(id int, paras string) string {
		return strings.Replace(pptxtest.Shape(id, "@"), `<a:p><a:r><a:rPr lang="en-US"/><a:t>@</a:t></a:r></a:p>`, paras, 1)
	}
	return pptxtest.Slide(
		shape(2, `<a:p>`+run("Stra")+run("\u00dfe Page ")+field+`</a:p><a:p>`+run("next")+`<a:br/>`+run("line")+`</a:p>`),
		shape(3, `<a:p>`+run("Area ")+math+run(" today")+`</a:p>`),
		shape(4, `<a:p>`+run("Out ")+mc+run(" again")+`</a:p>`),
		pptxtest.TableFrame(5, pptxtest.TblPr+pptxtest.Grid(2)+pptxtest.Row(pptxtest.Cell("", "Region"), pptxtest.Cell("", "PAGE total"))),
	)
}

// TestFind checks what find reports for each kind of text, and its order.
func TestFind(t *testing.T) {
	deck := pptxtest.Deck(t, findSlide())
	first := "Stra\u00dfe Page 42\nnext\nline"
	for _, c := range []struct {
		query  string
		ignore bool
		want   []model.Match
	}{
		{"Stra\u00dfe", false, []model.Match{{At: "slide1/s2", Text: first}}},
		{"Page", false, []model.Match{{At: "slide1/s2", Text: first}}},
		{"page", true, []model.Match{{At: "slide1/s2", Text: first}, {At: "slide1/s5/row:1/cell:2", Text: "PAGE total"}}},
		{"page 4", true, []model.Match{{At: "slide1/s2", Text: first, NotReplaceable: text.RefusedField}}},
		{"42\nn", false, []model.Match{{At: "slide1/s2", Text: first, NotReplaceable: text.RefusedField}}},
		{"\nn", false, []model.Match{{At: "slide1/s2", Text: first, NotReplaceable: text.RefusedParagraphBreak}}},
		{"next\nline", false, []model.Match{{At: "slide1/s2", Text: first, NotReplaceable: text.RefusedLineBreak}}},
		{"Area \ufffc", false, []model.Match{{At: "slide1/s3", Text: "Area \ufffc today", NotReplaceable: text.RefusedEquation}}},
		{"today", false, []model.Match{{At: "slide1/s3", Text: "Area \ufffc today"}}},
		{"inside", false, []model.Match{{At: "slide1/s4", Text: "Out inside again", NotReplaceable: text.RefusedAlternateContent}}},
		{"secret", false, []model.Match{}},
		{"pages", false, []model.Match{}},
	} {
		res, err := findDeck(deck, model.FindRequest{Query: c.query, IgnoreCase: c.ignore})
		if err != nil {
			t.Fatal(err)
		}
		if !slices.Equal(res.Matches, c.want) || len(res.Notes) > 0 {
			t.Errorf("find %q: %+v, notes %v, want %+v", c.query, res.Matches, res.Notes, c.want)
		}
	}
	cut, err := findDeck(deck, model.FindRequest{Limit: 2})
	if err != nil {
		t.Fatal(err)
	}
	if len(cut.Matches) != 2 || cut.Truncated == nil || cut.Truncated.After != "slide1/s3" {
		t.Errorf("limit 2: %+v", cut)
	}
	if whole, err := findDeck(deck, model.FindRequest{Limit: 5}); err != nil || len(whole.Matches) != 5 || whole.Truncated != nil {
		t.Errorf("limit 5 of 5: %+v, %v", whole, err)
	}
}

// TestFindLawsFixtures is the find law on every fixture deck.
func TestFindLawsFixtures(t *testing.T) {
	decks := slideFixtures(t)
	decks["notes"] = testdeck.Notes(t)
	decks["find"] = pptxtest.Deck(t, findSlide())
	decks["merged"] = pptxtest.Deck(t, pptxtest.MergedTableSlide())
	counts := map[string]int{}
	for _, name := range slices.Sorted(maps.Keys(decks)) {
		t.Run(name, func(t *testing.T) { checkFind(t, decks[name], 1000, counts) })
	}
	t.Logf("find: %v", counts)
	for _, kind := range []string{"replaced", model.RefusedNotes, text.RefusedField, text.RefusedParagraphBreak} {
		if counts[kind] == 0 {
			t.Errorf("no match of kind %s", kind)
		}
	}
}

// TestFindLawsCorpus is the find law on the corpus decks.
func TestFindLawsCorpus(t *testing.T) {
	t.Parallel() // beside the other corpus suites (corpus_test.go)
	files, missing := nativeFiles(t)
	counts := map[string]int{}
	for _, r := range corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *map[string]int) {
		*c = map[string]int{}
		checkFind(t, f.Path, 3, *c)
	}) {
		addInts(counts, r.Value)
	}
	t.Logf("find: %v; %d manifest decks missing on disk", counts, missing)
}

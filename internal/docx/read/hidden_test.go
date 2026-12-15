package read

import (
	"maps"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/htmlx"
)

// mergedTable is a body with a table whose second column is vertically
// merged over rows 1 and 2 (paragraph 22 is in the continuation cell),
// a third row deleted by a tracked change whose second cell continues
// the merge, and, in a second table, a continuation cell with no restart
// above it (paragraph 41, which read shows as an ordinary cell).
const mergedTable = `<w:p w14:paraId="00000001"><w:r><w:t>before</w:t></w:r></w:p>` +
	`<w:tbl><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid>` +
	`<w:tr><w:tc><w:p w14:paraId="00000011"><w:r><w:t>a1</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p w14:paraId="00000012"><w:r><w:t>b1</w:t></w:r></w:p></w:tc></w:tr>` +
	`<w:tr><w:tc><w:p w14:paraId="00000021"><w:r><w:t>a2</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000022"><w:r><w:t>b2 hidden</w:t></w:r></w:p></w:tc></w:tr>` +
	`<w:tr><w:trPr><w:del w:id="9" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:trPr>` +
	`<w:tc><w:p w14:paraId="00000031"><w:r><w:t>a3</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000032"><w:r><w:t>b3 hidden</w:t></w:r></w:p></w:tc></w:tr>` +
	`</w:tbl>` +
	`<w:tbl><w:tblGrid><w:gridCol/></w:tblGrid>` +
	`<w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000041"><w:r><w:t>orphan</w:t></w:r></w:p></w:tc></w:tr>` +
	`</w:tbl>` +
	`<w:p w14:paraId="00000051"><w:r><w:t>after</w:t></w:r></w:p>`

// markupParagraphIDs are the paragraph ids read's markup shows (table,
// row and cell addresses left out).
var markupParagraphIDs = regexp.MustCompile(`<p id="([0-9A-F]{8}(?:~[0-9]+)?)"`)

// TestFindShowsWhatReadShows: in every view, find "" lists exactly the
// paragraphs read's markup shows, so a paragraph of a vertically merged
// continuation cell (folded into the rowspan above) or of a row the view
// removes is not listed, and an orphan continuation cell, which read
// shows, is (R3, contract §8).
func TestFindShowsWhatReadShows(t *testing.T) {
	in := docOnly(t, mergedTable)
	for _, c := range []struct {
		view string
		want []string
	}{
		{"markup", []string{"00000001", "00000011", "00000012", "00000021", "00000031", "00000041", "00000051"}},
		{"final", []string{"00000001", "00000011", "00000012", "00000021", "00000041", "00000051"}},
		{"original", []string{"00000001", "00000011", "00000012", "00000021", "00000031", "00000041", "00000051"}},
	} {
		r, err := Read(in, "document", c.view, Options{})
		if err != nil {
			t.Fatalf("read %s: %v", c.view, err)
		}
		var shown []string
		for _, m := range markupParagraphIDs.FindAllStringSubmatch(r.Value["markup"].(string), -1) {
			shown = append(shown, m[1])
		}
		if !slices.Equal(shown, c.want) {
			t.Fatalf("read %s shows %v, want %v (fixture)\n%s", c.view, shown, c.want, r.Value["markup"])
		}
		f, err := Find(in, "", false, c.view, Options{})
		if err != nil {
			t.Fatalf("find %s: %v", c.view, err)
		}
		var found []string
		for _, m := range f.Value["matches"].([]any) {
			found = append(found, m.(Object)["id"].(string))
		}
		if !slices.Equal(found, c.want) {
			t.Errorf("find %q --view %s lists %v, want what read shows: %v", "", c.view, found, c.want)
		}
	}
}

// shownIDs are the paragraph addresses read's markup gives (on p and
// h1..h6 elements, in any story).
var shownIDs = regexp.MustCompile(`<(?:p|h[1-6]) id="([0-9A-F]{8}(?:~[0-9]+)?)"`)

// TestFindShowsReadCorpus is the find law of R3 and B58, on the docx
// fixtures and, with DOCX_CORPUS set, every corpus document, in all three
// views: the paragraph ids find "" lists are exactly those read's markup
// of that view shows, and each listed paragraph's text is the text read's
// markup shows under that id (markupTexts). The paragraphs of
// textDivergences, where find's text model and read's markup already
// disagreed before B58, in every view, are checked to still differ (so
// the list only shrinks) and are otherwise left to the owner.
func TestFindShowsReadCorpus(t *testing.T) {
	corpustest.Each(t, fixtureFiles(t), func(t *testing.T, f corpustest.File) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: a fixture or corpus file
		if err != nil {
			t.Fatal(err)
		}
		opt := Options{Equation: math.OMMLToLaTeX}
		for _, v := range []string{"markup", "final", "original"} {
			r, err := Read(b, "document", v, opt)
			if err != nil {
				return // a document read refuses has no ids to compare
			}
			shown, err := markupTexts(r.Value["markup"].(string))
			if err != nil {
				t.Fatalf("--view %s: read's markup: %v", v, err)
			}
			fr, err := Find(b, "", false, v, opt)
			if err != nil {
				t.Fatalf("find --view %s: %v", v, err)
			}
			listed := map[string]bool{}
			for _, m := range fr.Value["matches"].([]any) {
				id, ok := m.(Object)["id"].(string)
				if !ok {
					continue
				}
				listed[id] = true
				want, ok := shown[id]
				_, known := textDivergences[f.Name+"|"+id]
				switch {
				case !ok:
					t.Errorf("--view %s: find lists %s, which read does not show", v, id)
				case known && m.(Object)["text"] == want:
					t.Errorf("--view %s: %s is listed in textDivergences but find's text now equals read's: remove it", v, id)
				case !known && m.(Object)["text"] != want:
					t.Errorf("--view %s: find's text of %s is %q, read shows %q", v, id, m.(Object)["text"], want)
				}
			}
			for _, id := range slices.Sorted(maps.Keys(shown)) {
				if !listed[id] {
					t.Errorf("--view %s: read shows %s, which find does not list", v, id)
				}
			}
		}
	})
}

// textDivergences are the paragraphs ("file|id") where find's text and
// read's markup disagreed before B58, the same in every view and not
// caused by a view joining paragraphs; each needs an owner ruling on
// which side is right (T56 report).
var textDivergences = map[string]string{
	"ooxmlexport/testOuterShdw.docx|60C951DC":               "w:cr: find counts a line break, read's markup shows none",
	"ooxmlexport/testOuterShdw.docx|794F3C8F":               "w:cr: find counts a line break, read's markup shows none",
	"ooxmlexport/tdf118691.docx|6FC324EC":                   "w:cr: find counts a line break, read's markup shows none",
	"ooxmlimport/tdf108714.docx|77456D6F":                   "find counts a line break read's markup leaves out",
	"ooxmlimport/tdf170171.docx|5D387741":                   "find counts a line break read's markup leaves out",
	"ooxmlexport/tdf159158_zOrder_behindDocA.docx|13B0C425": "read shows two drawings, find counts one object",
	"ooxmlexport/tdf159158_zOrder_behindDocB.docx|005B8614": "read shows two drawings, find counts one object",
	"testdata/docx/rich-bare-text.docx|3AD8DD8D":            "a w:t outside a w:r: find counts its text, read's markup leaves it out",
}

// markupTexts returns the text of every addressed paragraph (p, h1..h6
// with an id) of read's markup, in find's text form: a line break is
// "\n", and an object read shows as an element (an image, an opaque
// object, an equation, a rule, a note reference, an unavailable image's
// placeholder) is one U+FFFC.
func markupTexts(markup string) (map[string]string, error) {
	// The strict HTML parser does not take aside; read uses it only as a
	// container of note paragraphs.
	markup = strings.ReplaceAll(strings.ReplaceAll(markup, "<aside", "<div"), "</aside>", "</div>")
	root, err := htmlx.ParseHTML(markup, htmlx.Options{})
	if err != nil {
		return nil, err
	}
	out := map[string]string{}
	var walk func(n *htmlx.Node)
	walk = func(n *htmlx.Node) {
		if id, ok := n.Attr("id"); ok && shownIDs.MatchString("<"+n.Tag+` id="`+id+`"`) {
			var b strings.Builder
			findText(n, &b)
			out[id] = b.String()
		}
		for _, k := range n.Kids {
			walk(k)
		}
	}
	walk(root)
	return out, nil
}

// findText appends the text of HTML node n to b in find's text form
// (markupTexts).
func findText(n *htmlx.Node, b *strings.Builder) {
	if n.Tag == "" {
		b.WriteString(n.Text)
		return
	}
	switch n.Tag {
	case "br":
		b.WriteString("\n")
		return
	case "img", "opaque", "equation", "hr":
		b.WriteString("￼")
		return
	}
	for _, a := range []string{"data-image-unavailable", "data-note"} {
		if _, ok := n.Attr(a); ok {
			b.WriteString("￼")
			return
		}
	}
	for _, k := range n.Kids {
		findText(k, b)
	}
}

// joinedParagraphs is a body whose paragraph 02 has a deleted mark and
// deleted text (the final view joins it into 03), whose paragraph 04 is
// wholly inserted with its mark (the original view drops it), whose
// paragraph 05 has an inserted mark and live text (the original view
// joins it into 06), and whose paragraph 07 has a deleted mark and ends
// a section (accepting the deletion joins it, section break and all,
// into 08).
const joinedParagraphs = `<w:p w14:paraId="00000001"><w:r><w:t>before</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000002"><w:pPr><w:rPr><w:del w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr>` +
	`<w:del w:id="2" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>` +
	`<w:p w14:paraId="00000003"><w:r><w:t>after del</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000004"><w:pPr><w:rPr><w:ins w:id="3" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr>` +
	`<w:ins w:id="4" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:t>new</w:t></w:r></w:ins></w:p>` +
	`<w:p w14:paraId="00000005"><w:pPr><w:rPr><w:ins w:id="5" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>half</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000006"><w:r><w:t>end</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000007"><w:pPr><w:rPr><w:del w:id="6" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr><w:sectPr/></w:pPr><w:r><w:t>last of section</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000008"><w:r><w:t>next section</w:t></w:r></w:p>`

// TestFindLeavesOutJoinedParagraphs: a paragraph the view joins into the
// next (its mark deleted in the final view, inserted in the original
// view) or drops (wholly inserted, in the original view) is not shown by
// read with its own address, so find does not list it in that view; in
// the markup view both list every paragraph (R3, contract §8).
func TestFindLeavesOutJoinedParagraphs(t *testing.T) {
	in := docOnly(t, joinedParagraphs)
	for _, c := range []struct {
		view string
		want []string
	}{
		{"markup", []string{"00000001", "00000002", "00000003", "00000004", "00000005", "00000006", "00000007", "00000008"}},
		{"final", []string{"00000001", "00000003", "00000004", "00000005", "00000006", "00000008"}},
		{"original", []string{"00000001", "00000002", "00000003", "00000006", "00000007", "00000008"}},
	} {
		r, err := Read(in, "document", c.view, Options{})
		if err != nil {
			t.Fatalf("read %s: %v", c.view, err)
		}
		var shown []string
		for _, m := range shownIDs.FindAllStringSubmatch(r.Value["markup"].(string), -1) {
			shown = append(shown, m[1])
		}
		if !slices.Equal(shown, c.want) {
			t.Fatalf("read %s shows %v, want %v (fixture)\n%s", c.view, shown, c.want, r.Value["markup"])
		}
		f, err := Find(in, "", false, c.view, Options{})
		if err != nil {
			t.Fatalf("find %s: %v", c.view, err)
		}
		var found []string
		for _, m := range f.Value["matches"].([]any) {
			found = append(found, m.(Object)["id"].(string))
		}
		if !slices.Equal(found, c.want) {
			t.Errorf("find %q --view %s lists %v, want what read shows: %v", "", c.view, found, c.want)
		}
	}
}

// joinedText is a body for the B58 rows: in the final view 11 (its mark
// deleted, its text live) joins into 12, and 13 (mark and text deleted)
// joins into 14 with no text; in the original view 21 (its mark inserted,
// its text live) joins into 22, and 23 (wholly inserted) is dropped.
const joinedText = `<w:p w14:paraId="00000011"><w:pPr><w:rPr><w:del w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>The monkey is the master.</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000012"><w:r><w:t>Basketball is a nice sport.</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000013"><w:pPr><w:rPr><w:del w:id="2" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr>` +
	`<w:del w:id="3" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>gone away</w:delText></w:r></w:del></w:p>` +
	`<w:p w14:paraId="00000014"><w:r><w:t>after</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000021"><w:pPr><w:rPr><w:ins w:id="4" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>This is paragraph one. </w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000022"><w:r><w:t>This is paragraph two.</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000023"><w:pPr><w:rPr><w:ins w:id="5" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr>` +
	`<w:ins w:id="6" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:t>brand new</w:t></w:r></w:ins></w:p>` +
	`<w:p w14:paraId="00000024"><w:r><w:t>tail</w:t></w:r></w:p>`

// TestFindJoinedText: in every view find searches the text read shows
// under the id read shows it under (B58): text a view joins in from a
// paragraph whose mark it removes is found under the surviving
// paragraph, matches across the join included, with a note naming the
// paragraph plans address that text in; a match in the survivor's own
// text has no note; the markup view finds the text in its own
// paragraph; text the view removes is not found and not noted.
func TestFindJoinedText(t *testing.T) {
	in := buildDocx(t, docTypes, part{"word/document.xml", docHead + joinedText + docTail})
	del := func(at, from string) string {
		return at + "|part of this text is in paragraph " + from + " in the document as plans address it (its paragraph mark is a tracked deletion)"
	}
	ins := func(at, from string) string {
		return at + "|part of this text is in paragraph " + from + " in the document as plans address it (its paragraph mark is a tracked insertion)"
	}
	const final1 = "The monkey is the master.Basketball is a nice sport."
	const orig1 = "This is paragraph one. This is paragraph two."
	for _, c := range []struct {
		view, query string
		hits        []string // id|text
		notes       []string // at|reason
	}{
		{"final", "monkey", []string{"00000012|" + final1}, []string{del("00000012", "00000011")}},
		{"final", "master.Basketball", []string{"00000012|" + final1}, []string{del("00000012", "00000011")}},
		{"final", "Basketball", []string{"00000012|" + final1}, nil},
		{"markup", "monkey", []string{"00000011|The monkey is the master."}, nil},
		{"final", "gone", nil, nil},
		{"original", "paragraph one", []string{"00000022|" + orig1}, []string{ins("00000022", "00000021")}},
		{"original", "one. This", []string{"00000022|" + orig1}, []string{ins("00000022", "00000021")}},
		{"original", "two", []string{"00000022|" + orig1}, nil},
		{"markup", "paragraph one", []string{"00000021|This is paragraph one. "}, nil},
		{"original", "brand", nil, nil},
	} {
		f, err := Find(in, c.query, false, c.view, Options{})
		if err != nil {
			t.Fatalf("find %q --view %s: %v", c.query, c.view, err)
		}
		var hits, notes []string
		for _, m := range f.Value["matches"].([]any) {
			o := m.(Object)
			hits = append(hits, o["id"].(string)+"|"+o["text"].(string))
		}
		for _, n := range f.Notes {
			notes = append(notes, n.At+"|"+n.Reason)
		}
		if !slices.Equal(hits, c.hits) || !slices.Equal(notes, c.notes) {
			t.Errorf("find %q --view %s:\n hits %q\nnotes %q\nwant\n hits %q\nnotes %q", c.query, c.view, hits, notes, c.hits, c.notes)
		}
	}
	for v, want := range map[string]string{"final": final1, "original": orig1} {
		r, err := Read(in, "document", v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		texts, err := markupTexts(r.Value["markup"].(string))
		if err != nil {
			t.Fatal(err)
		}
		id := map[string]string{"final": "00000012", "original": "00000022"}[v]
		if texts[id] != want {
			t.Errorf("read --view %s shows %q under %s, want %q (fixture)", v, texts[id], id, want)
		}
	}
}

package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// storyListHeader is the header html of storyListDoc: a list that a
// later list continues (data-list 1, which the body uses too), a
// bullet list and a lettered list with a nested level.
const storyListHeader = `<ol data-list="1"><li><p>one</p></li><li><p>two</p></li></ol><p>mid</p>` +
	`<ol data-list="1" start="3"><li><p>three</p></li></ol><ul><li><p>b</p></li></ul>` +
	`<ol type="a"><li><p>x</p><ol><li><p>nested</p></li></ol></li></ol>`

// storyListDoc writes a document create made whose header holds lists
// (storyListHeader) and returns its path.
func storyListDoc(t *testing.T) string {
	t.Helper()
	out, err := create.Build(`<section><header>` + storyListHeader + `</header><ol data-list="1"><li><p>body</p></li></ol><p>a</p></section>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "lists.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// storyElement matches a header or footer element of read's markup and
// its inner markup.
var storyElement = regexp.MustCompile(`(?s)<(header|footer)( data-kind="(first|even)")?>\n(.*?)\n</(?:header|footer)>`)

// storyMarkups returns, per section number (from 1), read's markup of
// each explicit header and footer of the document at path, keyed
// "header default", "footer first", ...
func storyMarkups(t *testing.T, path string) map[int]map[string]string {
	t.Helper()
	out := map[int]map[string]string{}
	sections := strings.Split(readMarkup(t, path), `<section data-section="`)
	for i, s := range sections[1:] {
		out[i+1] = map[string]string{}
		for _, m := range storyElement.FindAllStringSubmatch(s, -1) {
			kind := m[3]
			if kind == "" {
				kind = "default"
			}
			out[i+1][m[1]+" "+kind] = m[4]
		}
	}
	return out
}

// setStoryOp is a header.set or footer.set op (word) of section 1's
// story of kind with html.
func setStoryOp(word, section, kind, html string) string {
	return `[{"op":"` + word + `.set","at":"section:` + section + `","kind":"` + kind + `","html":` + jsonString(html) + `}]`
}

// TestStoryListsSentBack (ruling B21): header.set of read's own markup
// holding lists writes nothing, in both modes; a word changed in a list
// item writes the header and not the numbering, and the item keeps its
// w:numId.
func TestStoryListsSentBack(t *testing.T) {
	in := storyListDoc(t)
	header := storyMarkups(t, in)[1]["header default"]
	if !strings.Contains(header, `data-list="1"`) || !strings.Contains(header, "<ul ") {
		t.Fatalf("the header does not show its lists:\n%s", header)
	}
	inHeader := partOf(t, in, "word/header1.xml")
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", header)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: read's markup refused: %+v", mode, r.Diagnostic)
		}
		if len(r.Parts) != 0 || len(r.Changed) != 0 {
			t.Errorf("%s: read's own markup wrote parts %v, changed %v", mode, r.Parts, r.Changed)
		}

		path = laws.Private(t, in)
		edited := strings.Replace(header, "<p>two</p>", "<p>deux</p>", 1)
		r, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", edited)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: one word changed refused: %+v", mode, r.Diagnostic)
		}
		if !slices.Contains(r.Parts, "/word/header1.xml") || slices.Contains(r.Parts, "/word/numbering.xml") {
			t.Errorf("%s: one word changed wrote %v, want the header and not the numbering", mode, r.Parts)
		}
		out := string(zipEntries(t, r.Snapshot)["word/header1.xml"])
		// Track mode keeps the old paragraphs, their content deleted, beside
		// the new: each w:numId is still one the header had.
		got, want := numIDs(out), numIDs(inHeader)
		if mode == laws.Track {
			got, want = slices.Compact(slices.Sorted(slices.Values(got))), slices.Compact(slices.Sorted(slices.Values(want)))
		}
		if !slices.Equal(got, want) {
			t.Errorf("%s: the header's list paragraphs have w:numId %v, want %v", mode, got, want)
		}
	}
}

// numIDValues matches a w:numId value.
var numIDValues = regexp.MustCompile(`<w:numId w:val="(\d+)"/>`)

// numIDs returns the w:numId values of part xml in order.
func numIDs(xml string) []string {
	var out []string
	for _, m := range numIDValues.FindAllStringSubmatch(xml, -1) {
		out = append(out, m[1])
	}
	return out
}

// TestStoryListJoinRefusals (ruling B21): a list whose data-list names
// an existing list but says another format, level text or a start that
// is not the number it continues with is refused at that attribute,
// with the plan's op, pointing to list.set.
func TestStoryListJoinRefusals(t *testing.T) {
	in := storyListDoc(t)
	header := storyMarkups(t, in)[1]["header default"]
	first := regexp.MustCompile(`<ol data-list="1"[^>]*>`).FindString(header)
	if first == "" {
		t.Fatalf("no list 1 in the header:\n%s", header)
	}
	for _, c := range []struct{ from, to, attr string }{
		{`type="1"`, `type="a"`, "type"},
		{`type="1"`, `type="1" data-format="ordinal"`, "data-format"},
		{`data-level-text="%1."`, `data-level-text="%1)"`, "data-level-text"},
		{`start="1"`, `start="2"`, "start"},
	} {
		if !strings.Contains(first, c.from) {
			t.Fatalf("list 1 is %s, without %s", first, c.from)
		}
		html := strings.Replace(header, first, strings.Replace(first, c.from, c.to, 1), 1)
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, in)
			r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", html)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			want := "ops[0].html@" + c.attr
			if r.Outcome != Rejected || r.Diagnostic.Code != "invalid_operation" || r.Diagnostic.Path != want || !strings.Contains(r.Diagnostic.Message, "list.set") {
				t.Errorf("%s %s: %v %+v, want invalid_operation at %s pointing to list.set", mode, c.to, r.Outcome, r.Diagnostic, want)
			}
		}
	}
	// The second list of data-list 1 continues at 3, as read shows it.
	second := regexp.MustCompile(`<ol data-list="1"[^>]*start="3"[^>]*>`).FindString(header)
	if second == "" {
		t.Fatalf("no continued list 1 in the header:\n%s", header)
	}
	path := laws.Private(t, in)
	html := strings.Replace(header, second, strings.Replace(second, `start="3"`, `start="1"`, 1), 1)
	r, err := runText(path, opsText(t, path, laws.Direct, setStoryOp("header", "1", "default", html)), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome != Rejected || r.Diagnostic.Path != "ops[0].html@start" || !strings.Contains(r.Diagnostic.Message, "is 3") {
		t.Errorf("a continued list restarting at 1: %v %+v, want a refusal at html@start naming 3", r.Outcome, r.Diagnostic)
	}
}

// TestStoryNewLists (ruling B21): a list with a data-list no list has
// makes a definition with that number, and one without data-list a
// definition of the lowest free number, in both modes; read shows them.
func TestStoryNewLists(t *testing.T) {
	in := storyListDoc(t)
	before := numDefinitions(partOf(t, in, "word/numbering.xml"))
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		html := `<ol data-list="9"><li><p>n</p></li><li><p>m</p></li></ol><p>gap</p><ol data-list="9" start="3"><li><p>o</p></li></ol><ul><li><p>u</p></li></ul>`
		r, err := runText(path, opsText(t, path, mode, setStoryOp("footer", "1", "default", html)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: new lists refused: %+v", mode, r.Diagnostic)
		}
		numbering := string(zipEntries(t, r.Snapshot)["word/numbering.xml"])
		after := numDefinitions(numbering)
		if strings.Count(numbering, `<w:num w:numId="9">`) != 1 || len(after) != len(before)+2 {
			t.Errorf("%s: numbering has w:numId %v after %v, want one new 9 and one other", mode, after, before)
		}
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := os.WriteFile(out, r.Snapshot, 0o600); err != nil {
			t.Fatal(err)
		}
		footer := storyMarkups(t, out)[1]["footer default"]
		if strings.Count(footer, `data-list="9"`) != 2 || !strings.Contains(footer, `start="3"`) || !strings.Contains(footer, `<ul data-list="`) {
			t.Errorf("%s: the footer reads\n%s", mode, footer)
		}
		if mode != laws.Direct {
			continue // the tracked footer reads as insertions
		}
		// Sent back as read shows it now, it writes nothing more.
		r, err = runText(out, opsText(t, out, mode, setStoryOp("footer", "1", "default", footer)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected || len(r.Parts) != 0 {
			t.Errorf("%s: the new footer sent back: %v %+v parts %v", mode, r.Outcome, r.Diagnostic, r.Parts)
		}
	}
}

// numDefinition matches a w:num's w:numId.
var numDefinition = regexp.MustCompile(`<w:num w:numId="(\d+)"`)

// numDefinitions returns the w:numId of each w:num of a numbering part.
func numDefinitions(xml string) []string {
	var out []string
	for _, m := range numDefinition.FindAllStringSubmatch(xml, -1) {
		out = append(out, m[1])
	}
	return out
}

// TestStoryListFromStyle (ruling B21): a header paragraph whose list
// membership comes from its paragraph style, sent back as read shows it,
// writes nothing in either mode: the style gives the membership, so no
// direct w:numPr is added.
func TestStoryListFromStyle(t *testing.T) {
	src := storyListDoc(t)
	dir := t.TempDir()
	styles := partOf(t, src, "word/styles.xml")
	styles = strings.Replace(styles, "</w:styles>", `<w:style w:type="paragraph" w:styleId="ListHeader"><w:name w:val="List Header"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style></w:styles>`, 1)
	in := withPart(t, src, dir, "word/styles.xml", styles)
	header := `<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:pPr><w:pStyle w:val="ListHeader"/></w:pPr><w:r><w:t>styled</w:t></w:r></w:p></w:hdr>`
	in = withPart(t, in, t.TempDir(), "word/header1.xml", header)
	markup := storyMarkups(t, in)[1]["header default"]
	if !strings.Contains(markup, `<ol data-list="1"`) || !strings.Contains(markup, `data-style="ListHeader"`) {
		t.Fatalf("the styled paragraph does not read as list 1:\n%s", markup)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", markup)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected || len(r.Parts) != 0 {
			t.Errorf("%s: read's markup of a list from a style sent back: %v %+v parts %v", mode, r.Outcome, r.Diagnostic, r.Parts)
		}
	}
}

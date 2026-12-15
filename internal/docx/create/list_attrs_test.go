package create

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// listShape is read's list markup without paragraph addresses and text:
// each list's data-list, data-level, start, type, data-format and
// data-level-text, and each item's marker, in order.
var listShape = regexp.MustCompile(`<(?:ol|ul) [^>]*>|<li data-marker="[^"]*">`)

// listsOf is the list shape of read's markup m.
func listsOf(m string) string { return strings.Join(listShape.FindAllString(m, -1), "") }

// TestCreateListAttributes (rulings B14, B18, B19): create builds
// data-list (one numbering definition per value, numbering continuing
// across the lists that share it, its w:numId the value), data-level
// (the level in that definition), data-format and data-level-text (the
// level's number text as stored); data-marker is derived and ignored, so
// the lists read back as they were written.
func TestCreateListAttributes(t *testing.T) {
	for _, c := range []struct{ name, in, want string }{
		{
			"levels and multi-level level texts (tdf148455_1's shape)",
			`<ol data-list="1" data-level="2" start="1" type="1" data-level-text="%1.%2.%3."><li data-marker="1.1.1."><p>a</p></li><li data-marker="1.1.2."><p>b</p></li></ol>` +
				`<ol data-list="2" data-level="2" start="1" type="1" data-level-text="%1.%2.%3."><li data-marker="1.1.1."><p>c</p></li></ol>`,
			`<ol data-list="1" data-level="2" start="1" type="1" data-level-text="%1.%2.%3."><li data-marker="1.1.1."><li data-marker="1.1.2.">` +
				`<ol data-list="2" data-level="2" start="1" type="1" data-level-text="%1.%2.%3."><li data-marker="1.1.1.">`,
		},
		{
			"a list with no data-level-text has the level text create writes for a new list",
			`<ol><li>a</li></ol><ol data-level="1"><li>b</li></ol>`,
			`<ol data-list="1" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1.">` +
				`<ol data-list="2" data-level="1" start="1" type="1" data-level-text="%2."><li data-marker="1.">`,
		},
		{
			"data-marker is derived and ignored: the level text gives the marker",
			`<ol data-list="1" data-level-text="%1."><li data-marker="9)">a</li></ol>`,
			`<ol data-list="1" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1.">`,
		},
		{
			"data-marker alone no longer sets the level text",
			`<ol data-list="1"><li data-marker="1)">a</li></ol>`,
			`<ol data-list="1" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1.">`,
		},
		{
			"a bullet list's stored text is shown and written the same way",
			`<ul data-level-text="o"><li>a</li></ul>`,
			`<ul data-list="1" data-level="0" data-level-text="o"><li data-marker="•">`,
		},
		{
			"one data-list across a paragraph continues",
			`<ol data-list="7"><li>a</li><li>b</li></ol><p>x</p><ol data-list="7"><li>c</li></ol>`,
			`<ol data-list="7" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1."><li data-marker="2.">` +
				`<ol data-list="7" data-level="0" start="3" type="1" data-level-text="%1."><li data-marker="3.">`,
		},
		{
			"a continuing list's start may say where it continues",
			`<ol data-list="7"><li>a</li></ol><p>x</p><ol data-list="7" start="2"><li>b</li></ol>`,
			`<ol data-list="7" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1."><ol data-list="7" data-level="0" start="2" type="1" data-level-text="%1."><li data-marker="2.">`,
		},
		{
			"a later list of one data-list without data-level-text takes the level's",
			`<ol data-list="7" data-level-text="(%1)"><li>a</li></ol><p>x</p><ol data-list="7"><li>b</li></ol>`,
			`<ol data-list="7" data-level="0" start="1" type="1" data-level-text="(%1)"><li data-marker="(1)"><ol data-list="7" data-level="0" start="2" type="1" data-level-text="(%1)"><li data-marker="(2)">`,
		},
		{
			"nested lists of one data-list are levels of one definition",
			`<ol data-list="4" data-level="0"><li>a<ol data-list="4" data-level="1" data-level-text="%1.%2."><li>b</li></ol></li>` +
				`<li>c<ol data-list="4" data-level="1"><li>d</li></ol></li></ol>`,
			`<ol data-list="4" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1."><ol data-list="4" data-level="1" start="1" type="1" data-level-text="%1.%2."><li data-marker="1.1.">` +
				`<li data-marker="2."><ol data-list="4" data-level="1" start="1" type="1" data-level-text="%1.%2."><li data-marker="2.1.">`,
		},
		{
			"bullets and numbers at different levels of one data-list",
			`<ul data-list="2" data-level="0"><li>a<ol data-list="2" data-level="1" type="a"><li>b</li></ol></li></ul>`,
			`<ul data-list="2" data-level="0" data-level-text="•"><li data-marker="•"><ol data-list="2" data-level="1" start="1" type="a" data-level-text="%2."><li data-marker="a.">`,
		},
		{
			"data-format none",
			`<ol data-format="none"><li>a</li></ol>`,
			`<ol data-list="1" data-level="0" start="1" type="1" data-format="none" data-level-text=""><li data-marker="">`,
		},
		{
			"data-format with its level text",
			`<ol data-list="3" data-format="decimalZero" data-level-text="(%1)"><li data-marker="(01)">a</li><li data-marker="(02)">b</li></ol>`,
			`<ol data-list="3" data-level="0" start="1" type="1" data-format="decimalZero" data-level-text="(%1)"><li data-marker="(01)"><li data-marker="(02)">`,
		},
		{
			"a level text without a number",
			`<ol data-list="5" data-level-text="-"><li>a</li><li>b</li></ol>`,
			`<ol data-list="5" data-level="0" start="1" type="1" data-level-text="-"><li data-marker="-"><li data-marker="-">`,
		},
		{
			"data-list is the w:numId; lists without one take the lowest number none names",
			`<ol data-list="3"><li>a</li></ol><ol><li>b</li></ol><ol data-list="1"><li>c</li></ol><ol><li>d</li></ol>`,
			`<ol data-list="3" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1.">` +
				`<ol data-list="2" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1.">` +
				`<ol data-list="1" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1.">` +
				`<ol data-list="4" data-level="0" start="1" type="1" data-level-text="%1."><li data-marker="1.">`,
		},
		{
			"a level without data-level is one below its list's",
			`<ol data-level="3"><li>a<ol><li>b</li></ol></li></ol>`,
			`<ol data-list="1" data-level="3" start="1" type="1" data-level-text="%4."><li data-marker="1."><ol data-list="2" data-level="4" start="1" type="1" data-level-text="%5."><li data-marker="1.">`,
		},
	} {
		t.Run(c.name, func(t *testing.T) {
			m := markupOf(t, created(t, c.in))
			if got := listsOf(m); got != c.want {
				t.Errorf("read(create(html)) lists:\n got %s\nwant %s", got, c.want)
			}
			again := markupOf(t, created(t, m))
			if sameContent(again) != sameContent(m) {
				t.Errorf("create(read(doc)) reads differently:\nfirst  %s\nsecond %s", m, again)
			}
		})
	}
}

// TestCreateListNumID (ruling B19): two lists of data-list="7" are one
// definition whose w:numId is 7.
func TestCreateListNumID(t *testing.T) {
	out := created(t, `<ol data-list="7"><li>a</li></ol><p>x</p><ol data-list="7"><li>b</li></ol>`)
	doc := createdPart(t, out, "/word/document.xml")
	if n := strings.Count(doc, `<w:numId w:val="7"/>`); n != 2 {
		t.Errorf("%d paragraphs with w:numId 7, want 2:\n%s", n, doc)
	}
	if n := strings.Count(createdPart(t, out, "/word/numbering.xml"), "<w:num "); n != 1 {
		t.Errorf("%d w:num, want 1", n)
	}
}

// TestCreateListAttributeRefusals (rulings B14, B18, B19): what create
// cannot build of the list attributes is refused at the attribute.
func TestCreateListAttributeRefusals(t *testing.T) {
	for _, c := range []struct{ in, path, says string }{
		{`<ol data-level="9"><li>a</li></ol>`, "html@data-level", "0 to 8"},
		{`<ol data-level="x"><li>a</li></ol>`, "html@data-level", "0 to 8"},
		{`<ol data-list="3"><li>a</li></ol><ul data-list="3"><li>b</li></ul>`, "html@data-list", "level 0"},
		{`<ol data-list="3" type="a"><li>a</li></ol><ol data-list="3"><li>b</li></ol>`, "html@data-list", "level 0"},
		{`<ol data-format="bogus"><li>a</li></ol>`, "html@data-format", "bogus"},
		{`<ol data-format="bullet"><li>a</li></ol>`, "html@data-format", "<ul>"},
		{`<ul data-format="decimal"><li>a</li></ul>`, "html@data-format", "<ol>"},
		{`<ol type="a" data-format="decimalZero"><li>a</li></ol>`, "html@data-format", "type"},
		{`<ol data-list="1"><li>a</li></ol><p>x</p><ol data-list="1" start="5"><li>b</li></ol>`, "html@start", "2"},
		{`<ol data-list="a"><li>a</li></ol>`, "html@data-list", "1 to 2147483647"},
		{`<ol data-list="0"><li>a</li></ol>`, "html@data-list", "1 to 2147483647"},
		{`<ol data-list="-1"><li>a</li></ol>`, "html@data-list", "1 to 2147483647"},
		{`<ol data-list="2147483648"><li>a</li></ol>`, "html@data-list", "1 to 2147483647"},
		{`<ol data-list="07"><li>a</li></ol>`, "html@data-list", "1 to 2147483647"},
		{`<ol data-list=""><li>a</li></ol>`, "html@data-list", "1 to 2147483647"},
		{`<ol data-level-text="%3."><li>a</li></ol>`, "html@data-level-text", "%1"},
		{`<ol data-level-text="%0."><li>a</li></ol>`, "html@data-level-text", "%1"},
		{`<ol data-level="8" data-level-text="%10."><li>a</li></ol>`, "html@data-level-text", "%1 to %9"},
		{`<ol data-level="1"><li>a<ol data-level-text="%1.%4."><li>b</li></ol></li></ol>`, "html@data-level-text", "%1 to %3"},
		{`<ol data-list="3" data-level-text="%1."><li>a</li></ol><ol data-list="3" data-level-text="%1)"><li>b</li></ol>`, "html@data-level-text", "level 0"},
	} {
		_, err := Build(c.in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != c.path || !strings.Contains(e.Msg, c.says) {
			t.Errorf("%s: %v (%+v), want invalid_operation at %s saying %q", c.in, err, e, c.path, c.says)
		}
	}
}

// TestCreateListLevelsCorpus (rulings B14, B18): read of tdf148455_1.docx
// (a list at level 2 whose level text is %1.%2.%3., and a second list)
// sent to create reads back with the same lists: data-level,
// data-level-text and data-marker equal. Needs DOCX_CORPUS.
func TestCreateListLevelsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	doc, err := os.ReadFile(filepath.Join(dir, "ooxmlexport", "tdf148455_1.docx"))
	if err != nil {
		t.Fatal(err)
	}
	m := markupOf(t, doc)
	if !strings.Contains(m, `data-level="2"`) || !strings.Contains(m, `data-level-text="%1.%2.%3."`) || !strings.Contains(m, `data-marker="1.1.2."`) {
		t.Fatalf("the input has no level-2 list with its level text:\n%s", m)
	}
	again := markupOf(t, created(t, m))
	if listsOf(again) != listsOf(m) {
		t.Errorf("lists differ:\n got %s\nwant %s", listsOf(again), listsOf(m))
	}
}

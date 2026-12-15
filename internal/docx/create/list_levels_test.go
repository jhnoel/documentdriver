package create

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// lvlShape is one level of a numbering definition create writes: its
// ilvl, start, format and level text.
var lvlShape = regexp.MustCompile(`<w:lvl w:ilvl="(\d)"><w:start w:val="(\d+)"/><w:numFmt w:val="([^"]*)"/>(?:<w:lvlRestart [^>]*/>)?<w:lvlText w:val="([^"]*)"/>`)

// levelsOf is each level of the abstractNum numbered n (in document
// order) of numbering part x, as "ilvl start format text".
func levelsOf(t *testing.T, x string, n int) []string {
	t.Helper()
	abs := strings.Split(x, "<w:abstractNum ")
	if n+1 >= len(abs) {
		t.Fatalf("no abstractNum %d in\n%s", n, x)
	}
	var out []string
	for _, m := range lvlShape.FindAllStringSubmatch(abs[n+1], -1) {
		out = append(out, strings.Join(m[1:], " "))
	}
	if len(out) != 9 {
		t.Fatalf("abstractNum %d has %d levels: %v", n, len(out), out)
	}
	return out
}

// TestCreateUnusedLevels (rulings B20, B25): a level of a list's
// definition that no list of its data-list is at takes the kind of the
// definition's first list (a bullet, or its number format), that kind's
// template text and start 1, never another level's start; a level a list
// is at keeps what that list gives.
func TestCreateUnusedLevels(t *testing.T) {
	template := func(kind string, i int) string {
		text := "%" + string(rune('1'+i)) + "."
		switch kind {
		case "bullet":
			text = "•"
		case "none":
			text = ""
		}
		return string(rune('0'+i)) + " 1 " + kind + " " + text
	}
	for _, c := range []struct {
		name, in string
		// kind is the first list's kind, the template of every level no
		// list is at.
		kind string
		// levels are the levels that differ from that template.
		levels  map[int]string
		markers string
	}{
		{
			"a list at level 1 alone: level 0 starts at 1",
			`<ol data-list="1" data-level="1" start="3" data-level-text="%1.%2"><li>a</li></ol>`,
			"decimal",
			map[int]string{1: "1 3 decimal %1.%2"},
			`<li data-marker="1.3">`,
		},
		{
			"two lists of one data-list at levels 0 and 1: level 0 keeps its start",
			`<ol data-list="1" start="5"><li>a<ol data-list="1" data-level="1" data-level-text="%1.%2."><li>b</li></ol></li></ol>`,
			"decimal",
			map[int]string{0: "0 5 decimal %1.", 1: "1 1 decimal %1.%2."},
			`data-level-text="%1.%2."><li data-marker="5.1.">`,
		},
		{
			"a plain list",
			`<ol><li>a</li></ol>`,
			"decimal",
			nil,
			`<li data-marker="1.">`,
		},
		{
			"a list of another format and start: every level has its format, only its own its start",
			`<ol type="a" start="4"><li>a</li></ol>`,
			"lowerLetter",
			map[int]string{0: "0 4 lowerLetter %1."},
			`<li data-marker="d.">`,
		},
		{
			"a list of another format: every level has it",
			`<ol type="a"><li>a</li></ol>`,
			"lowerLetter",
			nil,
			`<li data-marker="a.">`,
		},
		{
			"a list starting at 4: only its own level starts at 4",
			`<ol start="4"><li>a</li></ol>`,
			"decimal",
			map[int]string{0: "0 4 decimal %1."},
			`<li data-marker="4.">`,
		},
		{
			"a bullet list: every level is bulleted",
			`<ul><li>a</li></ul>`,
			"bullet",
			nil,
			`<li data-marker="•">`,
		},
		{
			"a bullet list at level 0 and a numbered list at level 2: level 1 takes the first list's kind",
			`<ul data-list="1"><li>a</li></ul><ol data-list="1" data-level="2" start="3"><li>b</li></ol>`,
			"bullet",
			map[int]string{2: "2 3 decimal %3."},
			`<li data-marker="3.">`,
		},
	} {
		t.Run(c.name, func(t *testing.T) {
			out := created(t, c.in)
			got := levelsOf(t, createdPart(t, out, "/word/numbering.xml"), 0)
			for i, g := range got {
				want, ok := c.levels[i]
				if !ok {
					want = template(c.kind, i)
				}
				if g != want {
					t.Errorf("level %d is %q, want %q", i, g, want)
				}
			}
			if m := markupOf(t, out); !strings.Contains(m, c.markers) {
				t.Errorf("read shows no %s:\n%s", c.markers, m)
			}
		})
	}
}

// TestCreateUnusedLevelsCorpus (ruling B20): read of
// num-override-start.docx (a list at level 1 starting at 3, its level 0
// stored with start 1) sent to create reads back the same. Needs
// DOCX_CORPUS.
func TestCreateUnusedLevelsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	doc, err := os.ReadFile(filepath.Join(dir, "ooxmlexport", "num-override-start.docx"))
	if err != nil {
		t.Fatal(err)
	}
	m := markupOf(t, doc)
	if !strings.Contains(m, `data-level="1"`) {
		t.Fatalf("the input has no level-1 list:\n%s", m)
	}
	if again := markupOf(t, created(t, m)); sameContent(again) != sameContent(m) {
		t.Errorf("create(read(doc)) reads differently:\nfirst  %s\nsecond %s", m, again)
	}
}

// TestCreateLevelTextPlaceholders (ruling B23): a placeholder of a level
// text is % and one digit, so %10 is %1 and the text 0, accepted where %1
// is; %0 and a placeholder deeper than the list's own level are refused
// at data-level-text, the message naming the placeholder.
func TestCreateLevelTextPlaceholders(t *testing.T) {
	for _, c := range []struct{ in, want string }{
		{`<ol data-level-text="%10"><li>a</li><li>b</li><li>c</li></ol>`, `<li data-marker="10"><p id="X">a</p></li><li data-marker="20"><p id="X">b</p></li><li data-marker="30">`},
		{`<ol data-level-text="%1%10"><li>a</li><li>b</li></ol>`, `<li data-marker="110"><p id="X">a</p></li><li data-marker="220">`},
		{`<ol data-level="8" data-level-text="%10."><li>a</li></ol>`, `data-level-text="%10."><li data-marker="10.">`},
	} {
		m := regexp.MustCompile(` id="[0-9A-F]{8}"`).ReplaceAllString(markupOf(t, created(t, c.in)), ` id="X"`)
		if !strings.Contains(m, c.want) {
			t.Errorf("%s: read shows no %s:\n%s", c.in, c.want, m)
		}
	}
	for _, c := range []struct{ in, names string }{
		{`<ol data-level-text="%0"><li>a</li></ol>`, "%0"},
		{`<ol data-level-text="%2"><li>a</li></ol>`, "%2"},
		{`<ol data-level-text="%1.%20"><li>a</li></ol>`, "%2"},
	} {
		_, err := Build(c.in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != "html@data-level-text" || !strings.Contains(e.Msg, "names "+c.names+",") && !strings.Contains(e.Msg, "names "+c.names+" ") {
			t.Errorf("%s: %v (%+v), want invalid_operation at html@data-level-text naming %s", c.in, err, e, c.names)
		}
	}
}

// TestCreateStoredLevelTextTen (ruling B23): a document whose stored
// w:lvlText is %10 reads with the marker 10 for its first item, and its
// markup is accepted by create and reads back the same lists: one parser
// derives the marker and checks the attribute.
func TestCreateStoredLevelTextTen(t *testing.T) {
	doc := withPart(t, created(t, `<ol><li>a</li><li>b</li></ol>`), "word/numbering.xml", func(x string) string {
		return strings.Replace(x, `<w:lvlText w:val="%1."/>`, `<w:lvlText w:val="%10"/>`, 1)
	})
	m := markupOf(t, doc)
	if !strings.Contains(m, `data-level-text="%10"><li data-marker="10">`) || !strings.Contains(m, `<li data-marker="20">`) {
		t.Fatalf("read shows no markers 10, 20:\n%s", m)
	}
	if again := markupOf(t, created(t, m)); listsOf(again) != listsOf(m) {
		t.Errorf("lists differ:\n got %s\nwant %s", listsOf(again), listsOf(m))
	}
}

package apply

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// revisionID is a revision's id in read's result: in the markup, inside
// JSON text, and in the list of revisions.
var revisionID = regexp.MustCompile(`data-revision=\\"[0-9~]+\\"|"revision:[0-9~]+"`)

// redlinePlan is opsText for one operation under a plan's redline (""
// for none).
func redlinePlan(t *testing.T, path, mode, redline, op string) []byte {
	t.Helper()
	text := opsText(t, path, mode, "["+op+"]")
	if redline == "" {
		return text
	}
	return append([]byte(`{"redline":"`+redline+`",`), text[1:]...)
}

// redlined applies op in track mode under a plan's redline to a document
// of body and returns the main part
// after it, without the author and date of the plan's own revisions.
func redlined(t *testing.T, body, redline, op string) string {
	t.Helper()
	path := writeDocx(t, body)
	r, err := runText(path, redlinePlan(t, path, "track", redline, op), Options{Commit: true, Now: "2026-01-01T00:00:00Z", View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Rejected {
		t.Fatalf("%s: %+v", op, r.Diagnostic)
	}
	return strings.ReplaceAll(mainXML(t, path), ` w:author="Ann" w:date="2026-01-01T00:00:00Z"`, "")
}

// TestRedlineExact is the exact redline of each operation that takes one:
// the whole old text struck, the whole new text inserted, what they would
// lose left where it is.
func TestRedlineExact(t *testing.T) {
	run := func(text string) string { return `<w:r><w:t xml:space="preserve">` + text + `</w:t></w:r>` }
	para := func(content string) string { return `<w:p w14:paraId="0000000A">` + content + `</w:p>` }
	const math = `<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>`
	rate := para(run("The rate is 4.5 today."))
	for _, c := range []struct {
		name, body, op string
		want           string
	}{
		{"text.replace", rate, `{"op":"text.replace","at":"0000000A","select":"4.5","with":"5"}`,
			run("The rate is ") + `<w:del w:id="1"><w:r><w:delText xml:space="preserve">4.5</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">5</w:t></w:r></w:ins>` + run(" today.")},
		{"text.revise", rate, `{"op":"text.revise","at":"0000000A","edits":[{"select":"rate is 4.5","with":"rate was 4.5"}]}`,
			run("The ") + `<w:del w:id="1"><w:r><w:delText xml:space="preserve">rate is 4.5</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">rate was 4.5</w:t></w:r></w:ins>` + run(" today.")},
		{"paragraph.replace", rate, `{"op":"paragraph.replace","at":"0000000A","html":"The rate is 5 today."}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">The rate is 4.5 today.</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">The rate is 5 today.</w:t></w:r></w:ins>`},
		{"a word made bold", para(run("one two")), `{"op":"paragraph.replace","at":"0000000A","html":"one <b>two</b>"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">one two</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">one </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>two</w:t></w:r></w:ins>`},
		{"text kept keeps its formatting", para(run("one ") + `<w:r><w:rPr><w:b/></w:rPr><w:t>two</w:t></w:r>` + run(" three")),
			`{"op":"text.replace","at":"0000000A","select":"one two three","with":"1 two three"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">one </w:delText></w:r><w:r><w:rPr><w:b/></w:rPr><w:delText>two</w:delText></w:r><w:r><w:delText xml:space="preserve"> three</w:delText></w:r></w:del>` +
				`<w:ins w:id="2"><w:r><w:t xml:space="preserve">1 </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>two</w:t></w:r><w:r><w:t xml:space="preserve"> three</w:t></w:r></w:ins>`},
		{"an equation stays", para(run("let ") + math + run(" be small")), `{"op":"text.replace","at":"0000000A","select":"let ￼ be small","with":"let ￼ be large"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">let </w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">let </w:t></w:r></w:ins>` + math +
				`<w:del w:id="3"><w:r><w:delText xml:space="preserve"> be small</w:delText></w:r></w:del><w:ins w:id="4"><w:r><w:t xml:space="preserve"> be large</w:t></w:r></w:ins>`},
		{"an object inside a run stays", para(`<w:r><w:t>a</w:t><w:sym w:font="Symbol" w:char="F061"/><w:t>b c</w:t></w:r>`),
			`{"op":"text.replace","at":"0000000A","select":"a￼b c","with":"a￼b d"}`,
			`<w:del w:id="1"><w:r><w:delText>a</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t>a</w:t></w:r></w:ins><w:r><w:sym w:font="Symbol" w:char="F061"/></w:r>` +
				`<w:del w:id="3"><w:r><w:delText xml:space="preserve">b c</w:delText></w:r></w:del><w:ins w:id="4"><w:r><w:t xml:space="preserve">b d</w:t></w:r></w:ins>`},
		{"a field stays", para(run("page ") + `<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>7</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>` + run(" of 9")),
			`{"op":"paragraph.replace","at":"0000000A","html":"page <span data-field=\"PAGE\" data-ref=\"0000000A/opaque:1\">7</span> of 10"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">page </w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">page </w:t></w:r></w:ins>` +
				`<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>7</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>` +
				`<w:del w:id="3"><w:r><w:delText xml:space="preserve"> of 9</w:delText></w:r></w:del><w:ins w:id="4"><w:r><w:t xml:space="preserve"> of 10</w:t></w:r></w:ins>`},
		{"a bookmark keeps its words", para(run("see ") + `<w:bookmarkStart w:id="0" w:name="b"/>` + run("clause 2") + `<w:bookmarkEnd w:id="0"/>`),
			`{"op":"text.replace","at":"0000000A","select":"see clause 2","with":"see clause 3"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">see </w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">see </w:t></w:r></w:ins><w:bookmarkStart w:id="0" w:name="b"/>` +
				`<w:del w:id="3"><w:r><w:delText xml:space="preserve">clause 2</w:delText></w:r></w:del><w:ins w:id="4"><w:r><w:t xml:space="preserve">clause 3</w:t></w:r></w:ins><w:bookmarkEnd w:id="0"/>`},
		{"a link keeps its words", para(run("see ") + `<w:hyperlink w:anchor="b">` + run("clause 2") + `</w:hyperlink>`),
			`{"op":"text.replace","at":"0000000A","select":"see clause 2","with":"see clause 3"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">see </w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">see </w:t></w:r></w:ins><w:hyperlink w:anchor="b">` +
				`<w:del w:id="3"><w:r><w:delText xml:space="preserve">clause 2</w:delText></w:r></w:del><w:ins w:id="4"><w:r><w:t xml:space="preserve">clause 3</w:t></w:r></w:ins></w:hyperlink>`},
		{"another author's insertion", para(run("one ") + `<w:ins w:id="7" w:author="Bob">` + run("two three four") + `</w:ins>`),
			`{"op":"text.replace","at":"0000000A","select":"one two three","with":"one 2 three"}`,
			`<w:del w:id="10"><w:r><w:delText xml:space="preserve">one </w:delText></w:r></w:del><w:ins w:id="7" w:author="Bob"><w:del w:id="11"><w:r><w:delText xml:space="preserve">two</w:delText></w:r></w:del></w:ins>` +
				`<w:ins w:id="8" w:author="Bob"><w:del w:id="12"><w:r><w:delText xml:space="preserve"> three</w:delText></w:r></w:del></w:ins>` +
				`<w:ins w:id="13"><w:r><w:t xml:space="preserve">one 2 three</w:t></w:r></w:ins><w:ins w:id="9" w:author="Bob"><w:r><w:t xml:space="preserve"> four</w:t></w:r></w:ins>`},
		{"the author's own insertion", para(run("one ") + `<w:ins w:id="7" w:author="Ann">` + run("two three") + `</w:ins>`),
			`{"op":"text.replace","at":"0000000A","select":"one two three","with":"one 2 three"}`,
			`<w:del w:id="8"><w:r><w:delText xml:space="preserve">one </w:delText></w:r></w:del><w:ins w:id="9"><w:r><w:t xml:space="preserve">one </w:t></w:r></w:ins>` +
				`<w:ins w:id="7" w:author="Ann"><w:r><w:t>2</w:t></w:r><w:r><w:t xml:space="preserve"> three</w:t></w:r></w:ins>`},
		{"another author's format change", para(`<w:r><w:rPr><w:b/><w:rPrChange w:id="7" w:author="Bob"><w:rPr/></w:rPrChange></w:rPr><w:t>one two</w:t></w:r>`),
			`{"op":"text.replace","at":"0000000A","select":"one two","with":"one 2"}`,
			`<w:del w:id="10"><w:r><w:rPr><w:b/><w:rPrChange w:id="7" w:author="Bob"><w:rPr/></w:rPrChange></w:rPr><w:delText xml:space="preserve">one </w:delText></w:r><w:r><w:rPr><w:b/><w:rPrChange w:id="8" w:author="Bob"><w:rPr/></w:rPrChange></w:rPr><w:delText>two</w:delText></w:r></w:del>` +
				`<w:ins w:id="11"><w:r><w:rPr><w:b/><w:rPrChange w:id="9" w:author="Bob"><w:rPr/></w:rPrChange></w:rPr><w:t xml:space="preserve">one </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>2</w:t></w:r></w:ins>`},
		{"proofing marks part nothing", para(run("one ") + `<w:proofErr w:type="spellStart"/>` + run("tow") + `<w:proofErr w:type="spellEnd"/>` + run(" three")),
			`{"op":"text.replace","at":"0000000A","select":"one tow three","with":"one two three"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">one </w:delText></w:r></w:del><w:proofErr w:type="spellStart"/><w:del w:id="2"><w:r><w:delText xml:space="preserve">tow</w:delText></w:r></w:del><w:proofErr w:type="spellEnd"/>` +
				`<w:del w:id="3"><w:r><w:delText xml:space="preserve"> three</w:delText></w:r></w:del><w:ins w:id="4"><w:r><w:t xml:space="preserve">one two three</w:t></w:r></w:ins>`},
		{"a page break is kept as one", para(`<w:r><w:t>a</w:t><w:br w:type="page"/><w:t>b c</w:t></w:r>`), `{"op":"text.replace","at":"0000000A","select":"a\nb c","with":"a\nb d"}`,
			`<w:del w:id="1"><w:r><w:delText>a</w:delText><w:br w:type="page"/><w:delText xml:space="preserve">b c</w:delText></w:r></w:del>` +
				`<w:ins w:id="2"><w:r><w:t>a</w:t><w:br w:type="page"/><w:t xml:space="preserve">b d</w:t></w:r></w:ins>`},
		{"text only added", para(run("one two")), `{"op":"text.replace","at":"0000000A","select":"one two","with":"one and two"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">one two</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">one and two</w:t></w:r></w:ins>`},
		{"text only taken away", para(run("one and two")), `{"op":"text.replace","at":"0000000A","select":"one and two","with":"one two"}`,
			`<w:del w:id="1"><w:r><w:delText xml:space="preserve">one and two</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t xml:space="preserve">one two</w:t></w:r></w:ins>`},
	} {
		t.Run(c.name, func(t *testing.T) {
			body := redlined(t, c.body, "exact", c.op)
			_, got, _ := strings.Cut(body, `w14:paraId="0000000A">`)
			got, _, _ = strings.Cut(got, "</w:p>")
			if got != c.want {
				t.Errorf("exact:\n got %s\nwant %s", got, c.want)
			}
			// The operation's own field says the same, over the plan's.
			own := strings.TrimSuffix(c.op, "}") + `,"redline":`
			if s := redlined(t, c.body, "auto", own+`"exact"}`); s != body {
				t.Errorf("the operation's exact over the plan's auto:\n got %s\nwant %s", s, body)
			}
			auto := redlined(t, c.body, "", c.op)
			if auto == body {
				t.Error("auto writes the same: the row proves nothing")
			}
			for _, p := range [][2]string{{"auto", c.op}, {"exact", own + `"auto"}`}} {
				if s := redlined(t, c.body, p[0], p[1]); s != auto {
					t.Errorf("%s:\n got %s\nwant auto's %s", p, s, auto)
				}
			}
		})
	}
}

// TestRedlineNoChange: an edit that changes nothing writes nothing under
// either redline, and a paragraph property alone strikes no text.
func TestRedlineNoChange(t *testing.T) {
	const body = `<w:p w14:paraId="0000000A"><w:r><w:t>one two</w:t></w:r></w:p>`
	for _, redline := range []string{"auto", "exact"} {
		for _, op := range []string{
			`{"op":"text.replace","at":"0000000A","select":"one two","with":"one two"}`,
			`{"op":"text.revise","at":"0000000A","edits":[{"select":"one","with":"one"}]}`,
			`{"op":"paragraph.replace","at":"0000000A","html":"one two"}`,
		} {
			path := writeDocx(t, body)
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own file
			if err != nil {
				t.Fatal(err)
			}
			if _, err := runText(path, redlinePlan(t, path, "track", redline, op), Options{Commit: true, View: viewOpt}); err != nil {
				t.Fatal(err)
			}
			after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own file
			if err != nil {
				t.Fatal(err)
			}
			if string(before) != string(after) {
				t.Errorf("%s %s: the file changed", redline, op)
			}
		}
		got := redlined(t, body, redline, `{"op":"paragraph.replace","at":"0000000A","html":"<p style=\"text-align:right\">one two</p>"}`)
		if strings.Contains(got, "w:del") || !strings.Contains(got, "w:pPrChange") {
			t.Errorf("%s: a paragraph property alone: %s", redline, got)
		}
	}
}

// exactLaws checks the laws of one operation under both redlines on in:
// each keeps the change-mode law (suite), direct mode writes the same
// bytes for both, both apply or both refuse alike, and in track mode
// accepting every revision gives the same document, and so does
// rejecting them. op holds %s where its redline field goes.
func exactLaws(t *testing.T, in, name, op string, suite func(name, ops string) *laws.ModeSuite) {
	t.Helper()
	dir := t.TempDir()
	settled := map[string]map[string]string{}
	errs := map[string]map[string]string{}
	for _, redline := range []string{"auto", "exact"} {
		plan := `[` + fmt.Sprintf(op, `"redline":"`+redline+`",`) + `]`
		s := suite(name+" "+redline, plan)
		if redline == "exact" {
			// Another author's format change on struck text stands on the
			// inserted copy too, under a revision id of its own.
			project := s.Project
			s.Project = func(path string) (string, error) {
				p, err := project(path)
				return revisionID.ReplaceAllString(p, "revision"), err
			}
		}
		s.Check(t, in)
		settled[redline], errs[redline] = map[string]string{}, map[string]string{}
		for _, mode := range []string{laws.Track, laws.Direct} {
			out := filepath.Join(dir, mode+redline+".docx")
			err := runPlan(laws.Private(t, in), out, mode, plan)
			if r, ok := errors.AsType[refusal](err); ok {
				errs[redline][mode] = r.d.Code + " " + r.d.Path + " " + r.d.Message
				continue
			}
			if err != nil {
				t.Fatalf("%s %s %s: %v", name, redline, mode, err)
			}
			if mode == laws.Direct {
				settled[redline][mode] = mainXML(t, out)
				continue
			}
			for _, accept := range []bool{true, false} {
				s := filepath.Join(dir, fmt.Sprint("settled", accept, redline, ".docx"))
				if err := settleFile(out, s, accept); err != nil {
					t.Fatalf("%s %s: settling: %v", name, redline, err)
				}
				p, err := projectNoSource(s)
				if err != nil {
					t.Fatal(err)
				}
				settled[redline][fmt.Sprint("accept ", accept)] = p
			}
		}
	}
	for _, m := range []map[string]map[string]string{settled, errs} {
		for k, want := range m["auto"] {
			if got := m["exact"][k]; got != want {
				t.Errorf("%s: %s: %s: exact gives\n%.600s\nauto\n%.600s", name, filepath.Base(in), k, got, want)
			}
		}
		if len(m["auto"]) != len(m["exact"]) {
			t.Errorf("%s: %s: auto %v, exact %v", name, filepath.Base(in), errs["auto"], errs["exact"])
		}
	}
}

// TestRedlineLaws runs exactLaws on the law inputs and write fixtures:
// text.replace and text.revise over whole paragraphs one word of which
// changes, paragraph.replace of read's markup with a word changed, one
// added and one made bold, and header.set and footer.set.
func TestRedlineLaws(t *testing.T) {
	eachInput(t, spanInputs(t), func(t *testing.T, in string, _ int) {
		in = storedIDs(t, in)
		span := func(name, ops string) *laws.ModeSuite { return spanSuite(name, ops, laws.AcceptAuthored) }
		ps, err := plainParagraphs(in)
		if err != nil {
			ps = nil
		}
		for i, p := range ps {
			words := strings.Fields(p.text)
			if i >= 4 || len(words) < 2 {
				continue
			}
			with := strings.Replace(p.text, words[len(words)/2], "Replaced", 1)
			sel := `"select":` + jsonString(p.text) + `,"with":` + jsonString(with)
			exactLaws(t, in, "text.replace", `{"op":"text.replace",%s"at":"`+p.id+`","occurrence":1,`+sel+`}`, span)
			exactLaws(t, in, "text.revise", `{"op":"text.revise",%s"at":"`+p.id+`","edits":[{"occurrence":1,`+sel+`}]}`, span)
		}
		ids := bodyParagraphIDs(t, in)
		if len(ids) > 8 {
			ids = append(ids[:4], ids[len(ids)-4:]...)
		}
		markup := paragraphMarkup(t, in, ids)
		for _, id := range ids {
			m := markup[id]
			i := strings.Index(m, ">")
			if i < 0 {
				continue
			}
			end := strings.LastIndex(m, "<")
			for name, html := range map[string]string{
				"word before": m[:i+1] + "New " + m[i+1:],
				"word after":  m[:end] + " <b>more</b>" + m[end:],
				"last cut":    cutLastWord(m[:end]) + m[end:],
			} {
				exactLaws(t, in, "paragraph.replace "+name, `{"op":"paragraph.replace",%s"at":"`+id+`","html":`+jsonString(html)+`}`, replaceSuite)
			}
		}
		for _, op := range []string{"header", "footer"} {
			set := `{"op":"` + op + `.set",%s"at":"section:1","html":"<p>First line</p><p>Some <b>%s</b> words</p>"}`
			src := filepath.Join(t.TempDir(), filepath.Base(in))
			if err := runPlan(laws.Private(t, in), src, laws.Direct, "["+fmt.Sprintf(set, "", "old")+"]"); err != nil {
				continue // the story holds objects html would leave out
			}
			exactLaws(t, src, op+".set", strings.Replace(set, "<b>%s", "<b>new", 1), chromeSuite)
		}
	})
}

// cutLastWord is markup s without the word it ends with, s itself when
// it ends with a tag.
func cutLastWord(s string) string {
	i := strings.LastIndexAny(s, " >;")
	if i < 0 || s[i] != ' ' {
		return s
	}
	return s[:i]
}

// TestRedlineStory is header.set's exact redline over the story it
// edits paragraph by paragraph: the paragraph the html changes is struck
// whole, the one it leaves alone is not.
func TestRedlineStory(t *testing.T) {
	in := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>body</w:t></w:r></w:p>`)
	set := func(src, mode, redline, html string) string {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, src), out, mode, `[{"op":"header.set","at":"section:1","redline":"`+redline+`","html":`+jsonString(html)+`}]`); err != nil {
			t.Fatal(err)
		}
		return out
	}
	src := set(in, laws.Direct, "auto", "<p>First line</p><p>The rate is 4.5 today.</p>")
	for redline, want := range map[string][]string{
		"auto":  {">4.<", ">5 today.<"},
		"exact": {">The rate is 4.5 today.<", ">The rate is 5 today.<"},
	} {
		out := set(src, laws.Track, redline, "<p>First line</p><p>The rate is 5 today.</p>")
		got := storyXML(t, out)
		for _, w := range want {
			if !strings.Contains(got, w) {
				t.Errorf("%s: no %s in %s", redline, w, got)
			}
		}
		if strings.Contains(got, "First line</w:delText>") {
			t.Errorf("%s: the unchanged paragraph is struck: %s", redline, got)
		}
	}
}

// TestRedlineRevisions: read lists the deletion and the insertion of an
// exact redline as written, the whole old text and the whole new text.
func TestRedlineRevisions(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>The rate is 4.5 today.</w:t></w:r></w:p>`)
	plan := redlinePlan(t, path, "track", "exact", `{"op":"text.replace","at":"0000000A","select":"4.5","with":"5"}`)
	if _, err := runText(path, plan, Options{Commit: true, Now: "2026-01-01T00:00:00Z", View: viewOpt}); err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own file
	if err != nil {
		t.Fatal(err)
	}
	for kind, want := range map[string]string{
		"document":  `4.5</del><ins`,
		"revisions": `"text":"4.5"`,
	} {
		r, err := read.Read(b, kind, "", read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		got := fmt.Sprintf("%v", r.Object())
		if kind == "revisions" {
			j, err := json.Marshal(r.Object())
			if err != nil {
				t.Fatal(err)
			}
			if got = string(j); strings.Count(got, `"kind":"del"`) != 1 || strings.Count(got, `"kind":"ins"`) != 1 || !strings.Contains(got, `"text":"5"`) {
				t.Errorf("revisions: %s", got)
			}
		}
		if !strings.Contains(got, want) {
			t.Errorf("%s: no %s in %s", kind, want, got)
		}
	}
}

// storyXML is the header parts of path that hold a deletion.
func storyXML(t *testing.T, path string) string {
	t.Helper()
	var b strings.Builder
	data, err := os.ReadFile(path) //nolint:gosec // G304: the test's own file
	if err != nil {
		t.Fatal(err)
	}
	for name, data := range zipEntries(t, data) {
		if strings.HasPrefix(name, "word/header") && strings.Contains(string(data), "w:del ") {
			b.Write(data)
		}
	}
	return b.String()
}

// TestScalingRedline is the scaling gate of the exact redline: a
// paragraph of n runs and n bookmarks, one word of which changes, struck
// and inserted bookmark by bookmark, costs at most linearly more on four
// times the runs, and so does one of n runs with nothing between them.
func TestScalingRedline(t *testing.T) {
	for name, between := range map[string]string{
		"bookmarks": `<w:bookmarkStart w:id="%[1]d" w:name="b%[1]d"/><w:bookmarkEnd w:id="%[1]d"/>`,
		"runs":      `<w:proofErr w:type="spellStart"/><!-- %d -->`,
	} {
		siblingCase(t, "docx apply paragraph.replace exact over n "+name, func(n int) string {
			var b strings.Builder
			b.WriteString(`<w:p w14:paraId="00000001">`)
			for i := range n {
				fmt.Fprintf(&b, `<w:r><w:t xml:space="preserve">a </w:t></w:r>`+between, i+1)
			}
			b.WriteString("<w:r><w:t>end</w:t></w:r></w:p>")
			return b.String()
		}, func(n int) ops.Spec {
			return &ops.ReplaceParagraph{At: "00000001", HTML: strings.Repeat("a ", n) + "done", Redline: new(ops.RedlineExact)}
		})
	}
}

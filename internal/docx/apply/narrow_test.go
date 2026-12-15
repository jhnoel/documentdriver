package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// judgeBoth judges the change from the package in to the package out,
// whose write set is changed, as fold does after a plan (judge), with
// the narrowed comparison checked against the full one
// (Options.crossCheck), and returns the result.
func judgeBoth(t *testing.T, in, out []byte, changed ...string) *folded {
	t.Helper()
	inDoc, err := model.OpenDocument(in)
	if err != nil {
		t.Fatal(err)
	}
	outDoc, err := model.OpenDocument(out)
	if err != nil {
		t.Fatal(err)
	}
	f := &folded{changed: changed, output: outDoc}
	if err := f.judge(in, readFacts(inDoc), readFacts(outDoc), Options{View: viewOpt, crossCheck: true}); err != nil {
		t.Fatal(err)
	}
	return f
}

// createdDoc is the package create builds from html.
func createdDoc(t *testing.T, html string) []byte {
	t.Helper()
	b, err := create.Build(html)
	if err != nil {
		t.Fatal(err)
	}
	return b
}

// withEntry returns the package b with zip member name changed by edit,
// failing the test when edit leaves it as it was.
func withEntry(t *testing.T, b []byte, name string, edit func(string) string) []byte {
	t.Helper()
	entries := zipEntries(t, b)
	old := string(entries[name])
	now := edit(old)
	if now == old {
		t.Fatalf("%s: the edit changed nothing", name)
	}
	entries[name] = []byte(now)
	names := slices.Sorted(func(yield func(string) bool) {
		for k := range entries {
			if !yield(k) {
				return
			}
		}
	})
	members := make([]opc.ZipMember, 0, len(names))
	for _, n := range names {
		members = append(members, opc.ZipMember{Name: n, Body: string(entries[n])})
	}
	out, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	return out
}

// withoutParagraph returns the package b with the body paragraph whose
// text is text cut out of its main document part.
func withoutParagraph(t *testing.T, b []byte, text string) []byte {
	t.Helper()
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range d.XML.AllParagraphs() {
		if model.TextContent(p) != text {
			continue
		}
		s, e, ok := p.SpanIn(d.XML.Doc)
		if !ok {
			t.Fatal("no span")
		}
		src := d.XML.Doc.OriginalString()
		return withEntry(t, b, "word/document.xml", func(string) string { return src[:s] + src[e:] })
	}
	t.Fatalf("no paragraph %q", text)
	return nil
}

// TestNarrowedJoinsLists is the neighbour rule of the narrowed
// comparison: taking out the paragraph between two runs of one list
// (the second continues the first's numbering) joins them into one list
// in read's markup, which changes what read shows of the second run's
// items (the start tag of the list that holds them), whose bytes did not
// change. The narrowed comparison judges it, and judges it as the full
// one does: the second run's items are changed.
func TestNarrowedJoinsLists(t *testing.T) {
	in := oneList(t, createdDoc(t, "<ol><li>a</li><li>b</li></ol><p>x</p><ol><li>c</li><li>d</li></ol>"))
	f := judgeBoth(t, in, withoutParagraph(t, in, "x"), "/word/document.xml")
	if !f.narrowed {
		t.Fatal("a paragraph taken out of the body was not judged narrowly")
	}
	if len(f.deleted) != 1 || len(f.paras) != 2 {
		t.Errorf("changed %v, deleted %v: want the second run's two items and the one paragraph", f.paras, f.deleted)
	}
}

// TestNarrowedSharedPart is the shared-part rule: a plan that changes
// the numbering part changes every list item's label, with no byte of
// the main document changed. It takes the full comparison, which lists
// the items.
func TestNarrowedSharedPart(t *testing.T) {
	in := createdDoc(t, "<ol><li>a</li><li>b</li></ol><p>x</p>")
	out := withEntry(t, in, "word/numbering.xml", func(s string) string {
		return strings.Replace(s, `w:val="%1."`, `w:val="(%1)"`, 1)
	})
	f := judgeBoth(t, in, out, "/word/numbering.xml")
	if f.narrowed {
		t.Fatal("a change of the numbering part was judged narrowly")
	}
	if len(f.paras) != 2 {
		t.Errorf("changed %v, want the two list items", f.paras)
	}
}

// TestNarrowedReplace runs the cost check's plan on a small document:
// replacing one paragraph of plain text is judged narrowly, through the
// whole apply run (runText, which checks it against the full
// comparison), and lists the one paragraph.
func TestNarrowedReplace(t *testing.T) {
	var b strings.Builder
	for _, s := range []string{"one", "two", "three", "four"} {
		b.WriteString("<p>" + s + " <b>bold</b></p>")
	}
	in := createdDoc(t, b.String())
	path := filepath.Join(t.TempDir(), "in.docx")
	if err := os.WriteFile(path, in, 0o600); err != nil {
		t.Fatal(err)
	}
	d, err := model.OpenDocument(in)
	if err != nil {
		t.Fatal(err)
	}
	mid := d.ParaIDs().IDs[d.XML.AllParagraphs()[2]].ID
	res, err := runText(path, opsText(t, path, "direct", `[{"op":"paragraph.replace","at":"`+mid+`","html":"<p>Replaced.</p>"}]`), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if res.Outcome != Previewed {
		t.Fatalf("outcome %v: %+v", res.Outcome, res.Diagnostic)
	}
	if !res.narrowed {
		t.Error("a one-paragraph replace was not judged narrowly")
	}
	if !slices.Equal(res.Changed, []string{mid}) {
		t.Errorf("changed %v, want [%s]", res.Changed, mid)
	}
}

// oneList returns the package b with every numbered paragraph of its
// main document in the first one's list (numId): runs of one list.
func oneList(t *testing.T, b []byte) []byte {
	t.Helper()
	numID := regexp.MustCompile(`<w:numId w:val="[^"]*"/>`)
	return withEntry(t, b, "word/document.xml", func(s string) string {
		return numID.ReplaceAllString(s, numID.FindString(s))
	})
}

// TestNarrowedListNumbers is the list rule: taking an item out of a list
// renumbers the items of the same list after it, also in a later run the
// change is no neighbour of, whose bytes did not change.
func TestNarrowedListNumbers(t *testing.T) {
	in := oneList(t, createdDoc(t, "<ol><li>a</li><li>b</li></ol><p>x</p><p>y</p><ol><li>c</li></ol>"))
	f := judgeBoth(t, in, withoutParagraph(t, in, "b"), "/word/document.xml")
	if !f.narrowed {
		t.Fatal("an item taken out of a list was not judged narrowly")
	}
	if len(f.paras) == 0 {
		t.Errorf("changed %v, want the later run's item", f.paras)
	}
	t.Logf("changed %v", f.paras)
}

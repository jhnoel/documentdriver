package ops_test

import (
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// replaceBackPage applies p to the drawing at src and returns the
// result's parts and page1.xml of the output ("" when nothing was
// written).
func replaceBackPage(t *testing.T, src string, p *ops.Plan) ([]string, string) {
	t.Helper()
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := apply.Run(src, p, apply.Options{Out: out})
	if err != nil {
		t.Fatalf("Run: %v", err)
	}
	if _, err := os.Stat(out); err != nil {
		return res.Parts, ""
	}
	return res.Parts, pagePart(t, out)
}

// replaceAndBack returns the two-op plan that replaces sel by with at
// at and then with by sel.
func replaceAndBack(at, sel, with string) *ops.Plan {
	return &ops.Plan{Ops: []ops.Spec{
		&ops.TextReplaceSpec{At: at, Select: sel, With: with},
		&ops.TextReplaceSpec{At: at, Select: with, With: sel},
	}}
}

// readObjectWithout returns the full read entry of object id on page0
// of the drawing at path, without the keys listed.
func readObjectWithout(t *testing.T, path, id string, drop ...string) map[string]any {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	obj := textSetObject(t, data, "page0", id)
	for _, k := range drop {
		delete(obj, k)
	}
	return obj
}

// TestTextReplaceKeepsSectionOrder is the hunt7 follow-up row for
// the 13 corpus shapes whose Character section is stored after
// another section (test.vsdx s6: User, then Character): on V7 s1
// with a User section stored before its Character section, a
// text.replace of "Title" changes page1.xml only in that span (the
// sections stay where they were, so read's cells keep their order),
// and replacing it back writes nothing (R2).
func TestTextReplaceKeepsSectionOrder(t *testing.T) {
	src := vsdxtest.Patched(t, "v7-text", map[string][2]string{"visio/pages/page1.xml": {
		"<Section N='Character'>",
		"<Section N='User'><Row N='a'><Cell N='Value' V='1'/></Row></Section><Section N='Character'>",
	}})
	in := pagePart(t, src)
	_, got := replaceBackPage(t, src, replacePlan("page0/s1", "Title", "Head", 0, false))
	if want := strings.Replace(in, "Title", "Head", 1); got != want {
		t.Errorf("page1.xml after replace differs from the input outside the span:\n got %q\nwant %q", got, want)
	}
	for _, at := range []string{"page0/s1", "page0"} {
		p := replaceAndBack(at, "Title", "Head")
		if at == "page0" {
			for _, s := range p.Ops {
				s.(*ops.TextReplaceSpec).All = true
			}
		}
		if parts, _ := replaceBackPage(t, src, p); len(parts) != 0 {
			t.Errorf("%s: replace and back wrote %v, want nothing", at, parts)
		}
	}
}

// TestTextReplaceMasterTextKeepsBytes is the hunt7 follow-up row for
// a shape showing its master's text (test_master.vsdx s4): on V2 s1,
// whose master's Text is stored with a character reference and a CR
// LF, the first text.replace gives the shape a local Text that is the
// master's stored Text with only the span changed, adds no section
// and leaves every other field read shows as it was; replacing it back
// takes the local Text away again and writes nothing (R2), so the
// text reads as the master's once more.
func TestTextReplaceMasterTextKeepsBytes(t *testing.T) {
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{"visio/masters/master1.xml": {
		"<cp IX='0'/>Process\n</Text>",
		"<cp IX='0'/>Pro&#99;ess one\r\n</Text>",
	}})
	in := pagePart(t, src)
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if _, err := apply.Run(src, replacePlan("page0/s1", "one", "two", 0, false), apply.Options{Out: out}); err != nil {
		t.Fatalf("Run: %v", err)
	}
	const anchor = "<Cell N='PinY' V='9'/></Shape>"
	want := strings.Replace(in, anchor, "<Cell N='PinY' V='9'/><Text><cp IX='0'/>Pro&#99;ess two\r\n</Text></Shape>", 1)
	if got := pagePart(t, out); got != want {
		t.Errorf("page1.xml after replace:\n got %q\nwant %q", got, want)
	}
	before := readObjectWithout(t, src, "page0/s1", "html", "text", "origins")
	after := readObjectWithout(t, out, "page0/s1", "html", "text", "origins")
	if !reflect.DeepEqual(before, after) {
		t.Errorf("read of page0/s1 outside its text changed:\n before %v\n after  %v", before, after)
	}
	for _, at := range []string{"page0/s1", "page0"} {
		p := replaceAndBack(at, "one", "two")
		if parts, _ := replaceBackPage(t, src, p); len(parts) != 0 {
			t.Errorf("%s: replace and back wrote %v, want nothing", at, parts)
		}
	}
}

// TestTextReplaceFallbacksKeepBytes is the hunt7 follow-up row for the
// cases text.replace once emitted the whole Text for: a match that
// merges runs (it crosses a cp marker; when the next paragraph has no
// marker of its own, the dropped marker goes back where the merged run
// ends, so that paragraph keeps its format), one that crosses text
// nodes (a comment between them) and one inside a CDATA section. Each
// changes the stored Text only from the match's start to its end, the stored
// CR LF and character reference elsewhere kept, and replacing it back
// writes nothing (R2) where the text then reads as the input's (not
// after a merge of runs, whose format the back replace cannot undo).
func TestTextReplaceFallbacksKeepBytes(t *testing.T) {
	const stored = "<Text><pp IX='0'/><cp IX='0'/>Title<cp IX='1'/> red\r\n<pp IX='1'/><cp IX='2'/>item two\tend&#32;<fld IX='0'>3</fld>\n</Text>"
	cases := []struct {
		name, text, sel, with, span, repl string
		// back is whether replacing back reads as the input: a
		// merge of runs is not undone by replacing the text back
		// (the merged run keeps the first run's format).
		back bool
	}{
		{"merges runs", stored, "le re", "X", "le<cp IX='1'/> re", "X", false},
		// The next paragraph has no cp marker of its own: it stays
		// under cp 1 by that marker put back where the merged run
		// ends (60973.vsdx "Location").
		{"merges runs before an unmarked paragraph", strings.Replace(stored, "<cp IX='2'/>", "", 1), "le re", "X", "le<cp IX='1'/> red\r\n", "Xd<cp IX='1'/>\r\n", false},
		{"crosses text nodes", strings.Replace(stored, "two", "t<!--c-->wo", 1), "two", "2", "t<!--c-->wo", "2", true},
		{"in CDATA", strings.Replace(stored, "two\tend", "<![CDATA[two\tend]]>", 1), "two", "2", "<![CDATA[two\tend]]>", "2<![CDATA[\tend]]>", true},
	}
	for _, c := range cases {
		src := vsdxtest.Patched(t, "v7-text", map[string][2]string{"visio/pages/page1.xml": {
			"<Text><pp IX='0'/><cp IX='0'/>Title<cp IX='1'/> red\n<pp IX='1'/><cp IX='2'/>item two\tend <fld IX='0'>3</fld>\n</Text>",
			c.text,
		}})
		in := pagePart(t, src)
		if !strings.Contains(in, c.span) {
			t.Fatalf("%s: fixture has no %q", c.name, c.span)
		}
		_, got := replaceBackPage(t, src, replacePlan("page0/s1", c.sel, c.with, 0, false))
		if want := strings.Replace(in, c.span, c.repl, 1); got != want {
			i := strings.Index(got, "<Text>")
			t.Errorf("%s: Text after replace = %q, want %q", c.name, got[max(i, 0):min(len(got), max(i, 0)+len(c.text)+10)], strings.Replace(c.text, c.span, c.repl, 1))
		}
		if !c.back {
			continue
		}
		if parts, _ := replaceBackPage(t, src, replaceAndBack("page0/s1", c.sel, c.with)); len(parts) != 0 {
			t.Errorf("%s: replace and back wrote %v, want nothing", c.name, parts)
		}
	}
}

// TestTextSetReadHTMLAfterReplaceV2 is the B78 row for R8: after
// text.replace "Process" to "Step" on V2 s1 (which showed its master's
// italic text), text.set with the html read shows for s1
// (`<p><i>Step</i></p>`) writes nothing. Visio unconfirmed (the
// master's rows applying to the local Text).
func TestTextSetReadHTMLAfterReplaceV2(t *testing.T) {
	src := vsdxtest.Fixture(t, "v2-master")
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if _, err := apply.Run(src, replacePlan("page0/s1", "Process", "Step", 0, false), apply.Options{Out: out}); err != nil {
		t.Fatalf("replace: %v", err)
	}
	data, err := os.ReadFile(out)
	if err != nil {
		t.Fatal(err)
	}
	html, _ := textSetObject(t, data, "page0", "page0/s1")["html"].(string)
	if html != "<p><i>Step</i></p>" {
		t.Errorf("read html after replace = %q, want <p><i>Step</i></p>", html)
	}
	p := &ops.Plan{Ops: []ops.Spec{&ops.TextSetSpec{At: "page0/s1", HTML: html}}}
	if parts, _ := replaceBackPage(t, out, p); len(parts) != 0 {
		t.Errorf("text.set of read's html wrote %v, want nothing", parts)
	}
}

// TestTextSetReadHTMLKeepsLocalOverMaster is the B90 row for a local
// cell equal to the text style but not to the master: V2 s1 with its
// own Character row 0 Style 0 over the master's italic reads
// `<p>Process</p>` (upright, as the style); text.set of that html
// writes nothing (R8), and with only the word changed writes the Text
// and leaves the Character section as stored, so the italic stays
// off. Visio unconfirmed.
func TestTextSetReadHTMLKeepsLocalOverMaster(t *testing.T) {
	const local = "<Section N='Character'><Row IX='0'><Cell N='Style' V='0'/></Row></Section>"
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{"visio/pages/page1.xml": {
		"<Cell N='PinY' V='9'/></Shape>",
		"<Cell N='PinY' V='9'/>" + local + "<Text><cp IX='0'/>Process\n</Text></Shape>",
	}})
	if parts, _ := replaceBackPage(t, src, textSetPlan("page0/s1", "<p>Process</p>")); len(parts) != 0 {
		t.Errorf("text.set of read's html wrote %v, want nothing", parts)
	}
	_, page := replaceBackPage(t, src, textSetPlan("page0/s1", "<p>Step</p>"))
	if !strings.Contains(page, local+"<Text><cp IX='0'/>Step\n</Text>") {
		t.Errorf("page after the words-only text.set = %q, want the Character section as stored and Text Step", page)
	}
}

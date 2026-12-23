package apply

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// field returns an a:fld of the type typ showing s, as PowerPoint writes
// one.
func field(typ, s string) string {
	return `<a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="` + typ + `"><a:rPr lang="en-US"/><a:pPr/><a:t>` + s + `</a:t></a:fld>`
}

// fieldPH is the placeholder read shows for the field at addr.
func fieldPH(addr, shown string) string {
	return `<opaque data-ref="` + addr + `" data-kind="field" data-text="` + shown + `"></opaque>`
}

// fieldSlide returns a slide with a plain shape s2, a shape s3 with a slide
// number formatted as its neighbours and a date in bold, one s4 with a
// field and an equation, and a table s5 with a field in row 1, cell 2.
func fieldSlide() []byte {
	run := func(s string) string { return `<a:r><a:rPr lang="en-US"/><a:t>` + s + `</a:t></a:r>` }
	body := func(inner string) string {
		return `<p:txBody><a:bodyPr/><a:lstStyle/><a:p>` + inner + `</a:p></p:txBody>`
	}
	bold := strings.Replace(field("datetime1", "1/2/2026"), `lang="en-US"`, `lang="en-US" b="1"`, 1)
	cell := `<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p>` + run("Slide ") + field("slidenum", "1") + `</a:p></a:txBody><a:tcPr/></a:tc>`
	return pptxtest.Slide(
		pptxtest.Shape(2, "Title"),
		textBox("3", "", body(run("Page ")+field("slidenum", "1")+run(" on ")+bold)),
		strings.Replace(textBox("4", "", body(run("a ")+lawEqInline+run(" b ")+field("slidenum", "1"))), "<p:sp>", `<p:sp xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main">`, 1),
		pptxtest.TableFrame(5, pptxtest.TblPr+pptxtest.Grid(2)+pptxtest.Row(pptxtest.Cell("", "a"), cell)+pptxtest.Row(pptxtest.Cell("", "b"), pptxtest.Cell("", "c"))),
	)
}

// TestLawsFieldText runs the equation text suite on texts with fields:
// identity, read after write of text beside a field, untargeted bytes,
// atomicity and sequencing.
func TestLawsFieldText(t *testing.T) {
	var rep laws.Report
	eqTextSuite().Check(t, pptxtest.Deck(t, fieldSlide()), 79, &rep)
	if rep.Targets < 3 || rep.IdentityPlans != 1 || rep.InverseOK != rep.Targets || rep.InverseRefused != 0 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
		t.Errorf("laws exercised too little: %s", rep.String())
	}
	t.Log(rep.String())
}

// fieldRun applies the ops as one plan to the field slide and returns the
// result, the error object of a refusal, and the slide written ("" for
// none).
func fieldRun(t *testing.T, ops ...map[string]any) (*Result, *cli.Error, string) {
	t.Helper()
	plan, err := json.Marshal(map[string]any{"ops": ops})
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(t.TempDir(), "out.pptx")
	res, err := Run(pptxtest.Deck(t, fieldSlide()), plan, Options{Out: out})
	if err != nil {
		return nil, oneError(err), ""
	}
	if _, err := os.Stat(out); err != nil {
		return res, nil, ""
	}
	return res, nil, eqSlideXML(t, out)
}

// TestFieldText: rewriting text around a field keeps the field; one left
// out is refused by address, one listed in delete is deleted and listed
// as the input numbered it, whatever the plan did before, and one that
// goes with its table row is listed too.
func TestFieldText(t *testing.T) {
	const at, f1, f2 = "slide1/s3", "slide1/s3/field:1", "slide1/s3/field:2"
	num, date := field("slidenum", "1"), strings.Replace(field("datetime1", "1/2/2026"), `lang="en-US"`, `lang="en-US" b="1"`, 1)
	read := `<p lang="en-US">Page ` + fieldPH(f1, "1") + ` on <b>` + fieldPH(f2, "1/2/2026") + `</b></p>`
	if got := eqHTMLOf(t, pptxtest.Deck(t, fieldSlide()), at); got != read {
		t.Fatalf("read:\n got %s\nwant %s", got, read)
	}
	set := func(html string, del ...string) map[string]any {
		op := map[string]any{"op": "text.set", "at": at, "html": html}
		if del != nil {
			op["delete"] = del
		}
		return op
	}

	res, ce, xml := fieldRun(t, set(strings.Replace(read, "Page", "Slide", 1)))
	if ce != nil || len(res.Deleted) != 0 || !strings.Contains(xml, num) || !strings.Contains(xml, date) || !strings.Contains(xml, "<a:t>Slide </a:t>") {
		t.Errorf("text beside: %v %v\n%s", res, ce, xml)
	}
	if _, ce, _ := fieldRun(t, set("<p>Page 1 on today</p>")); ce == nil || ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0].html" || ce.Detail != f1+", "+f2 {
		t.Errorf("left out: %+v", ce)
	}
	if _, ce, _ := fieldRun(t, set(read, f1)); ce == nil || ce.Code != cli.CodeNotFound || ce.Path != "ops[0].delete[0]" {
		t.Errorf("kept and deleted: %+v", ce)
	}

	// The first op puts the date first, so it is field:1 for the second.
	res, ce, xml = fieldRun(t,
		set(`<p lang="en-US"><b>`+fieldPH(f2, "")+`</b>: `+fieldPH(f1, "")+`</p>`),
		set(`<p lang="en-US">Page `+fieldPH(f2, "")+`</p>`, f1))
	if ce != nil || !slices.Equal(res.Deleted, []string{f2}) || !strings.Contains(xml, num) || strings.Contains(xml, date) {
		t.Errorf("renumbered delete: %v %v\n%s", res, ce, xml)
	}

	res, ce, _ = fieldRun(t, map[string]any{"op": "row.delete", "at": "slide1/s5/row:1"})
	if ce != nil || !slices.Equal(res.Deleted, []string{"slide1/s5/row:1/cell:2/field:1"}) {
		t.Errorf("row.delete: %v %v", res, ce)
	}
	_, ce, xml = fieldRun(t, map[string]any{"op": "text.set", "at": "slide1/s5/row:1/cell:2", "html": `<p>No. ` + fieldPH("slide1/s5/row:1/cell:2/field:1", "") + `</p>`})
	if ce != nil || !strings.Contains(xml, `<a:t>No. </a:t></a:r><a:fld `) {
		t.Errorf("cell: %v\n%s", ce, xml)
	}

	// A copy the plan made is named through its alias, and what is deleted
	// from it was not the input's; new html has no field to name.
	dup := map[string]any{"op": "object.duplicate", "at": at, "as": "d"}
	res, ce, xml = fieldRun(t, dup, map[string]any{"op": "text.set", "at": "$d", "html": "<p>p. " + fieldPH("$d/field:1", "") + "</p>", "delete": []string{"$d/field:2"}})
	if ce != nil || len(res.Deleted) != 0 || strings.Count(xml, `type="datetime1"`) != 1 {
		t.Errorf("copy: %v %v\n%s", res, ce, xml)
	}
	if _, ce, _ := fieldRun(t, map[string]any{"op": "object.add", "at": "slide1", "kind": "shape", "name": "New", "geom": "rect", "box": []int{1, 2, 30, 40}, "html": "<p>" + fieldPH(f1, "1") + "</p>"}); ce == nil || ce.Path != "ops[0].html" {
		t.Errorf("object.add: %+v", ce)
	}
}

// TestFieldReplace: text.replace works on the text beside a field and
// refuses a match that takes one in, saying what it is.
func TestFieldReplace(t *testing.T) {
	replace := func(sel string) map[string]any {
		return map[string]any{"op": "text.replace", "at": "slide1/s3", "select": sel, "with": "x"}
	}
	res, ce, xml := fieldRun(t, replace("Page"))
	if ce != nil || len(res.Changed) != 1 || !strings.Contains(xml, `<a:t>x </a:t></a:r>`+field("slidenum", "1")) {
		t.Errorf("beside: %v %v\n%s", res, ce, xml)
	}
	if _, ce, _ := fieldRun(t, replace("Page 1")); ce == nil || ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0].select" || !strings.Contains(ce.Message, `a field (a:fld type "slidenum")`) {
		t.Errorf("across: %+v", ce)
	}
}

// TestFieldNotes: a field in the speaker notes is slide2/field:1; the notes
// written round it keep it, and html without it is refused, since
// slide.set_speaker_notes has no delete.
func TestFieldNotes(t *testing.T) {
	const part = "ppt/notesSlides/notesSlide1.xml"
	all := map[string][]byte{}
	for n, b := range deckParts(t, testdeck.Notes(t)) {
		all[strings.TrimPrefix(n, "/")] = []byte(b)
	}
	old := string(all[part])
	i := strings.Index(old, `type="body"`)
	i += strings.Index(old[i:], "<a:p>") + len("<a:p>")
	all[part] = []byte(old[:i] + field("datetime1", "today") + old[i:])
	path := testdeck.MinimalWith(t, all)
	if s := summary(t, path); !strings.Contains(s, `slide2/field:1`) {
		t.Fatalf("read shows no field in the notes: %s", s)
	}
	set := func(html string) error {
		plan, err := json.Marshal(map[string]any{"ops": []any{map[string]any{"op": "slide.set_speaker_notes", "at": "slide2", "html": html}}})
		if err != nil {
			t.Fatal(err)
		}
		_, err = Run(path, plan, Options{})
		return err
	}
	if ce := oneError(set("<p>New</p>")); ce == nil || ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0].html" || ce.Detail != "slide2/field:1" {
		t.Errorf("left out: %+v", ce)
	}
	if err := set(`<p lang="en-US">New ` + fieldPH("slide2/field:1", "") + `</p>`); err != nil {
		t.Fatal(err)
	}
	if s := deckParts(t, path)["/"+part]; !strings.Contains(s, `New </a:t></a:r>`+field("datetime1", "today")) {
		t.Errorf("notes slide:\n%s", s)
	}
}

// TestFieldTitle: the slide list's titles still hold a field's text.
func TestFieldTitle(t *testing.T) {
	s := strings.Replace(pptxtest.Shape(2, "Slide "), "</a:r></a:p>", "</a:r>"+field("slidenum", "4")+"</a:p>", 1)
	s = strings.Replace(s, "<p:nvPr/>", `<p:nvPr><p:ph type="title"/></p:nvPr>`, 1)
	path := pptxtest.Deck(t, pptxtest.Slide(s))
	if got := summary(t, path); !strings.Contains(got, `"title":"Slide 4"`) {
		t.Errorf("summary: %s", got)
	}
}

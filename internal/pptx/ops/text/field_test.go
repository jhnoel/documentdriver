package text

import (
	"errors"
	"strings"
	"testing"
)

// fldXML is a slide number field with the attributes PowerPoint writes.
const fldXML = `<a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:rPr lang="en-US" smtClean="0"/><a:pPr/><a:t>3</a:t></a:fld>`

// fldPH is field n of slide1/s3 as read shows it.
func fldPH(n, shown string) string {
	return `<opaque data-ref="slide1/s3/field:` + n + `" data-kind="field" data-text="` + shown + `"></opaque>`
}

// fieldBody returns a shape with one paragraph holding inner.
func fieldBody(inner string) string {
	return sp(`<p:txBody><a:bodyPr/><a:lstStyle/><a:p>` + inner + `</a:p></p:txBody>`)
}

// TestFieldPlaceholders: a field shows as a placeholder in its own
// formatting and stays a field through every edit that sends it back,
// moved or formatted; its data-text changes nothing.
func TestFieldPlaceholders(t *testing.T) {
	run := func(s string) string { return `<a:r><a:rPr lang="en-US"/><a:t>` + s + `</a:t></a:r>` }
	src := fieldBody(run("Page ") + fldXML + run(" of 9"))
	read := `<p lang="en-US">Page ` + fldPH("1", "3") + ` of 9</p>`
	f := newFake(t, src)
	if got := RenderAt(ReadBody(f.body(0)), "slide1/s3"); got != read {
		t.Fatalf("read:\n got %s\nwant %s", got, read)
	}
	for _, c := range []struct{ name, html, want string }{
		{"identity", read, run("Page ") + fldXML + run(" of 9")},
		{"data-text and data-kind left out", strings.Replace(read, ` data-kind="field" data-text="3"`, "", 1), run("Page ") + fldXML + run(" of 9")},
		{"another data-text", strings.Replace(read, `data-text="3"`, `data-text="7"`, 1), run("Page ") + fldXML + run(" of 9")},
		{"text beside it", strings.Replace(read, "Page ", "Slide ", 1), run("Slide ") + fldXML + run(" of 9")},
		{"moved", `<p lang="en-US">` + fldPH("1", "3") + ` is the page</p>`, fldXML + run(" is the page")},
		{"bold", `<p lang="en-US">Page <b>` + fldPH("1", "3") + `</b> of 9</p>`,
			run("Page ") + strings.Replace(fldXML, `lang="en-US" smtClean="0"`, `lang="en-US" b="1" smtClean="0"`, 1) + run(" of 9")},
	} {
		f := newFake(t, src)
		if err := SetAt(f, c.html, nil, "slide1/s3", nil); err != nil {
			t.Errorf("%s: %v", c.name, err)
			continue
		}
		if want := fieldBody(c.want); f.xml(0) != want {
			t.Errorf("%s:\n got %s\nwant %s", c.name, f.xml(0), want)
		}
	}
}

// TestFieldRefusals: a field left out is refused unless delete lists it,
// and a data-ref that names none, or one twice, names nothing.
func TestFieldRefusals(t *testing.T) {
	src := fieldBody(`<a:r><a:t>Page </a:t></a:r>` + fldXML)
	at := "slide1/s3"
	var me *MissingError
	f := newFake(t, src)
	if err := SetAt(f, "<p>Page 3</p>", nil, at, nil); !errors.As(err, &me) || strings.Join(me.Refs, " ") != at+"/field:1" || !strings.Contains(err.Error(), "to remove the field") {
		t.Errorf("left out: %v", err)
	}
	for _, c := range []struct {
		name, html string
		del        []string
	}{
		{"past the last", "<p>" + fldPH("2", "") + "</p>", nil},
		{"twice", "<p>" + fldPH("1", "") + fldPH("1", "") + "</p>", nil},
		{"an equation", "<p>" + eqPH("1") + "</p>", nil},
		{"delete names none", "<p>x</p>", []string{at + "/field:2"}},
		{"kept and deleted", "<p>" + fldPH("1", "") + "</p>", []string{at + "/field:1"}},
	} {
		var re *RefError
		if err := SetAt(f, c.html, nil, at, c.del); !errors.As(err, &re) {
			t.Errorf("%s: %v", c.name, err)
		}
	}
	if f.replaces != 0 {
		t.Error("a refusal wrote")
	}
	if err := SetAt(f, "<p>Page 3</p>", nil, at, []string{at + "/field:1"}); err != nil || strings.Contains(f.xml(0), "a:fld") {
		t.Errorf("delete: %v\n%s", err, f.xml(0))
	}
}

// TestFieldBeside: fields and equations of one text are numbered apart,
// and text.replace works beside a field but never on one.
func TestFieldBeside(t *testing.T) {
	src := fieldBody(strings.Replace(fldXML, "slidenum", "datetime1", 1) + `<a:r><a:t>a </a:t></a:r>` + eqInline + `<a:r><a:t> b</a:t></a:r>` + fldXML)
	f := newFake(t, src)
	read := RenderAt(ReadBody(f.body(0)), "slide1/s3")
	for _, ref := range []string{"field:1", "equation:1", "field:2"} {
		if !strings.Contains(read, `"slide1/s3/`+ref+`"`) {
			t.Errorf("read shows no %s: %s", ref, read)
		}
	}
	if _, err := ReplaceText(f, "b", "c", false, 0); err != nil || f.xml(0) != strings.Replace(src, " b<", " c<", 1) {
		t.Errorf("beside a field: %v\n%s", err, f.xml(0))
	}
	if _, err := ReplaceText(f, "c3", "x", false, 0); !errors.Is(err, ErrCrossing) || !strings.Contains(err.Error(), "field") {
		t.Errorf("on a field: %v", err)
	}
	// Swapped, each keeps its own bytes.
	if err := SetAt(f, `<p lang="en-US">`+fldPH("2", "")+eqPH("1")+fldPH("1", "")+"</p>", nil, "slide1/s3", nil); err != nil || f.xml(0) != fieldBody(fldXML+eqInline+strings.Replace(fldXML, "slidenum", "datetime1", 1)) {
		t.Errorf("reordered: %v\n%s", err, f.xml(0))
	}
}

// TestFieldBranches: another mc:AlternateContent version with as many
// fields keeps its own; one without shows the field's text.
func TestFieldBranches(t *testing.T) {
	choice := fieldBody(`<a:r><a:t>Page </a:t></a:r>` + fldXML)
	other := strings.Replace(choice, "<a:t>3<", "<a:t>4<", 1)
	flat := fieldBody(`<a:r><a:t>Page 3</a:t></a:r>`)
	f := newFake(t, choice, other, flat)
	if err := SetAt(f, `<p>Slide <span lang="en-US">`+fldPH("1", "")+`</span></p>`, nil, "slide1/s3", nil); err != nil {
		t.Fatal(err)
	}
	for i, want := range []string{strings.Replace(choice, "Page", "Slide", 1), strings.Replace(other, "Page", "Slide", 1)} {
		if f.xml(i) != want {
			t.Errorf("version %d:\n got %s\nwant %s", i, f.xml(i), want)
		}
	}
	if got := f.html(2); got != `<p>Slide <span lang="en-US">3</span></p>` {
		t.Errorf("version without a field: %s", got)
	}
}

// TestFieldInAlternateContent: a field in a paragraph's own
// mc:AlternateContent shows as plain text, and no edit makes it plain text
// or drops it: what touches its paragraph is refused, what does not keeps it.
func TestFieldInAlternateContent(t *testing.T) {
	const ac = `<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">` + fldXML + `</mc:Choice><mc:Fallback>` + fldXML + `</mc:Fallback></mc:AlternateContent>`
	src := fieldBody(`<a:r><a:rPr lang="en-US"/><a:t>Page </a:t></a:r>` + ac + `</a:p><a:p><a:r><a:t>Second</a:t></a:r>`)
	const first = `<p lang="en-US">Page 3</p>`
	f := newFake(t, src)
	for _, h := range []string{`<p lang="en-US">Slide 3</p><p>Second</p>`, "<p>Second</p>", "<p>Second</p>" + first, `<p lang="en-US"><b>Page 3</b></p>`, ""} {
		if err := SetAt(f, h, nil, "slide1/s3", nil); !errors.Is(err, ErrUnsupported) {
			t.Errorf("%q: %v", h, err)
		}
	}
	if _, err := ReplaceText(f, "3", "4", false, 0); !errors.Is(err, ErrCrossing) {
		t.Errorf("replace: %v", err)
	}
	if f.replaces != 0 {
		t.Error("a refusal wrote")
	}
	if err := SetAt(f, first+"<p>Third</p>", nil, "slide1/s3", nil); err != nil || f.xml(0) != strings.Replace(src, "Second", "Third", 1) {
		t.Errorf("beside it: %v\n%s", err, f.xml(0))
	}
}

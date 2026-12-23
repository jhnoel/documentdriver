package apply

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"math/rand/v2"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// Equations of the fixture: pandoc's test/pptx-reader/equations.pptx
// slide1 s3 holds an inline equation between runs and a display
// equation in a paragraph of its own.
const (
	lawEqInline  = `<a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>n</m:t></m:r></m:den></m:f></m:oMath></a14:m>`
	lawEqDisplay = `<a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E</m:t></m:r><m:r><m:t>=</m:t></m:r><m:r><m:t>m</m:t></m:r></m:oMath></m:oMathPara></a14:m>`
)

// eqPicture is the fill of PowerPoint's picture fallback, without the image.
const eqPicture = `<a:blipFill><a:blip/><a:stretch><a:fillRect/></a:stretch></a:blipFill>`

// eqSlide returns a slide with a plain shape s2 and three equation
// shapes, reduced from corpus decks:
//
//   - s3, pandoc's equations.pptx slide1 s3: an a14 choice and no
//     fallback, two equations among text;
//   - s4, LibreOffice's import-characters.pptx slide1 s5: an equation in
//     a shape outside mc:AlternateContent, a14 declared on the shape;
//   - s5, Apache POI stress013.pptx slide5 s34 (as mcTextSlide's s3):
//     an a14 choice holding the equation and a fallback filled with a
//     picture of it (its image left out), with one transparent space of
//     text.
func eqSlide() []byte {
	para := func(inner string) string {
		return `<a:p><a:pPr marL="0" indent="0"><a:buNone/></a:pPr>` + inner + `</a:p>`
	}
	run := func(s string) string { return `<a:r><a:rPr lang="en-US"/><a:t>` + s + `</a:t></a:r>` }
	body := func(paras ...string) string {
		return `<p:txBody><a:bodyPr/><a:lstStyle/>` + strings.Join(paras, "") + `</p:txBody>`
	}
	pandoc := `<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">` +
		textBox("3", "", body(para(run("The mean is ")+lawEqInline+run(" here.")), para(lawEqDisplay), para(run("After the equations.")))) +
		`</mc:Choice></mc:AlternateContent>`
	bare := strings.Replace(textBox("4", "", body(para(lawEqDisplay+`<a:endParaRPr lang="en-US"/>`))), "<p:sp>", `<p:sp xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main">`, 1)
	picture := `<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t> </a:t></a:r></a:p></p:txBody>`
	return pptxtest.Slide(
		pptxtest.Shape(2, "Title"),
		pandoc,
		bare,
		mcShape(textBox("5", "<a:noFill/>", body(`<a:p><a:pPr/>`+lawEqDisplay+`<a:endParaRPr lang="en-US" sz="3600"/></a:p>`)), textBox("5", eqPicture, picture)),
	)
}

// reHeldRefs finds a placeholder's data-ref.
var reHeldRefs = regexp.MustCompile(`data-ref="[^"]*(equation|field):[0-9]+"`)

// eqTextSuite is the shape text suite on equations and fields: its value
// is the html, shown with each kind numbered where it stands (read after
// a write numbers them so), varied by text written just before the first
// placeholder, which keeps each one, in its order.
func eqTextSuite() *laws.Suite[string] {
	s := shapeTextSuite()
	s.Name = "equation text"
	s.Show = func(v string) string {
		n := map[string]int{}
		return reHeldRefs.ReplaceAllStringFunc(v, func(ref string) string {
			kind := reHeldRefs.FindStringSubmatch(ref)[1]
			n[kind]++
			return `data-ref="` + kind + `:` + strconv.Itoa(n[kind]) + `"`
		})
	}
	s.Vary = func(rng *rand.Rand, _ laws.Target, cur string) string {
		tag := fmt.Sprintf("law %d ", rng.IntN(10000))
		if i := strings.Index(cur, "<opaque"); i >= 0 {
			return cur[:i] + tag + cur[i:]
		}
		return cur + "<p>" + tag + "</p>"
	}
	return s
}

// TestLawsEquationText runs the shape text suite on equation shapes:
// identity (read's html, placeholders included, sent back writes
// nothing, the picture fallback included), read after write of text
// beside an equation (each equation keeps its bytes), untargeted bytes,
// atomicity and sequencing.
func TestLawsEquationText(t *testing.T) {
	var rep laws.Report
	eqTextSuite().Check(t, pptxtest.Deck(t, eqSlide()), 73, &rep)
	if rep.Targets != 4 || rep.IdentityPlans != 1 || rep.InverseOK != 4 || rep.InverseRefused != 0 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
		t.Errorf("laws exercised too little: %s", rep.String())
	}
	t.Log(rep.String())
}

// eqApply applies one text.set to the deck at src, writing dst, and
// returns the error object, nil on success.
func eqApply(t *testing.T, src, dst string, op map[string]any) *cli.Error {
	t.Helper()
	b, err := json.Marshal(map[string]any{"ops": []any{op}})
	if err != nil {
		t.Fatal(err)
	}
	_, err = Run(src, b, Options{Out: dst})
	if err == nil {
		return nil
	}
	var ce *cli.Error
	if !errors.As(err, &ce) {
		t.Fatalf("%v: not a contract error: %v", op, err)
	}
	return ce
}

// eqHTMLOf returns the html read shows for the object at addr of the
// deck at path.
func eqHTMLOf(t *testing.T, path, addr string) string {
	t.Helper()
	vs, err := lawShapeTexts(path)
	if err != nil {
		t.Fatal(err)
	}
	for _, v := range vs {
		if v.Target.Addr == addr {
			return v.V
		}
	}
	t.Fatalf("%s: no html for %s", path, addr)
	return ""
}

// eqSlideXML returns the slide part of the deck at path.
func eqSlideXML(t *testing.T, path string) string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	pt, err := p.Part("/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	b, err := pt.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestEquationPlaceholders drives text.set through Run as an agent
// does: read shows each equation as a placeholder with its address;
// an equation left out is refused (operation_failed at html, detail
// listing it), deleted when delete lists it (in that shape only), and a
// data-ref or delete entry naming nothing is not_found at its path. A
// picture fallback refuses a deletion.
func TestEquationPlaceholders(t *testing.T) {
	src := pptxtest.Deck(t, eqSlide())
	dir := t.TempDir()
	out := filepath.Join(dir, "out.pptx")
	ph := func(addr string) string {
		return `<opaque data-ref="` + addr + `" data-kind="equation"></opaque>`
	}
	h3 := eqHTMLOf(t, src, "slide1/s3")
	want3 := `<p style="margin-left:0pt;text-indent:0pt" data-bullet="none" lang="en-US">The mean is ` + ph("slide1/s3/equation:1") + ` here.</p>` +
		`<p style="margin-left:0pt;text-indent:0pt" data-bullet="none">` + ph("slide1/s3/equation:2") + `</p>` +
		`<p style="margin-left:0pt;text-indent:0pt" data-bullet="none" lang="en-US">After the equations.</p>`
	if h3 != want3 {
		t.Fatalf("read:\n got %s\nwant %s", h3, want3)
	}
	if h := eqHTMLOf(t, src, "slide1/s4"); !strings.Contains(h, ph("slide1/s4/equation:1")) {
		t.Errorf("an equation outside mc:AlternateContent: %s", h)
	}
	if h := eqHTMLOf(t, src, "slide1/s5"); h != "<p>"+ph("slide1/s5/equation:1")+"</p>" {
		t.Errorf("an equation with a picture fallback: %s", h)
	}

	dropped := strings.Replace(h3, `<p style="margin-left:0pt;text-indent:0pt" data-bullet="none">`+ph("slide1/s3/equation:2")+`</p>`, "", 1)
	for _, c := range []struct {
		name       string
		op         map[string]any
		code, path string
		detail     string
	}{
		{"left out", map[string]any{"op": "text.set", "at": "slide1/s3", "html": dropped}, cli.CodeOperationFailed, "ops[0].html", "slide1/s3/equation:2"},
		{"names nothing", map[string]any{"op": "text.set", "at": "slide1/s3", "html": strings.Replace(h3, "equation:2", "equation:3", 1)}, cli.CodeNotFound, "ops[0].html", ""},
		{"another shape's", map[string]any{"op": "text.set", "at": "slide1/s4", "html": h3}, cli.CodeNotFound, "ops[0].html", ""},
		{"delete names nothing", map[string]any{"op": "text.set", "at": "slide1/s3", "html": dropped, "delete": []string{"slide1/s3/equation:2", "slide1/s4/equation:1"}}, cli.CodeNotFound, "ops[0].delete[1]", ""},
		{"picture fallback", map[string]any{"op": "text.set", "at": "slide1/s5", "html": "<p>x</p>", "delete": []string{"slide1/s5/equation:1"}}, cli.CodeOperationFailed, "ops[0].delete", ""},
	} {
		ce := eqApply(t, src, out, c.op)
		if ce == nil || ce.Code != c.code || ce.Path != c.path || ce.Detail != c.detail {
			t.Errorf("%s: %+v", c.name, ce)
		}
		if _, err := os.Stat(out); err == nil {
			t.Errorf("%s: a refused plan wrote", c.name)
		}
	}

	plan, err := json.Marshal(map[string]any{"ops": []any{map[string]any{"op": "text.set", "at": "slide1/s3", "html": dropped, "delete": []string{"slide1/s3/equation:2"}}}})
	if err != nil {
		t.Fatal(err)
	}
	res, err := Run(src, plan, Options{Out: out})
	if err != nil {
		t.Fatalf("delete: %v", err)
	}
	if strings.Join(res.Deleted, " ") != "slide1/s3/equation:2" {
		t.Errorf("deleted: %v", res.Deleted)
	}
	if got := eqHTMLOf(t, out, "slide1/s3"); got != dropped {
		t.Errorf("read after delete:\n got %s\nwant %s", got, dropped)
	}
	before, after := eqSlideXML(t, src), eqSlideXML(t, out)
	if strings.Count(after, lawEqDisplay) != strings.Count(before, lawEqDisplay)-1 || !strings.Contains(after, lawEqInline) {
		t.Errorf("delete removed other than the one equation:\n%s", after)
	}
	// Only shape s3 changed.
	cut := func(s string) string {
		i := strings.Index(s, `<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:a14`)
		j := strings.Index(s[i:], "</mc:AlternateContent>") + i
		return s[:i] + s[j:]
	}
	if !bytes.Equal([]byte(cut(before)), []byte(cut(after))) {
		t.Errorf("bytes outside the shape changed")
	}
}

// TestStalePicture: an edit of a text PowerPoint keeps a picture of leaves
// the picture version's bytes as they were and reports stale-picture; one
// the plan takes back reports nothing and writes the input.
func TestStalePicture(t *testing.T) {
	src := pptxtest.Deck(t, eqSlide())
	fallback := func(path string) string {
		s := eqSlideXML(t, path)
		i := strings.LastIndex(s, "<mc:Fallback>")
		return s[i : i+strings.Index(s[i:], "</mc:Fallback>")]
	}
	shown := eqHTMLOf(t, src, "slide1/s5")
	set := func(html string) map[string]any {
		return map[string]any{"op": "text.set", "at": "slide1/s5", "html": html}
	}
	edited := strings.Replace(shown, "<p>", "<p>Mass is ", 1)
	for _, c := range []struct {
		name  string
		ops   []any
		stale bool
	}{
		{"text.set", []any{set(edited)}, true},
		{"object.set", []any{map[string]any{"op": "object.set", "at": "slide1/s5", "html": strings.ReplaceAll(edited, "slide1/s5/", "")}}, true},
		{"text.replace", []any{set(strings.Replace(edited, "Mass", "Weight", 1)), map[string]any{"op": "text.replace", "at": "slide1/s5", "select": "Weight", "with": "Mass"}}, true},
		{"taken back", []any{set(edited), set(shown)}, false},
		{"unchanged", []any{set(shown)}, false},
		{"another shape", []any{map[string]any{"op": "text.set", "at": "slide1/s2", "html": "<p>x</p>"}}, false},
	} {
		plan, err := json.Marshal(map[string]any{"ops": c.ops})
		if err != nil {
			t.Fatal(err)
		}
		out := filepath.Join(t.TempDir(), "out.pptx")
		res, err := Run(src, plan, Options{Out: out})
		if err != nil {
			t.Errorf("%s: %v", c.name, err)
			continue
		}
		var got []string
		for _, h := range res.Hazards {
			got = append(got, fmt.Sprintf("%s %s %v", h.Kind, h.ID, h.New))
		}
		want := ""
		if c.stale {
			want = "stale-picture slide1/s5 true"
		}
		if strings.Join(got, ", ") != want {
			t.Errorf("%s: hazards %v, want %q", c.name, got, want)
		}
		if _, err := os.Stat(out); err != nil {
			continue // nothing to write
		}
		if a, b := fallback(src), fallback(out); a != b {
			t.Errorf("%s: the picture version changed:\n%s", c.name, b)
		}
		if h := eqHTMLOf(t, out, "slide1/s5"); strings.Contains(h, "Mass is") != c.stale {
			t.Errorf("%s: read shows %s", c.name, h)
		}
	}
}

// TestStalePictureCopies: a copy made of a text whose picture is stale (the
// object's, a group's, a slide's, a copy's) is reported too, and one made
// before the edit, whose picture is right, is not.
func TestStalePictureCopies(t *testing.T) {
	src := pptxtest.Deck(t, eqSlide())
	edit := map[string]any{"op": "text.set", "at": "slide1/s5", "html": strings.Replace(eqHTMLOf(t, src, "slide1/s5"), "<p>", "<p>Mass is ", 1)}
	dup := func(at, as string) map[string]any {
		return map[string]any{"op": "object.duplicate", "at": at, "as": as}
	}
	group := map[string]any{"op": "group.create", "name": "G", "at": []string{"slide1/s2", "slide1/s5"}, "as": "g"}
	for _, c := range []struct {
		name string
		ops  []any
		want string
	}{
		{"object", []any{edit, dup("slide1/s5", "a")}, "slide1/s5 slide1/s6"},
		{"copy of a copy", []any{edit, dup("slide1/s5", "a"), dup("$a", "b")}, "slide1/s5 slide1/s6 slide1/s7"},
		{"copied before", []any{dup("slide1/s5", "a"), edit}, "slide1/s5"},
		{"edited copy copied", []any{dup("slide1/s5", "a"), map[string]any{"op": "text.set", "at": "$a", "html": `<p>x <opaque data-ref="$a/equation:1"></opaque></p>`}, dup("$a", "b")}, "slide1/s6 slide1/s7"},
		{"group", []any{edit, group, dup("$g", "h")}, "slide1/s5 slide1/s9"},
		{"slide", []any{edit, map[string]any{"op": "slide.duplicate", "at": "slide1"}}, "slide1/s5 slide2/s5"},
	} {
		plan, err := json.Marshal(map[string]any{"ops": c.ops})
		if err != nil {
			t.Fatal(err)
		}
		res, err := Run(src, plan, Options{Out: filepath.Join(t.TempDir(), "out.pptx")})
		if err != nil {
			t.Errorf("%s: %v", c.name, err)
			continue
		}
		var got []string
		for _, h := range res.Hazards {
			if h.Kind == "stale-picture" {
				got = append(got, h.ID)
			}
		}
		if strings.Join(got, " ") != c.want {
			t.Errorf("%s: %v, want %s", c.name, got, c.want)
		}
	}
}

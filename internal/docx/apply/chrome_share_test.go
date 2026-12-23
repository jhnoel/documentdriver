package apply

import (
	"fmt"
	"maps"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// header.set, footer.set and their tracked deletion on a header or footer
// part two sections name (section.set_boundary splits a section so): the
// named section gets its own copy, and the other's story stays as it is.

// sharedFoot is a footer with stored paragraph ids, a link, a bookmark and
// another author's insertion.
const sharedFoot = `<w:p w14:paraId="1B000001"><w:r><w:t xml:space="preserve">See </w:t></w:r>` +
	`<w:hyperlink r:id="rId1"><w:r><w:t>the site</w:t></w:r></w:hyperlink></w:p>` +
	`<w:p w14:paraId="1B000002"><w:bookmarkStart w:id="7" w:name="foot"/><w:r><w:t>Foot two</w:t></w:r><w:bookmarkEnd w:id="7"/>` +
	`<w:ins w:id="40" w:author="Bea" w:date="2020-01-01T00:00:00Z"><w:r><w:t xml:space="preserve"> late</w:t></w:r></w:ins></w:p>`

// ownFoot is sharedFoot without the insertion.
var ownFoot = strings.Split(sharedFoot, "<w:ins ")[0] + "</w:p>"

// sharedFooterDoc writes a document of two sections that both name
// word/footer1.xml, its content foot, and returns its path.
func sharedFooterDoc(t *testing.T, foot string) string {
	t.Helper()
	path := chromeDocFrom(t, `<section data-section="1"><footer><p><a href="https://example.com/">x</a></p></footer><p>Body one</p><p>Body two</p></section>`)
	if err := runPlanIn(path, laws.Direct, `[{"op":"section.set_boundary","at":"`+docParas(t, path)[0]+`"}]`); err != nil {
		t.Fatal(err)
	}
	s := partText(t, path, "word/footer1.xml")
	start, end := strings.Index(s, "<w:p "), strings.LastIndex(s, "</w:p>")+len("</w:p>")
	return withPart(t, path, t.TempDir(), "word/footer1.xml", s[:start]+foot+s[end:])
}

// docParas are the ids of the body paragraphs of the document at path.
func docParas(t *testing.T, path string) []string {
	t.Helper()
	var out []string
	for _, m := range regexp.MustCompile(`paraId="([0-9A-F]{8})"`).FindAllStringSubmatch(partText(t, path, "word/document.xml"), -1) {
		out = append(out, m[1])
	}
	return out
}

// footerRels are the relationship ids of the document's footer
// references, in section order.
func footerRels(t *testing.T, path string) []string {
	t.Helper()
	var out []string
	for _, m := range regexp.MustCompile(`<w:footerReference [^>]*r:id="([^"]*)"`).FindAllStringSubmatch(partText(t, path, "word/document.xml"), -1) {
		out = append(out, m[1])
	}
	return out
}

// TestSharedStoryIsCopied sets and deletes one section's footer whose part
// both sections name.
func TestSharedStoryIsCopied(t *testing.T) {
	const site = `<p>See <a href=\"https://example.com/\">the site</a></p>`
	for _, tc := range []struct {
		name, mode, op string
		want           []string // the paragraphs with text of the copy
	}{
		{"set first", laws.Direct, `"footer.set","at":"section:1","html":"<p>Own</p>"`, []string{"Own"}},
		{"set last", laws.Direct, `"footer.set","at":"section:final","html":"<p>Own</p>"`, []string{"Own"}},
		{"tracked set", laws.Track, `"footer.set","at":"section:final","html":"` + site + `<p>Foot 2 late</p>"`, []string{"See the site", "Foot 2 late"}},
		{"paired set", laws.Track, `"footer.set","at":"section:final","html":"<p>See <a href=\"https://example.com/\">our site</a></p><p>Foot two</p>"`, []string{"See our site", "Foot two"}},
		{"tracked delete", laws.Track, `"footer.delete","at":"section:1"`, nil},
	} {
		t.Run(tc.name, func(t *testing.T) {
			foot := sharedFoot
			if tc.name == "paired set" {
				foot = ownFoot
			}
			in := sharedFooterDoc(t, foot)
			if ids := footerRels(t, in); len(ids) != 2 || ids[0] != ids[1] {
				t.Fatalf("the input's sections do not share a footer: %v", ids)
			}
			out := laws.Private(t, in)
			if err := runPlanIn(out, tc.mode, `[{"op":`+tc.op+`}]`); err != nil {
				t.Fatal(err)
			}
			if got, want := partText(t, out, "word/footer1.xml"), partText(t, in, "word/footer1.xml"); got != want {
				t.Errorf("the other section's footer changed:\n got %s\nwant %s", got, want)
			}
			if ids := footerRels(t, out); len(ids) != 2 || ids[0] == ids[1] {
				t.Errorf("footer references %v, want two parts", ids)
			}
			texts := storyTexts(t, out, "word/footer2.xml")
			texts = slices.DeleteFunc(texts, func(s string) bool { return s == "" })
			if !slices.Equal(texts, tc.want) {
				t.Errorf("the section's own footer reads %q, want %q", texts, tc.want)
			}
			own := partText(t, out, "word/footer2.xml")
			for _, id := range []string{`"1B00000`, `w:id="40"`, `w:bookmark`} {
				if strings.Contains(own, id) {
					t.Errorf("the copy keeps %s of the original:\n%s", id, own)
				}
			}
			if strings.Contains(own, "w:hyperlink") && !strings.Contains(partText(t, out, "word/_rels/footer2.xml.rels"), "https://example.com/") {
				t.Error("the copy's link has no relationship")
			}
		})
	}
}

// TestSharedStoryRejects rejects a tracked footer.set on a shared part:
// both sections read as before it.
func TestSharedStoryRejects(t *testing.T) {
	in := sharedFooterDoc(t, ownFoot)
	out := laws.Private(t, in)
	if err := runPlanIn(out, laws.Track, `[{"op":"footer.set","at":"section:final","html":"<p>Own</p>"}]`); err != nil {
		t.Fatal(err)
	}
	if err := runPlanIn(out, laws.Direct, `[{"op":"revision.reject","all":true}]`); err != nil {
		t.Fatal(err)
	}
	want := storyTexts(t, in, "word/footer1.xml")
	for _, part := range []string{"word/footer1.xml", "word/footer2.xml"} {
		if got := storyTexts(t, out, part); !slices.Equal(got, want) {
			t.Errorf("%s reads %q after reject, want %q", part, got, want)
		}
	}
}

// TestSharedStoryUnchanged leaves a shared part shared when the operation
// changes nothing, and when the section gives up its reference.
func TestSharedStoryUnchanged(t *testing.T) {
	for _, tc := range []struct{ name, mode, foot, op string }{
		{"same html", laws.Direct, ownFoot, `"footer.set","at":"section:final","html":"<p>See <a href='https://example.com/'>the site</a></p><p>Foot two</p>"`},
		{"same html tracked", laws.Track, ownFoot, `"footer.set","at":"section:final","html":"<p>See <a href='https://example.com/'>the site</a></p><p>Foot two</p>"`},
		{"empty deleted", laws.Track, `<w:p/>`, `"footer.delete","at":"section:1"`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			in := sharedFooterDoc(t, tc.foot)
			out := laws.Private(t, in)
			if err := runPlanIn(out, tc.mode, `[{"op":`+tc.op+`}]`); err != nil {
				t.Fatal(err)
			}
			if err := laws.SameParts(in, out, ""); err != nil {
				t.Error(err)
			}
		})
	}
	in := sharedFooterDoc(t, sharedFoot)
	out := laws.Private(t, in)
	if err := runPlanIn(out, laws.Direct, `[{"op":"footer.delete","at":"section:final"}]`); err != nil {
		t.Fatal(err)
	}
	if err := laws.SameParts(in, out, "word/document.xml"); err != nil {
		t.Error(err)
	}
}

// TestSharedStoryMadeInPlan sets the footer of a section the same plan
// split off, and takes the split back: the copy goes with it.
func TestSharedStoryMadeInPlan(t *testing.T) {
	path := chromeDocFrom(t, `<section data-section="1"><footer><p>Foot</p></footer><p>Body one</p><p>Body two</p></section>`)
	first := docParas(t, path)[0]
	split := `{"op":"section.set_boundary","at":"` + first + `"},{"op":"footer.set","at":"section:` + first + `","html":"<p>Own</p>"}`
	out := laws.Private(t, path)
	if err := runPlanIn(out, laws.Direct, `[`+split+`]`); err != nil {
		t.Fatal(err)
	}
	if got := storyTexts(t, out, "word/footer2.xml"); !slices.Equal(got, []string{"Own"}) {
		t.Errorf("the new section's footer reads %q", got)
	}
	out = laws.Private(t, path)
	if err := runPlanIn(out, laws.Direct, `[`+split+`,{"op":"section.set_boundary","at":"`+first+`","remove":true}]`); err != nil {
		t.Fatal(err)
	}
	if err := laws.SameParts(path, out, "word/document.xml"); err != nil {
		t.Error(err)
	}
}

// TestSharedStoryCopiesBounded: one plan copies shared parts up to
// StoryCopyLimit. The operation that would pass it is refused, the
// two copies before it are not.
func TestSharedStoryCopiesBounded(t *testing.T) {
	var filler strings.Builder
	for i := range docxedit.StoryCopyLimit * 2 / 5 / 8 {
		fmt.Fprintf(&filler, "%08x", i)
	}
	in := sharedFooterDoc(t, `<w:p/>`)
	at := docParas(t, in)[1]
	if err := runPlanIn(in, laws.Direct, `[{"op":"section.set_boundary","at":"`+at+`"},{"op":"paragraph.insert","at":"`+at+`","position":"after","html":"<p>Three</p>","as":"p"},{"op":"section.set_boundary","at":"$p"},{"op":"paragraph.insert","at":"$p","position":"after","html":"<p>Four</p>"}]`); err != nil {
		t.Fatal(err)
	}
	if ids := footerRels(t, in); len(ids) != 4 || ids[0] != ids[1] || ids[1] != ids[2] || ids[2] != ids[3] {
		t.Fatalf("the input's sections do not share a footer: %v", ids)
	}
	foot := partText(t, in, "word/footer1.xml")
	in = withPart(t, in, t.TempDir(), "word/footer1.xml", strings.Replace(foot, "</w:ftr>", "<!--"+filler.String()+"--></w:ftr>", 1))
	var ops []string
	for n := range 3 {
		ops = append(ops, fmt.Sprintf(`{"op":"footer.set","at":"section:%d","html":"<p>Own</p>"}`, n+1))
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		r, err := runText(in, opsText(t, in, mode, "["+strings.Join(ops, ",")+"]"), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if d := r.Diagnostic; r.Outcome != Rejected || d.Code != "operation_failed" || d.Path != "ops[2].at" || !strings.Contains(d.Message, "more than 64 MB") {
			t.Errorf("%s: three copies: %s %+v, want operation_failed at the third", mode, r.Outcome, d)
		}
	}
}

// TestSharedStoryReport applies plans to two sections that show one footer
// whose paragraphs have no address: a change of the footer is one of each
// section that names it, and a copy made for one section of that one only.
func TestSharedStoryReport(t *testing.T) {
	const foot = `<w:p><w:r><w:t>Foot</w:t></w:r><w:ins w:id="40" w:author="Bea" w:date="2020-01-01T00:00:00Z"><w:r><w:t> late</w:t></w:r></w:ins></w:p>`
	const boxed = `<w:p><w:r><w:t>Foot</w:t></w:r><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent>` + foot +
		`</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>`
	// A text box that is the second drawing of its footer until the first goes.
	const second = `<w:p w14:paraId="1B000001"><w:ins w:id="41" w:author="Bea" w:date="2020-01-01T00:00:00Z"><w:r><w:pict/></w:r></w:ins>` +
		`<w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent><w:p w14:paraId="1B000002"/></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>`
	for _, tc := range []struct {
		name, foot string
		op         ops.Spec
		want       []int // the sections whose stories changed
	}{
		{"the shared footer", foot, &ops.AcceptRevisions{All: true}, []int{1, 2}},
		{"the shared footer's text box", boxed, &ops.AcceptRevisions{All: true}, []int{1, 2}},
		{"the address of the shared footer's text box", second, &ops.RejectRevisions{All: true}, []int{1, 2}},
		{"the first section's copy", foot, &ops.SetFooter{At: "section:1", HTML: "<p>Own</p>"}, []int{1}},
		{"the last section's copy", foot, &ops.SetFooter{At: "section:final", HTML: "<p>Own</p>"}, []int{2}},
	} {
		in := sharedFooterDoc(t, tc.foot)
		r := applyResult(t, in, filepath.Join(t.TempDir(), "out.docx"), laws.Direct, tc.op)
		if r == nil {
			t.Fatalf("%s: rejected", tc.name)
		}
		if len(r.storiesBefore) != 2 || r.storiesBefore[1] != r.storiesBefore[2] {
			t.Errorf("%s: the sections do not show one story before: %x", tc.name, r.storiesBefore)
		}
		var got []int
		for n := 1; n <= 2; n++ {
			if r.storiesBefore[n] != r.storiesAfter[n] {
				got = append(got, n)
			}
		}
		if !slices.Equal(got, tc.want) {
			t.Errorf("%s: sections %v changed, want %v", tc.name, got, tc.want)
		}
	}
}

// TestStoryParagraphMarkup changes three paragraphs of a header two
// sections show: each is listed once, with the smallest block of the header
// that holds it.
func TestStoryParagraphMarkup(t *testing.T) {
	in := sharedFooterDoc(t, `<w:p w14:paraId="1B000001"><w:r><w:t>old one</w:t></w:r></w:p>`+
		`<w:p w14:paraId="1B000002"><w:r><w:t>kept</w:t></w:r></w:p>`+
		`<w:p w14:paraId="1B000003"><w:r><w:t>old three</w:t></w:r></w:p>`+
		`<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="900"/></w:tblGrid><w:tr><w:tc><w:tcPr/>`+
		`<w:p w14:paraId="1B000004"><w:r><w:t>old four</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p w14:paraId="1B000005"/>`)
	var plan []ops.Spec
	for _, id := range []ops.ParagraphAddress{"1B000001", "1B000003", "1B000004"} {
		plan = append(plan, &ops.ReviseText{At: &id, Edits: []ops.TextEdit{{Select: "old", With: "new"}}})
	}
	r := applyResult(t, in, filepath.Join(t.TempDir(), "out.docx"), laws.Direct, plan...)
	want := map[string]string{
		"1B000001": `<p id="1B000001">new one</p>`,
		"1B000003": `<p id="1B000003">new three</p>`,
		"1B000004": `<p id="1B000004">new four</p>`,
	}
	if !slices.Equal(r.Changed, slices.Sorted(maps.Keys(want))) || !maps.Equal(r.Markup, want) {
		t.Errorf("changed %v, markup %q, want %q", r.Changed, r.Markup, want)
	}
}

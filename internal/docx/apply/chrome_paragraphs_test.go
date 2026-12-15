package apply

import (
	"bytes"
	"errors"
	"math/rand/v2"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// paragraph.replace, paragraph.format, paragraph.insert and
// paragraph.delete on header and footer paragraphs, addressed by the
// stored ids read shows them with (docs/contract.md, section 6).

// chromeParagraphsDoc writes a document create made with a header of
// three paragraphs and a footer of two, each given a stored w14:paraId
// (header 1A00000n, footer 1B00000n) with the namespace ignorable as Word
// writes it, and returns its path.
func chromeParagraphsDoc(t *testing.T) string {
	t.Helper()
	return chromeDocFrom(t, `<section data-section="1"><header><p>Head one</p><p>Head two</p><p data-style="Quote">Head three</p></header>`+
		`<footer><p>Foot one</p><p>Foot two</p></footer><p>Body one</p><p>Body two</p></section>`)
}

// chromeDocFrom writes the document create makes from markup, its header
// and footer paragraphs given stored ids as chromeParagraphsDoc describes,
// and returns its path.
func chromeDocFrom(t *testing.T, markup string) string {
	t.Helper()
	out, err := create.Build(markup)
	if err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, out)
	const w14 = ` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
		` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14"`
	for part, prefix := range map[string]string{"word/header1.xml": "1A", "word/footer1.xml": "1B"} {
		s := string(entries[part])
		for _, root := range []string{"<w:hdr ", "<w:ftr "} {
			s = strings.Replace(s, root, root+w14[1:]+" ", 1)
		}
		n := 0
		s = regexp.MustCompile(`<w:p/?>`).ReplaceAllStringFunc(s, func(m string) string {
			n++
			return `<w:p w14:paraId="` + prefix + `00000` + strconv.Itoa(n) + `"` + m[len(`<w:p`):]
		})
		entries[part] = []byte(s)
	}
	names := []string{"[Content_Types].xml"}
	for name := range entries {
		if name != names[0] {
			names = append(names, name)
		}
	}
	slices.Sort(names[1:])
	members := make([]opc.ZipMember, len(names))
	for i, name := range names {
		members[i] = opc.ZipMember{Name: name, Body: string(entries[name])}
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "chrome.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// chromeParagraphs lists every paragraph with a stored id of the
// document's headers and footers, by part name, then in document order.
func chromeParagraphs(path string) ([]noteParagraph, error) {
	parts, err := laws.Parts(path)
	if err != nil {
		return nil, err
	}
	var names []string
	for name := range parts {
		base := filepath.Base(name)
		if strings.HasPrefix(base, "header") || strings.HasPrefix(base, "footer") {
			if strings.HasSuffix(base, ".xml") {
				names = append(names, name)
			}
		}
	}
	slices.Sort(names)
	var out []noteParagraph
	for _, name := range names {
		doc, err := tree.Parse(parts[name])
		if err != nil {
			return nil, err
		}
		doc.Root().Walk(func(p *tree.Node) bool {
			if model.IsW(p, "p") {
				if id, ok := model.Attr(p, "paraId"); ok {
					out = append(out, noteParagraph{part: strings.TrimPrefix(name, "/"), id: strings.ToUpper(id), p: p})
				}
			}
			return true
		})
	}
	return out, nil
}

// storyTexts are the current texts of the paragraphs of the part of the
// document at path, in order.
func storyTexts(t *testing.T, path, part string) []string {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	b, ok := parts[part]
	if !ok {
		b = parts["/"+part]
	}
	doc, err := tree.Parse(b)
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, p := range (&model.XML{Doc: doc}).AllParagraphs() {
		out = append(out, model.ParagraphText(p, model.Current))
	}
	return out
}

// settled is a copy of the document at path with every revision
// accepted.
func settled(t *testing.T, path string) string {
	t.Helper()
	out := filepath.Join(t.TempDir(), "settled.docx")
	if err := settleFile(path, out, true); err != nil {
		t.Fatal(err)
	}
	return out
}

// TestChromeParagraphOps: the four paragraph operations take a header or
// footer paragraph by the id read shows, in both modes, and change only
// that story (the main document part is untouched); a new header
// paragraph gets a fresh stored id its alias reaches; a link written
// into a header is a relationship of the header part.
func TestChromeParagraphOps(t *testing.T) {
	src := chromeParagraphsDoc(t)
	if m := readMarkup(t, src); !strings.Contains(m, `<p id="1A000002">Head two</p>`) || !strings.Contains(m, `<p id="1B000001">Foot one</p>`) {
		t.Fatalf("read does not show the header and footer ids:\n%s", m)
	}
	cases := []struct {
		name, ops, part string
		want            []string
	}{
		{"replace", `[{"op":"paragraph.replace","at":"1A000002","html":"Head <b>2</b> <a href=\"http://h.example/\">link</a>"}]`,
			"word/header1.xml", []string{"Head one", "Head 2 link", "Head three"}},
		{"format", `[{"op":"paragraph.format","at":"1B000001","alignment":"center"}]`,
			"word/footer1.xml", []string{"Foot one", "Foot two"}},
		{"insert", `[{"op":"paragraph.insert","at":"1A000001","position":"after","html":"<p>Inserted</p>","as":"new"},` +
			`{"op":"text.insert","at":"$new","position":"after","with":" more"},{"op":"paragraph.format","at":"$new","alignment":"right"}]`,
			"word/header1.xml", []string{"Head one", "Inserted more", "Head two", "Head three"}},
		{"insert before footer", `[{"op":"paragraph.insert","at":"1B000001","position":"before","html":"Zero"}]`,
			"word/footer1.xml", []string{"Zero", "Foot one", "Foot two"}},
		{"delete", `[{"op":"paragraph.delete","at":["1A000002"]}]`,
			"word/header1.xml", []string{"Head one", "Head three"}},
		{"delete last", `[{"op":"paragraph.delete","at":["1B000002"]}]`,
			"word/footer1.xml", []string{"Foot one"}},
		{"delete all", `[{"op":"paragraph.delete","at":["1A000003","1A000001","1A000002"]}]`,
			"word/header1.xml", []string{""}},
	}
	for _, c := range cases {
		for _, mode := range []string{"direct", "track"} {
			path := laws.Private(t, src)
			r := commit(t, path, opsText(t, path, mode, c.ops))
			if r.Outcome != Committed {
				t.Errorf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
				continue
			}
			if err := laws.SameParts(src, path, c.part); err != nil && !strings.Contains(c.name, "replace") {
				t.Errorf("%s %s: a part other than %s changed: %v", c.name, mode, c.part, err)
			}
			final := path
			if mode == "track" {
				final = settled(t, path)
			}
			if got := storyTexts(t, final, c.part); !slices.Equal(got, c.want) {
				t.Errorf("%s %s: %s reads %q, want %q", c.name, mode, c.part, got, c.want)
			}
			if len(r.Changed)+len(r.Deleted) == 0 {
				t.Errorf("%s %s: changed and deleted are empty", c.name, mode)
			}
		}
	}
	// The link is the header's relationship, and the new paragraph's id
	// is stored and unique.
	path := laws.Private(t, src)
	if r := commit(t, path, opsText(t, path, "direct", cases[0].ops)); r.Outcome != Committed {
		t.Fatalf("replace: %s %+v", r.Outcome, r.Diagnostic)
	}
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Contains(parts["/word/_rels/header1.xml.rels"], []byte("http://h.example/")) || bytes.Contains(parts["/word/_rels/document.xml.rels"], []byte("http://h.example/")) {
		t.Errorf("the header's link is not a relationship of the header part: %q", parts["/word/_rels/header1.xml.rels"])
	}
	path = laws.Private(t, src)
	if r := commit(t, path, opsText(t, path, "direct", cases[2].ops)); r.Outcome != Committed {
		t.Fatalf("insert: %s %+v", r.Outcome, r.Diagnostic)
	}
	ps, err := chromeParagraphs(path)
	if err != nil {
		t.Fatal(err)
	}
	seen := map[string]bool{}
	for _, p := range ps {
		if seen[p.id] {
			t.Errorf("id %s stored twice", p.id)
		}
		seen[p.id] = true
	}
	if len(ps) != 6 {
		t.Errorf("%d header and footer paragraphs with stored ids after the insert, want 6", len(ps))
	}
	if m := readMarkup(t, path); !regexp.MustCompile(`<p id="[0-9A-F]{8}" style="text-align:right;">Inserted more</p>`).MatchString(m) {
		t.Errorf("read does not show the inserted header paragraph with its id:\n%s", m)
	}
}

// TestStoryParagraphRefusals: a note paragraph is refused by name by
// paragraph.replace, paragraph.insert and paragraph.delete
// (operation_failed at the address, naming the note), never not_found;
// an id that is nowhere stays not_found.
func TestStoryParagraphRefusals(t *testing.T) {
	src := multiParagraphNotes(t)
	ps, err := noteParagraphs(src)
	if err != nil {
		t.Fatal(err)
	}
	id := ps[1].id
	for _, op := range []string{
		`{"op":"paragraph.replace","at":"` + id + `","html":"x"}`,
		`{"op":"paragraph.insert","at":"` + id + `","position":"after","html":"x"}`,
		`{"op":"paragraph.delete","at":["` + id + `"]}`,
	} {
		err := applyInPlace(laws.Private(t, src), filepath.Join(t.TempDir(), "out.docx"), laws.Direct, []string{op})
		var r refusal
		if !errors.As(err, &r) || r.d.Code != "operation_failed" || !strings.Contains(r.d.Message, "footnote") || !strings.HasPrefix(r.d.Path, "ops[0].at") {
			t.Errorf("%s: %v, want operation_failed naming the footnote", op, err)
		}
	}
	err = applyInPlace(laws.Private(t, src), filepath.Join(t.TempDir(), "out.docx"), laws.Direct, []string{`{"op":"paragraph.replace","at":"0FFFFFF0","html":"x"}`})
	if r, ok := errors.AsType[refusal](err); !ok || r.d.Code != "not_found" {
		t.Errorf("an unknown id: %v, want not_found", err)
	}
}

// chromeTextSuite is paragraph.replace's value suite on header and
// footer paragraphs: each one's current text, written as the plain
// html that replaces its content (keeping its style), by its id.
func chromeTextSuite() *laws.Suite[string] {
	s := storyFormatSuite("paragraph.replace header and footer text", chromeParagraphs)
	s.Read = func(path string) ([]laws.Value[string], error) {
		ps, err := chromeParagraphs(path)
		if err != nil {
			return nil, err
		}
		out := make([]laws.Value[string], len(ps))
		for i, p := range ps {
			out[i] = laws.Value[string]{Target: laws.Target{Part: p.part, Addr: p.id}, V: model.ParagraphText(p.p, model.Current)}
		}
		return out, nil
	}
	s.Set = func(t laws.Target, v string) laws.Op {
		return `{"op":"paragraph.replace","at":"` + t.Addr + `","html":"` + v + `"}`
	}
	s.Vary = func(rng *rand.Rand, _ laws.Target, cur string) string {
		return cur + " v" + strconv.Itoa(rng.IntN(100))
	}
	s.Fail = func() laws.Op {
		return `{"op":"paragraph.replace","at":"0FFFFFF0","html":"x"}`
	}
	return s
}

// TestChromeParagraphLaws runs the value laws (identity no-op, read
// after write, untargeted bytes unchanged, atomicity, sequencing) of
// paragraph.format's alignment and paragraph.replace's text on every
// header and footer paragraph, and the change-mode law of each of the
// four paragraph operations on each of them.
func TestChromeParagraphLaws(t *testing.T) {
	in := chromeParagraphsDoc(t)
	for _, s := range []*laws.Suite[string]{storyFormatSuite("paragraph.format header and footer alignment", chromeParagraphs), chromeTextSuite()} {
		var rep laws.Report
		s.Check(t, in, 1, &rep)
		if rep.Targets != 5 || rep.IdentityPlans != 1 || rep.InverseOK != 5 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("%s: the laws did not exercise every header and footer paragraph: %s", s.Name, rep)
		}
		t.Logf("%s: %s", s.Name, rep)
	}
	ps, err := chromeParagraphs(in)
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range ps {
		for name, op := range map[string]string{
			"format":  `{"op":"paragraph.format","at":"` + p.id + `","alignment":"right","space_after":6}`,
			"replace": `{"op":"paragraph.replace","at":"` + p.id + `","html":"New <b>text</b>"}`,
			"insert":  `{"op":"paragraph.insert","at":"` + p.id + `","position":"after","html":"<p>Added</p>"}`,
			"before":  `{"op":"paragraph.insert","at":"` + p.id + `","position":"before","html":"Added"}`,
			"delete":  `{"op":"paragraph.delete","at":["` + p.id + `"]}`,
		} {
			s := replaceSuite(name+" "+p.part+" "+p.id, "["+op+"]")
			s.Name = "paragraph." + name + " " + p.part + " " + p.id
			s.Check(t, in)
		}
	}
}

// TestChromeInsertDeleteLaws: paragraph.insert and paragraph.delete in a
// header or footer change only that story's part, and in it only the
// target and the paragraphs around it (untargeted); a plan that fails
// after them leaves the file unchanged (atomicity); and the two in one
// plan equal the two plans in turn (sequencing).
func TestChromeInsertDeleteLaws(t *testing.T) {
	in := chromeParagraphsDoc(t)
	insert := `{"op":"paragraph.insert","at":"1A000002","position":"after","html":"<p>Added</p>"}`
	del := `{"op":"paragraph.delete","at":["1B000001"]}`
	fail := `{"op":"paragraph.format","at":"0FFFFFF0","alignment":"center"}`
	for _, mode := range []string{laws.Direct, laws.Track} {
		dir := t.TempDir()
		// The units an operation may change: none for the insert (the new
		// paragraph comes between kept ones), the deleted paragraph and the
		// one it joins for the delete.
		for _, c := range []struct {
			op, part string
			owned    []string
		}{{insert, "word/header1.xml", nil}, {del, "word/footer1.xml", []string{"1B000001", "1B000002"}}} {
			out := filepath.Join(dir, "one.docx")
			if err := applyInPlace(in, out, mode, []string{c.op}); err != nil {
				t.Fatalf("%s %s: %v", mode, c.op, err)
			}
			if err := laws.SameParts(in, out, c.part); err != nil {
				t.Errorf("%s %s: a part other than %s changed: %v", mode, c.op, c.part, err)
			}
			if err := laws.Kept(in, out, c.part, noteUnits{}, func(e *tree.Node) bool {
				v, _ := model.Attr(e, "paraId")
				return model.IsW(e, "p") && slices.Contains(c.owned, strings.ToUpper(v))
			}); err != nil {
				t.Errorf("%s %s: untargeted content changed: %v", mode, c.op, err)
			}
			path := laws.Private(t, in)
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if err := applyInPlace(path, path, mode, []string{c.op, fail}); !isRefusal(err) {
				t.Errorf("%s %s then a failing op: %v, want a refusal", mode, c.op, err)
			}
			if after, err := os.ReadFile(path); err != nil || !bytes.Equal(before, after) { //nolint:gosec // G304: the test's own copy
				t.Errorf("%s %s then a failing op changed the file (%v)", mode, c.op, err)
			}
		}
		joint, split := filepath.Join(dir, "joint.docx"), filepath.Join(dir, "split.docx")
		if err := applyInPlace(in, joint, mode, []string{insert, del}); err != nil {
			t.Fatal(err)
		}
		if err := applyInPlace(in, split, mode, []string{insert}); err != nil {
			t.Fatal(err)
		}
		if err := applyInPlace(split, split, mode, []string{del}); err != nil {
			t.Fatal(err)
		}
		pj, err := project(joint)
		if err != nil {
			t.Fatal(err)
		}
		ps, err := project(split)
		if err != nil {
			t.Fatal(err)
		}
		if pj != ps {
			t.Errorf("%s: insert and delete in one plan differ from two plans:\n%s\n%s", mode, pj, ps)
		}
	}
}

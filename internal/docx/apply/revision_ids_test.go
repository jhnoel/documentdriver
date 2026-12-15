package apply

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Rule A (T37, ruling B39): a revision the tool writes takes an id above
// every revision id of every story part of the document (main, headers,
// footers, footnotes, endnotes, comments) and above every id the plan has
// already given, so a revision number names one revision across the
// stories.

// storyRevision is one revision element of a story part: its part, w:id
// and w:author.
type storyRevision struct {
	part, id, author string
}

// storyRevisions returns the revision marks (revisionMark) of every XML
// part under word/ of the document at path, in part name order and
// document order within a part.
func storyRevisions(t *testing.T, path string) []storyRevision {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for name := range parts {
		if strings.Contains(name, "word/") && strings.HasSuffix(name, ".xml") {
			names = append(names, name)
		}
	}
	slices.Sort(names)
	var out []storyRevision
	for _, name := range names {
		doc, err := tree.Parse(parts[name])
		if err != nil || doc.Root() == nil {
			continue
		}
		doc.Root().Walk(func(e *tree.Node) bool {
			if model.IsElement(e) && model.IsW(e, e.Local()) && revisionMark[e.Local()] {
				out = append(out, storyRevision{strings.TrimPrefix(name, "/"), model.AttrOr(e, "id"), model.AttrOr(e, "author")})
			}
			return true
		})
	}
	return out
}

// authoredIDs returns the ids of the revisions lawAuthor wrote in part
// (a part name without the leading slash), in document order.
func authoredIDs(revs []storyRevision, part string) []string {
	var out []string
	for _, r := range revs {
		if r.part == part && r.author == lawAuthor {
			out = append(out, r.id)
		}
	}
	return out
}

// checkUnique fails when a revision lawAuthor wrote shares its id with
// any other revision element of any story part.
func checkUnique(t *testing.T, revs []storyRevision) {
	t.Helper()
	count := map[string]int{}
	for _, r := range revs {
		count[r.id]++
	}
	for _, r := range revs {
		if r.author == lawAuthor && count[r.id] > 1 {
			t.Errorf("new revision %s in %s shares its id with another revision: %+v", r.id, r.part, revs)
		}
	}
}

// TestRevisionIDsAcrossStoriesCorpus (row A1, DOCX_CORPUS): on
// tdf121784, whose footnote holds revisions 2 and 3 and endnote 4 and 5
// while the body holds 0 and 1, a tracked text.replace in the body takes
// ids 6 and 7 (per-part numbering gave 2 and 3, the footnote's), and the
// footnote and endnote revisions keep their ids.
func TestRevisionIDsAcrossStoriesCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	in := filepath.Join(dir, "ooxmlexport/tdf121784.docx")
	before := storyRevisions(t, in)
	out := filepath.Join(t.TempDir(), "out.docx")
	if err := runPlan(in, out, laws.Track, `[{"op":"text.replace","at":"692ABC33","select":"Text","with":"Txt"}]`); err != nil {
		t.Fatal(err)
	}
	after := storyRevisions(t, out)
	if got := authoredIDs(after, "word/document.xml"); !slices.Equal(got, []string{"6", "7"}) {
		t.Errorf("new body revision ids %v, want [6 7]", got)
	}
	for _, part := range []string{"word/footnotes.xml", "word/endnotes.xml"} {
		was, now := idsOf(before, part), idsOf(after, part)
		if len(was) == 0 || !slices.Equal(was, now) {
			t.Errorf("%s revision ids %v, were %v", part, now, was)
		}
	}
	checkUnique(t, after)
}

// idsOf returns the ids of every revision in part, in document order.
func idsOf(revs []storyRevision, part string) []string {
	var out []string
	for _, r := range revs {
		if r.part == part {
			out = append(out, r.id)
		}
	}
	return out
}

// revisionIDsDoc writes a document create made with a header of one
// paragraph (given stored id 0000000A) and a body paragraph "Body text
// here." holding a tracked insertion with id 5 when bodyRev, else none,
// the header's text inside a tracked insertion by X with id headerRev
// unless it is "", and returns its path and the body and header paragraphs' addresses.
func revisionIDsDoc(t *testing.T, bodyRev bool, headerRev string) (path, body, header string) {
	t.Helper()
	b, err := create.Build(`<section data-section="1"><header><p>Head one</p></header><p>Body text here.</p></section>`)
	if err != nil {
		t.Fatal(err)
	}
	path = filepath.Join(t.TempDir(), "ids.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, b)
	hdr := mustReplace(t, string(entries["word/header1.xml"]), `<w:hdr `,
		`<w:hdr xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" `)
	hdr = mustReplace(t, hdr, `<w:p>`, `<w:p w14:paraId="0000000A">`)
	if headerRev != "" {
		hdr = mustReplace(t, hdr, `<w:r><w:t>Head one</w:t></w:r>`,
			`<w:ins w:id="`+headerRev+`" w:author="X" w:date="2020-01-01T00:00:00Z"><w:r><w:t>Head one</w:t></w:r></w:ins>`)
	}
	path = withPart(t, path, t.TempDir(), "word/header1.xml", hdr)
	if bodyRev {
		doc := mustReplace(t, string(zipEntries(t, mustRead(t, path))["word/document.xml"]),
			`<w:r><w:t>Body text here.</w:t></w:r>`,
			`<w:r><w:t>Body text here.</w:t></w:r><w:ins w:id="5" w:author="X" w:date="2020-01-01T00:00:00Z"><w:r><w:t> More.</w:t></w:r></w:ins>`)
		path = withPart(t, path, t.TempDir(), "word/document.xml", doc)
	}
	ids, _ := addressedChromeParagraphs(t, path)
	if len(ids) != 1 {
		t.Fatalf("header paragraph addresses %v, want one", ids)
	}
	return path, bodyParagraphIDs(t, path)[0], ids[0]
}

// TestRevisionIDsAcrossStories (rows A2, A3): ids a plan writes are above
// every story's and above the plan's own earlier ones.
func TestRevisionIDsAcrossStories(t *testing.T) {
	replace := func(at, sel, with string) string {
		return `{"op":"text.replace","at":"` + at + `","select":"` + sel + `","with":"` + with + `"}`
	}
	for _, c := range []struct {
		name      string
		bodyRev   bool
		headerRev string
		// ops builds the plan from the body and header addresses.
		ops func(body, header string) string
		// body and header are the ids the plan's revisions take there;
		// headerAll, when set, every revision id of the header in order.
		body, header, headerAll []string
	}{
		{
			// A2: every stored revision is in the main part: numbering
			// starts where the per-part counter did (its highest id 5
			// plus one).
			name: "body only", bodyRev: true,
			ops:  func(body, _ string) string { return `[` + replace(body, "Body", "Main") + `]` },
			body: []string{"6", "7"},
		},
		{
			// A header edit where only the body holds revisions: above
			// the body's 5 (per-part numbering gave the header 1 and 2).
			name: "header above body", bodyRev: true,
			ops:    func(_, header string) string { return `[` + replace(header, "Head", "Top") + `]` },
			header: []string{"6", "7"},
		},
		{
			// A3: one plan editing the body then a header: the header's
			// ids are above the body's new ones.
			name: "body then header",
			ops: func(body, header string) string {
				return `[` + replace(body, "Body", "Main") + `,` + replace(header, "Head", "Top") + `]`
			},
			body: []string{"1", "2"}, header: []string{"3", "4"},
		},
		{
			// A3 with stored revisions: above the stored 5, then above
			// the plan's own.
			name: "body then header over stored", bodyRev: true,
			ops: func(body, header string) string {
				return `[` + replace(body, "Body", "Main") + `,` + replace(header, "Head", "Top") + `]`
			},
			body: []string{"6", "7"}, header: []string{"8", "9"},
		},
		{
			// The header first: the body's new ids are above the
			// header's new ones.
			name: "header then body",
			ops: func(body, header string) string {
				return `[` + replace(header, "Head", "Top") + `,` + replace(body, "Body", "Main") + `]`
			},
			body: []string{"3", "4"}, header: []string{"1", "2"},
		},
		{
			// A body edit where only a header holds revisions: above
			// the header's 8 (per-part numbering gave the body 1 and 2).
			name: "body above header", headerRev: "8",
			ops:  func(body, _ string) string { return `[` + replace(body, "Body", "Main") + `]` },
			body: []string{"9", "10"},
		},
		{
			// Splitting X's insertion 1 in the header gives its second
			// half a fresh id (Workspace.RevisionID) above the body's 5,
			// and the new deletion and insertion come after it (per-part
			// numbering gave 2, then 3 and 4).
			name: "split in header", bodyRev: true, headerRev: "1",
			ops:       func(_, header string) string { return `[` + replace(header, "d o", "d-o") + `]` },
			header:    []string{"7", "8"},
			headerAll: []string{"1", "7", "8", "6"},
		},
	} {
		t.Run(c.name, func(t *testing.T) {
			in, body, header := revisionIDsDoc(t, c.bodyRev, c.headerRev)
			out := filepath.Join(t.TempDir(), "out.docx")
			if err := runPlan(in, out, laws.Track, c.ops(body, header)); err != nil {
				t.Fatal(err)
			}
			revs := storyRevisions(t, out)
			if got := authoredIDs(revs, "word/document.xml"); !slices.Equal(got, c.body) {
				t.Errorf("body ids %v, want %v", got, c.body)
			}
			if got := authoredIDs(revs, "word/header1.xml"); !slices.Equal(got, c.header) {
				t.Errorf("header ids %v, want %v", got, c.header)
			}
			if got := idsOf(revs, "word/header1.xml"); c.headerAll != nil && !slices.Equal(got, c.headerAll) {
				t.Errorf("every header id %v, want %v", got, c.headerAll)
			}
			checkUnique(t, revs)
		})
	}
}

// TestRevisionIDsDirectUnchanged: direct mode writes no revision, so the
// document-wide counter leaves its output as it was: the stored body
// revision keeps id 5 and no new revision appears.
func TestRevisionIDsDirectUnchanged(t *testing.T) {
	in, body, header := revisionIDsDoc(t, true, "")
	out := filepath.Join(t.TempDir(), "out.docx")
	if err := runPlan(in, out, laws.Direct, `[{"op":"text.replace","at":"`+body+`","select":"Body","with":"Main"},`+
		`{"op":"text.replace","at":"`+header+`","select":"Head","with":"Top"}]`); err != nil {
		t.Fatal(err)
	}
	var ids []string
	for _, r := range storyRevisions(t, out) {
		ids = append(ids, r.part+":"+r.id)
	}
	if want := []string{"word/document.xml:5"}; !slices.Equal(ids, want) {
		t.Errorf("revisions %v, want %v", ids, want)
	}
}

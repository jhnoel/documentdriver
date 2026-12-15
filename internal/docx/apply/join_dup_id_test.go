package apply

import (
	"errors"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Ruling B45: a join whose gone paragraph shares its stored id with a
// paragraph of another part is applied, and the gone paragraph is
// recorded by its address as read shows it (docs/contract.md section 6:
// a header, footer or note paragraph is counted with "~n" across those
// stories, and a body paragraph with the same address wins), never by
// its base id: the paragraph that still holds the base address keeps
// resolving, and the gone address is refused, naming the survivor.

// Stored ids of dupJoinDoc's paragraphs: dupX is shared, dupY is shared
// by the header and the footer only; the others are unique.
const (
	dupX, dupY     = "6D000001", "6D0000FF"
	dupBodyTwo     = "6D000002"
	dupHeadTwo     = "6D000003"
	dupFootTwo     = "6D000004"
	dupFootTwoText = "Foot two"
)

// dupJoinDoc writes a document create made, with a header and a footer,
// whose body, header and footer hold exactly the paragraphs body,
// header and footer (joinPara's form), and returns its path.
func dupJoinDoc(t *testing.T, body, header, footer string) string {
	t.Helper()
	entries := zipEntries(t, mustRead(t, joinDoc(t, "body", body)))
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	entries["word/header1.xml"] = []byte(decl + `<w:hdr` + deleteLastNS + `>` + header + `</w:hdr>`)
	entries["word/footer1.xml"] = []byte(decl + `<w:ftr` + deleteLastNS + `>` + footer + `</w:ftr>`)
	return writeEntries(t, entries)
}

// centred reports whether the paragraph with stored id id in member part
// of the package at path is centred (the first paragraph with that id in
// the part).
func centred(t *testing.T, path, part, id string) bool {
	t.Helper()
	x := string(zipEntries(t, mustRead(t, path))[part])
	m := regexp.MustCompile(`<w:p w14:paraId="` + id + `"[^>]*>(.*?)</w:p>`).FindStringSubmatch(x)
	if m == nil {
		t.Fatalf("no paragraph %s in %s:\n%s", id, part, x)
	}
	return strings.Contains(m[1], `<w:jc w:val="center"/>`)
}

// TestJoinDuplicateIDAcrossParts: the rows of ruling B45, in both change
// modes, with revision.accept of a deleted paragraph mark as the join
// (the absorbed paragraph and the survivor both have content, so the
// survivor keeps its id and the absorbed one's is gone).
func TestJoinDuplicateIDAcrossParts(t *testing.T) {
	const doc, hdr, ftr = "word/document.xml", "word/header1.xml", "word/footer1.xml"
	type row struct {
		name string
		// at is the address the paragraph.format after the accept
		// targets; part and id name the paragraph it must centre, or
		// survivor the paragraph a not_found must name.
		at, part, id, survivor string
	}
	cases := []struct {
		name                 string
		body, header, footer string
		// deleted is the accept's deleted list; nil when the row does not
		// judge it (the mirrored case: read of the output shows the
		// header's paragraph as X once the body's is gone).
		deleted []string
		rows    []row
	}{
		{
			// Read shows the header's paragraph without an address: the
			// body's X wins it. The join is applied, X still names the
			// body paragraph, and deleted lists nothing.
			name:    "body X, header X joined away",
			body:    joinPara(dupX, "", "Body X") + joinPara(dupBodyTwo, "", "Body two"),
			header:  joinPara(dupX, joinDelMark, "Head one") + joinPara(dupHeadTwo, "", "Head two"),
			footer:  joinPara(dupFootTwo, "", dupFootTwoText),
			deleted: []string{},
			rows:    []row{{name: "body address", at: dupX, part: doc, id: dupX}},
		},
		{
			// The footer's paragraph is the second story paragraph with
			// X: read shows it as X~2 (the header's first one has none).
			name:    "body X, footer X~2 joined away",
			body:    joinPara(dupX, "", "Body X"),
			header:  joinPara(dupX, "", "Head one"),
			footer:  joinPara(dupX, joinDelMark, "Foot one") + joinPara(dupFootTwo, "", dupFootTwoText),
			deleted: []string{dupX + "~2"},
			rows: []row{
				{name: "body address", at: dupX, part: doc, id: dupX},
				{name: "gone address", at: dupX + "~2", survivor: dupFootTwo},
			},
		},
		{
			// No body paragraph has Y: the header's is Y, the footer's
			// Y~2.
			name:    "header Y, footer Y~2 joined away",
			body:    joinPara(dupBodyTwo, "", "Body two"),
			header:  joinPara(dupY, "", "Head one"),
			footer:  joinPara(dupY, joinDelMark, "Foot one") + joinPara(dupFootTwo, "", dupFootTwoText),
			deleted: []string{dupY + "~2"},
			rows: []row{
				{name: "header address", at: dupY, part: hdr, id: dupY},
				{name: "gone address", at: dupY + "~2", survivor: dupFootTwo},
			},
		},
		{
			// Mirrored: the body's X goes; the footer's X~2 stays.
			name:    "body X joined away, footer X~2 stays",
			body:    joinPara(dupX, joinDelMark, "Body X") + joinPara(dupBodyTwo, "", "Body two"),
			header:  joinPara(dupX, "", "Head one"),
			footer:  joinPara(dupX, "", "Foot one") + joinPara(dupFootTwo, "", dupFootTwoText),
			deleted: nil,
			rows: []row{
				{name: "footer address", at: dupX + "~2", part: ftr, id: dupX},
				{name: "gone address", at: dupX, survivor: dupBodyTwo},
			},
		},
	}
	accept := &ops.AcceptRevisions{All: true}
	for _, c := range cases {
		src := dupJoinDoc(t, c.body, c.header, c.footer)
		for _, mode := range []string{laws.Direct, laws.Track} {
			r, err := commitPlan(t, src, filepath.Join(t.TempDir(), "out.docx"), mode, accept)
			if err != nil {
				t.Errorf("%s, %s: the join was refused: %v", c.name, mode, err)
				continue
			}
			if c.deleted != nil && !slices.Equal(r.Deleted, c.deleted) {
				t.Errorf("%s, %s: deleted %q, want %q", c.name, mode, r.Deleted, c.deleted)
			}
			for _, w := range c.rows {
				out := filepath.Join(t.TempDir(), "out.docx")
				format := &ops.FormatParagraph{At: ops.OneParagraph(ops.ParagraphAddress(w.at)), Alignment: new("center")}
				_, err := commitPlan(t, src, out, mode, accept, format)
				if w.survivor != "" {
					var ref refusal
					if !errors.As(err, &ref) || ref.d.Code != "not_found" || !strings.HasPrefix(ref.d.Path, "ops[1].at") || !strings.Contains(ref.d.Message, w.survivor) {
						t.Errorf("%s, %s, %s: paragraph.format at %s gave %v, want not_found at ops[1].at naming %s", c.name, mode, w.name, w.at, err, w.survivor)
					}
					continue
				}
				if err != nil {
					t.Errorf("%s, %s, %s: paragraph.format at %s was refused: %v", c.name, mode, w.name, w.at, err)
					continue
				}
				if !centred(t, out, w.part, w.id) {
					t.Errorf("%s, %s, %s: paragraph.format at %s did not centre paragraph %s of %s", c.name, mode, w.name, w.at, w.id, w.part)
				}
			}
		}
	}
}

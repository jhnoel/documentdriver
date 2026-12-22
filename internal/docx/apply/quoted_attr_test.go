package apply

import (
	"bytes"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestAuthorInRecords: a property-change record holds the plan's author
// as its value, whatever characters it has, on a paragraph an operation
// formats and on one that takes the properties of the paragraph after it.
func TestAuthorInRecords(t *testing.T) {
	const body = `<w:p w14:paraId="0000000A"><w:pPr><w:jc w:val="left"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000B"><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>`
	const author = `An"n" w:date="<x>&'`
	for _, op := range []string{
		`[{"op":"paragraph.format","at":["0000000A"],"alignment":"center"}]`,
		`[{"op":"paragraph.delete","at":["0000000B"]}]`,
	} {
		path := writeDocx(t, body)
		plan := bytes.Replace(opsText(t, path, "track", op), []byte(`"Ann"`), []byte(`"An\"n\" w:date=\"<x>&'"`), 1)
		if r := commit(t, path, plan); r.Outcome != Committed {
			t.Errorf("%s: %+v", op, r.Diagnostic)
			continue
		}
		got := mainXML(t, path)
		x, err := model.ParseXML([]byte(got))
		if err != nil {
			t.Fatal(err)
		}
		n := 0
		x.Body().Walk(func(c *tree.Node) bool {
			if model.IsW(c, "pPrChange") {
				n++
				if a := model.AttrOr(c, "author"); a != author {
					t.Errorf("%s: author %q, want %q", op, a, author)
				}
			}
			return true
		})
		if n != 1 {
			t.Errorf("%s: %d records in\n%s", op, n, got)
		}
	}
}

// TestMoveQuotedBookmark: a bookmark keeps the name the document gives
// it when it moves, a name with a quote included.
func TestMoveQuotedBookmark(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:bookmarkStart w:id="4" w:name="a&quot;b"/><w:r><w:t>a</w:t></w:r><w:bookmarkEnd w:id="4"/></w:p>`+
		`<w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>`)
	r := commit(t, path, opsText(t, path, "direct", `[{"op":"bookmark.move","at":"bookmark:a\"b","to":"0000000B"}]`))
	if r.Outcome != Committed {
		t.Fatalf("%+v", r.Diagnostic)
	}
	if got := mainXML(t, path); !strings.Contains(got, `<w:p w14:paraId="0000000B"><w:bookmarkStart w:id="4" w:name="a&quot;b"/>`) {
		t.Errorf("the bookmark did not move whole:\n%s", got)
	}
}

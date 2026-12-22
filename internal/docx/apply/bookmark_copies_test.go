package apply

import (
	"strings"
	"testing"
)

// boxedBookmark is a paragraph with a text box stored twice, as an
// mc:Choice and its mc:Fallback, bookmark "box" in each copy, and a
// paragraph after it.
const boxedBookmark = `<w:p w14:paraId="0000000A"><w:r><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">` +
	`<mc:Choice Requires="wps"><w:pict><w:txbxContent>` + boxedText + `</w:txbxContent></w:pict></mc:Choice>` +
	`<mc:Fallback><w:pict><w:txbxContent>` + boxedText + `</w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>` +
	`<w:p w14:paraId="0000000B"><w:r><w:t>after</w:t></w:r></w:p>`

const boxedText = `<w:p><w:bookmarkStart w:id="5" w:name="box"/><w:r><w:t>in</w:t></w:r><w:bookmarkEnd w:id="5"/></w:p>`

// TestBookmarkCopies: a bookmark of a text box is one bookmark with its
// copy in the mc:Fallback: delete and move take both, rename names both,
// also with another case of the name it has.
func TestBookmarkCopies(t *testing.T) {
	for _, c := range []struct {
		name, op           string
		box, renamed, ends int
	}{
		{"delete", `{"op":"bookmark.delete","at":"bookmark:box"}`, 0, 0, 0},
		{"move", `{"op":"bookmark.move","at":"bookmark:box","to":"0000000B"}`, 1, 0, 1},
		{"rename", `{"op":"bookmark.rename","at":"bookmark:box","name":"Box"}`, 0, 2, 2},
	} {
		path := writeDocx(t, boxedBookmark)
		r := commit(t, path, opsText(t, path, "direct", `[`+c.op+`]`))
		if r.Outcome != Committed {
			t.Errorf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
			continue
		}
		x := mainXML(t, path)
		for mark, want := range map[string]int{`w:name="box"`: c.box, `w:name="Box"`: c.renamed, `<w:bookmarkEnd `: c.ends} {
			if n := strings.Count(x, mark); n != want {
				t.Errorf("%s: %d of %s, want %d", c.name, n, mark, want)
			}
		}
	}
}

// TestBookmarkNameQuotes: bookmark.move keeps a name that holds a quote.
func TestBookmarkNameQuotes(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:bookmarkStart w:id="1" w:name="a&quot;b"/><w:r><w:t>x</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p><w:p w14:paraId="0000000B"><w:r><w:t>y</w:t></w:r></w:p>`)
	r := commit(t, path, opsText(t, path, "direct", `[{"op":"bookmark.move","at":"bookmark:a\"b","to":"0000000B"}]`))
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	if x := mainXML(t, path); !strings.Contains(x, `<w:p w14:paraId="0000000B"><w:bookmarkStart w:id="1" w:name="a&quot;b"/>`) {
		t.Error(x)
	}
}

package apply

import (
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// TestTextReviseLinkRows: rulings B28 (2026-12-15): B8's placement rule
// is for every operation that replaces a selection, so each of B8's
// text.replace rows (TestTextReplaceLinkRows) holds through a
// text.revise edit, in both modes (track then accept all reads and
// stores as direct), with no empty w:hyperlink left and the link's
// relationship unchanged; and text.revise and text.replace of one edit
// leave the same document.
func TestTextReviseLinkRows(t *testing.T) {
	src, id, _ := b8Doc(t)
	rels := partOf(t, src, "word/_rels/document.xml.rels")
	at := ops.ParagraphAddress(id)
	for _, c := range []struct{ sel, with, want string }{
		{"click here now", "x", `Go <a href="http://x.example/">x</a> please.`},
		{"click here now", "", `Go  please.`},
		{"Go click", "x", `x<a href="http://x.example/"> here now</a> please.`},
		{"now please", "x", `Go <a href="http://x.example/">click here x</a>.`},
		{"here", "there", `Go <a href="http://x.example/">click there now</a> please.`},
	} {
		name := "text.revise " + strconv.Quote(c.sel) + " with " + strconv.Quote(c.with)
		direct, settled, err := directTrackAccept(t, name, src, &ops.ReviseText{At: &at, Edits: []ops.TextEdit{{Select: c.sel, With: c.with}}})
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		replaced, _, err := directTrackAccept(t, name+" (text.replace)", src, &ops.ReplaceText{At: at, Select: c.sel, With: c.with})
		if err != nil {
			t.Fatalf("%s (text.replace): %v", name, err)
		}
		if mainXML(t, direct) != mainXML(t, replaced) {
			t.Errorf("%s: text.revise and text.replace differ: %s", name, firstDifference(mainXML(t, replaced), mainXML(t, direct)))
		}
		for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
			if _, els := paragraphElements(readMarkup(t, path)); els[id] != `<p id="`+id+`">`+c.want+`</p>` {
				t.Errorf("%s, %s: reads %s, want %s", name, mode, els[id], c.want)
			}
			if doc := mainXML(t, path); emptyLink.MatchString(doc) {
				t.Errorf("%s, %s: an empty hyperlink is left: %s", name, mode, bodyParagraph(doc, id))
			}
			if got := partOf(t, path, "word/_rels/document.xml.rels"); got != rels {
				t.Errorf("%s, %s: the relationships changed:\n%s", name, mode, got)
			}
		}
	}
}

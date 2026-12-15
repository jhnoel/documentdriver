package read

import (
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// matcher is find's test of one paragraph: it searches the text read
// shows under the paragraph's address in the view (shownText) and, for a
// hit in text the view joined in from another paragraph, records a note
// naming the paragraph plans address that text in (contract §8).
type matcher struct {
	shown      *view.Visibility
	view       model.View
	ids        map[*tree.Node]string
	query      string
	ignoreCase bool
	pkg        *model.Package
}

// match returns the text read shows under paragraph p's address and
// whether it contains the query; a paragraph read does not show under
// its own address is never listed.
func (m matcher) match(p *tree.Node) (string, bool) {
	r, ok := m.shown.Rendered(p)
	if !ok {
		return "", false
	}
	text, parts := shownText(r, m.view)
	fold := func(s string) string {
		if m.ignoreCase {
			return casefold.Simple(s)
		}
		return s
	}
	needle := fold(m.query)
	if !strings.Contains(fold(text), needle) {
		return "", false
	}
	m.noteJoined(p, r, parts, fold, needle)
	return text, true
}

// noteJoined records, for a hit in paragraph p, a note naming each other
// paragraph whose text (one of parts, aligned with r.Parts) an occurrence
// of needle overlaps: plans address that text in that paragraph, not in
// p. parts is nil when the joined texts do not make up the shown text;
// then every other paragraph with text is named. An empty query matches
// no text, so it is never noted.
func (m matcher) noteJoined(p *tree.Node, r view.Rendering, parts []string, fold func(string) string, needle string) {
	if len(r.Parts) < 2 || needle == "" {
		return
	}
	at, ok := m.ids[p]
	if !ok {
		return
	}
	var spans [][2]int
	if parts != nil {
		hay := fold(strings.Join(parts, ""))
		for i := 0; i <= len(hay)-len(needle); {
			k := strings.Index(hay[i:], needle)
			if k < 0 {
				break
			}
			spans = append(spans, [2]int{i + k, i + k + len(needle)})
			_, w := utf8.DecodeRuneInString(hay[i+k:])
			i += k + max(w, 1)
		}
	}
	start := 0
	for i, q := range r.Parts {
		end := start
		hit := false
		if parts != nil {
			end = start + len(fold(parts[i]))
			for _, s := range spans {
				if s[0] < end && s[1] > start {
					hit = true
					break
				}
			}
		} else {
			hit = model.ParagraphText(q, m.view) != ""
		}
		start = end
		if q == p || !hit {
			continue
		}
		id, ok := m.ids[q]
		if !ok {
			continue
		}
		mark := "deletion"
		if m.view == model.Baseline {
			mark = "insertion"
		}
		m.pkg.Note(at, "part of this text is in paragraph "+id+" in the document as plans address it (its paragraph mark is a tracked "+mark+")")
	}
}

// shownText returns the text read shows for rendering r in view v
// (model.ParagraphText): the text of the paragraph it renders (a settled
// copy's in the final and original views), or, for a group an unsettled
// render joins, the texts of its paragraphs one after the other. It also
// returns the view texts of r.Parts when they make up that text, else
// nil.
func shownText(r view.Rendering, v model.View) (string, []string) {
	parts := make([]string, len(r.Parts))
	for i, q := range r.Parts {
		parts[i] = model.ParagraphText(q, v)
	}
	joined := strings.Join(parts, "")
	if r.Joined {
		return joined, parts
	}
	text := model.ParagraphText(r.Node, v)
	if text != joined {
		return text, nil
	}
	return text, parts
}

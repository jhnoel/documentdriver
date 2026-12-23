package read

import (
	"fmt"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// commentSpan is a comment range in one paragraph's all-view offsets.
type commentSpan struct {
	id         string
	start, end int
}

// maxAnchorRanges and maxAnchorText bound what read lists of comment
// ranges in one document: their number, and the characters they mark
// together. Ranges that overlap over many paragraphs repeat the text.
const (
	maxAnchorRanges = 100_000
	maxAnchorText   = 16 << 20
)

// documentCommentAnchors maps each comment id to its ranges, paragraph by
// paragraph, in the final-view selection space (commands/reading.rs
// comment_anchors): the paragraph address, start and end, the selected
// text and its occurrence, the all-view locator, and the marked text when
// it differs from the selection. A range open at a paragraph's end
// continues at the start of the next. Past maxAnchorRanges or
// maxAnchorText it lists no more, with a note.
func documentCommentAnchors(st *model.Document) map[string][]Object {
	ids := st.ParaIDs()
	out := map[string][]Object{}
	var active []commentSpan // open ranges: id and start, in opening order
	body := st.XML.Body()
	if body == nil {
		return out
	}
	ranges, text := maxAnchorRanges, maxAnchorText // what may still be listed
	full := false
	held := model.FindTextBoxes(body).ByHost()
	var paragraph func(node *tree.Node)
	var visit func(node *tree.Node)
	visit = func(node *tree.Node) {
		paragraph(node)
		for _, box := range held[node] { // a story of its own
			outside := active
			active = nil
			walkAnchors(box, false, nil, &active, nil, visit)
			active = outside
		}
	}
	paragraph = func(node *tree.Node) {
		if full {
			return
		}
		for i := range active {
			active[i].start = 0
		}
		off := 0
		var spans []commentSpan
		walkAnchors(node, false, &off, &active, &spans, nil)
		for _, a := range active {
			spans = append(spans, commentSpan{a.id, a.start, off})
		}
		id, ok := ids.IDs[node]
		if !ok || len(spans) == 0 {
			return
		}
		segs := model.BuildSegments(node)
		current := currentText(segs)
		all := model.AllText(segs)
		toCurrent := func(b int) int {
			n := 0
			for _, s := range segs {
				if s.Wrap != model.WrapDel {
					n += max(min(b, s.End)-s.Start, 0)
				}
			}
			return n
		}
		for _, sp := range spans {
			ranges, text = ranges-1, text-(sp.end-sp.start)
			if ranges < 0 || text < 0 {
				full = true
				st.Pkg.Note(st.Pkg.DocumentPartName(), fmt.Sprintf("the comments mark more than %d ranges or %d characters: the anchors of the comments list the first ones only", maxAnchorRanges, maxAnchorText))
				return
			}
			start, end := toCurrent(sp.start), toCurrent(sp.end)
			sel := model.CharSlice(current, start, end)
			var occurrence any
			if sel != "" {
				occurrence = occurrenceAt(current, sel, start)
			}
			r := Object{"at": id.ID, "start": start, "end": end, "select": sel, "occurrence": occurrence}
			if marked := model.CharSlice(all, sp.start, sp.end); marked != sel {
				r["marked_text"] = marked
			}
			out[sp.id] = append(out[sp.id], r)
		}
	}
	walkAnchors(body, false, nil, &active, nil, visit)
	return out
}

// occurrenceAt is the 1-based index of the non-overlapping match of sel in
// s that starts at character start, or nil when none does.
func occurrenceAt(s, sel string, start int) any {
	n, from := 0, 0
	for {
		i := strings.Index(s[from:], sel)
		if i < 0 {
			return nil
		}
		n++
		at := from + i
		if utf8.RuneCountInString(s[:at]) == start {
			return n
		}
		from = at + len(sel)
	}
}

// walkAnchors records comment ranges and counts all-view text offsets
// below n. Between paragraphs it updates open ranges and dispatches whole
// paragraphs to paragraph. Within one paragraph (off set) it counts each
// element as the paragraph text does (model.ShownAs, model.BuildSegments),
// inRun saying whether n is a run, and skips nested stories. Recursion is
// bounded by the tokenizer's depth limit.
func walkAnchors(n *tree.Node, inRun bool, off *int, active, spans *[]commentSpan, paragraph func(*tree.Node)) {
	for c := range n.ChildrenSeq() {
		switch {
		case model.IsW(c, "p"):
			if paragraph != nil {
				paragraph(c)
			}
		case model.IsW(c, "pPr"):
		case model.IsW(c, "commentRangeStart"):
			start := 0
			if off != nil {
				start = *off
			}
			if id, ok := model.Attr(c, "id"); ok {
				found := false
				for i := range *active {
					if (*active)[i].id == id {
						(*active)[i].start, found = start, true
					}
				}
				if !found {
					*active = append(*active, commentSpan{id: id, start: start})
				}
			}
		case model.IsW(c, "commentRangeEnd"):
			if id, ok := model.Attr(c, "id"); ok {
				for i, a := range *active {
					if a.id == id {
						if spans != nil {
							*spans = append(*spans, commentSpan{id, a.start, *off})
						}
						*active = append((*active)[:i], (*active)[i+1:]...)
						break
					}
				}
			}
		case off != nil:
			switch s := model.ShownAs(c, inRun); s {
			case model.ShownText, model.ShownDeleted, model.ShownChar, model.ShownObject:
				*off += utf8.RuneCountInString(s.Text(c))
			case model.ShownRun:
				walkAnchors(c, true, off, active, spans, paragraph)
			case model.ShownContent:
				walkAnchors(c, false, off, active, spans, paragraph)
			case model.ShownBranch:
				if b := model.AlternateContentBranch(c); b != nil {
					walkAnchors(b, false, off, active, spans, paragraph)
				}
			}
		case model.IsLocal(c, "AlternateContent"):
			if b := model.AlternateContentBranch(c); b != nil {
				walkAnchors(b, false, off, active, spans, paragraph)
			}
		default:
			walkAnchors(c, false, off, active, spans, paragraph)
		}
	}
}

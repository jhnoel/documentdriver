package read

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// paragraphEntries returns the read/find entry of every body paragraph:
// its index, id (the canonical w14:paraId address), text in view,
// selectable (current-view) text, equations (as LaTeX, with the content
// the LaTeX leaves out), style, list label (number)
// and list membership. Labels and lists are counted as the markup view
// shows them, whatever view the text is in. keep, when not nil, selects
// the entries by their paragraph and text first, so equations are
// converted only for the entries returned.
func paragraphEntries(st *model.Document, v model.View, opt Options, keep func(p *tree.Node, text string) bool) ([]Object, error) {
	ids := st.ParaIDs()
	markers := st.ListMarkers(model.All)
	lists := st.Lists(model.All)
	paras := st.XML.Paragraphs()
	out := make([]Object, 0, len(paras))
	for _, p := range paras {
		text := model.ParagraphText(p.Node, v)
		if keep != nil && !keep(p.Node, text) {
			continue
		}
		id, hasID := ids.IDs[p.Node]
		e, err := paragraphEntry(p.Node, text, id.ID, hasID, v, opt)
		if err != nil {
			return nil, err
		}
		e["index"] = p.Index
		if m, ok := markers[p.Node]; ok {
			e["number"] = m
		}
		if l, ok := lists[p.Node]; ok {
			e["list"] = Object{
				"num_id":                 l.ID,
				"level":                  l.Level,
				"format":                 l.Format,
				"start":                  l.Start,
				"value":                  l.Value,
				"continued":              l.Continued,
				"continuation_paragraph": l.Continuation,
			}
		}
		out = append(out, e)
	}
	return out, nil
}

// paragraphEntry is the find entry of paragraph p whose text in view v
// is text: the text, the selectable (current-view) text when it differs,
// the address id when hasID, the paragraph's current equations (as LaTeX,
// with the content the LaTeX leaves out) and its style. The caller adds
// what depends on the paragraph's story (a body paragraph's index and
// list facts, another story's name).
func paragraphEntry(p *tree.Node, text, id string, hasID bool, v model.View, opt Options) (Object, error) {
	e := Object{"text": text}
	if v != model.Current {
		if current := model.ParagraphText(p, model.Current); current != text {
			e["selectable_text"] = current
		}
	}
	if hasID {
		e["id"] = id
	}
	if eqs := model.CurrentEquations(p); len(eqs) > 0 {
		if opt.Equation == nil {
			return nil, ErrNoEquation
		}
		list := make([]any, len(eqs))
		for i, eq := range eqs {
			latex, _, losses := opt.Equation(eq)
			entry := Object{
				"index":    i + 1,
				"latex":    latex,
				"display":  model.IsLocal(eq, "oMathPara"),
				"editable": eq.Parent() == p,
			}
			if lost := view.ContentLosses(losses); len(lost) > 0 {
				l := make([]any, len(lost))
				for j, w := range lost {
					l[j] = w
				}
				entry["loss"] = l
			}
			if hasID {
				entry["id"] = EquationAddress(id, i+1)
			}
			list[i] = entry
		}
		e["equations"] = list
	}
	if s, ok := model.ParagraphStyle(p); ok {
		e["style"] = s
	}
	return e, nil
}

// containsString reports whether haystack contains needle.
func containsString(haystack, needle string) bool { return strings.Contains(haystack, needle) }

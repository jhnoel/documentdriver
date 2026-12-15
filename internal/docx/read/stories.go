package read

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// The note parts read shows notes from, at docxdriver's fixed names (as
// the view's).
const (
	footnotesPart = "word/footnotes.xml"
	endnotesPart  = "word/endnotes.xml"
)

// storyParagraph is a paragraph of a story other than the body that
// read shows, with the name of its story (header, footer, footnote,
// endnote).
type storyParagraph struct {
	node  *tree.Node
	story string
}

// storyEntries returns the find entries of the paragraphs of the other
// stories read shows, after the body's: those of the headers and footers
// the sections name (in section order, headers default, first, even, then
// footers, each part once), then those of the regular footnotes and then
// endnotes whose references the view shows, each in the order first
// referenced. An entry is paragraphEntry's with the story's name; its
// id is the address the text operations resolve it by (view's
// StoryParagraphs), absent when it has none. keep, when not nil,
// selects the entries by their paragraph and text in view v. main is
// the main document read renders the view from (the settled copy in the
// final and original views, view.Visibility.Settled): its sections name
// the headers and footers and its references the notes.
func storyEntries(st *model.Document, main *model.XML, v model.View, opt Options, keep func(p *tree.Node, text string) bool) ([]Object, error) {
	paras := shownStoryParagraphs(st, main, v)
	if len(paras) == 0 {
		return nil, nil
	}
	ids := map[*tree.Node]string{}
	for _, p := range view.StoryParagraphs(st) {
		ids[p.Node] = p.ID
	}
	var out []Object
	for _, p := range paras {
		text := model.ParagraphText(p.node, v)
		if keep != nil && !keep(p.node, text) {
			continue
		}
		id, hasID := ids[p.node]
		e, err := paragraphEntry(p.node, text, id, hasID, v, opt)
		if err != nil {
			return nil, err
		}
		e["story"] = p.story
		out = append(out, e)
	}
	return out, nil
}

// shownStoryParagraphs lists the paragraphs of the headers, footers and
// notes read shows in view v, in storyEntries' order, as main's sections
// and references name them.
func shownStoryParagraphs(st *model.Document, main *model.XML, v model.View) []storyParagraph {
	var out []storyParagraph
	seen := map[string]bool{}
	var chrome []*tree.Node
	for _, s := range view.ChromeMap(st.Pkg, main) {
		for _, slot := range s.Slots {
			if !slot.Explicit || seen[slot.Part] {
				continue
			}
			seen[slot.Part] = true
			x, ok := st.Pkg.Part(slot.Part)
			if !ok || x.Root() == nil {
				continue
			}
			chrome = append(chrome, x.Root())
			story := "header"
			if slot.Scope == "ftr" {
				story = "footer"
			}
			for _, p := range model.ParagraphsIn(x.Root()) {
				out = append(out, storyParagraph{p.Node, story})
			}
		}
	}
	roots := []*tree.Node{main.Doc.Node()}
	roots = append(roots, chrome...)
	for _, k := range []struct{ part, tag string }{{footnotesPart, "footnote"}, {endnotesPart, "endnote"}} {
		notes := regularNotes(st.Pkg, k.part, k.tag)
		if len(notes) == 0 {
			continue
		}
		for _, id := range referencedNotes(roots, k.tag+"Reference", v) {
			if n, ok := notes[id]; ok {
				for _, p := range model.ParagraphsIn(n) {
					out = append(out, storyParagraph{p.Node, k.tag})
				}
			}
		}
	}
	return out
}

// regularNotes returns the regular notes (w:footnote or w:endnote, named
// by tag, without a w:type) of the notes part by id; of several sharing
// an id the last, as read shows it.
func regularNotes(pkg *model.Package, part, tag string) map[string]*tree.Node {
	x, ok := pkg.Part(part)
	if !ok || x.Root() == nil {
		return nil
	}
	out := map[string]*tree.Node{}
	for n := range x.Root().ChildrenSeq() {
		if !model.IsW(n, tag) {
			continue
		}
		if _, typed := model.Attr(n, "type"); typed {
			continue
		}
		if id := model.AttrOr(n, "id"); id != "" {
			out[id] = n
		}
	}
	return out
}

// referencedNotes returns the ids of the note references (w:footnoteReference
// or w:endnoteReference, named by ref) under roots that view v shows, each
// once, in the order first referenced: the final view leaves out a
// reference inside a tracked deletion, the original view one inside a
// tracked insertion.
func referencedNotes(roots []*tree.Node, ref string, v model.View) []string {
	var out []string
	seen := map[string]bool{}
	for _, root := range roots {
		root.Walk(func(n *tree.Node) bool {
			if !model.IsW(n, ref) {
				return true
			}
			for p := n.Parent(); p != nil; p = p.Parent() {
				if v == model.Current && model.IsRevDel(p) || v == model.Baseline && model.IsRevIns(p) {
					return true
				}
			}
			if id := model.AttrOr(n, "id"); !seen[id] {
				seen[id] = true
				out = append(out, id)
			}
			return true
		})
	}
	return out
}

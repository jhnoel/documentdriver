package read

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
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
// endnote, text_box).
type storyParagraph struct {
	node  *tree.Node
	story string
}

// storyEntries returns the find entries of the paragraphs of the other
// stories read shows, after the body's: those of the body's text boxes,
// then those of the headers and footers
// the sections name (in section order, headers default, first, even, then
// footers, each part once), then those of the regular footnotes and then
// endnotes whose references the view shows, each in the order first
// referenced, the text boxes of a header, footer or note after it. An entry is paragraphEntry's with the story's name; its
// id is the address the text operations resolve it by (view's
// StoryParagraphs, given in ids), absent when it has none. match gives each
// paragraph's text as read shows it and whether to list it. main is
// the main document read renders the view from (the settled copy in the
// final and original views, view.Visibility.Settled): its sections name
// the headers and footers and its references the notes.
func storyEntries(st *model.Document, main *model.XML, ids map[*tree.Node]string, v model.View, opt Options, match func(p *tree.Node) (string, bool)) ([]Object, error) {
	paras := shownStoryParagraphs(st, main, v)
	if len(paras) == 0 {
		return nil, nil
	}
	var out []Object
	for _, p := range paras {
		text, ok := match(p.node)
		if !ok {
			continue
		}
		id, hasID := ids[p.node]
		e, err := paragraphEntry(p.node, text, id, hasID, opt)
		if err != nil {
			return nil, err
		}
		e["story"] = p.story
		out = append(out, e)
	}
	return out, nil
}

// boxParagraphs returns the paragraphs of the text boxes that the
// paragraphs paras of the story under root hold, as read shows them in
// view v (view.TextBoxParagraphs).
func boxParagraphs(root *tree.Node, paras []*tree.Node, v model.View) []*tree.Node {
	shown := map[model.View]view.View{model.All: view.Markup, model.Current: view.Final, model.Baseline: view.Original}[v]
	return view.TextBoxParagraphs(paras, model.FindTextBoxes(root).ByHost(), shown)
}

// nodesOf returns the nodes of paras.
func nodesOf(paras []model.Paragraph) []*tree.Node {
	out := make([]*tree.Node, len(paras))
	for i, p := range paras {
		out[i] = p.Node
	}
	return out
}

// noteBoxCopies records a note for each text box of the stories read
// shows whose stored copy reads differently (model.BoxCopy): Word shows
// one, an older program the other. So it does for each other form of
// content that read leaves out (model.TextBoxes.Left), and for each
// comment with a text box, whose words the comment's text holds.
func noteBoxCopies(st *model.Document) {
	roots := map[string]*tree.Node{st.Pkg.DocumentPartName(): st.XML.Root()}
	names := []string{st.Pkg.DocumentPartName()}
	for _, name := range append(view.ChromePartNames(st.Pkg, st.XML), footnotesPart, endnotesPart) {
		if x, ok := st.Pkg.Part(name); ok && roots[name] == nil {
			roots[name] = x.Root()
			names = append(names, name)
		}
	}
	comments := commentPartName(st.Pkg, ctypes.RelComments)
	if x, ok := st.Pkg.Part(comments); ok {
		for _, c := range rootChildren(x, "comment") {
			if boxes := model.FindTextBoxes(c); len(boxes.List) > 0 {
				st.Pkg.Note("comment:"+model.AttrOr(c, "id"), "the comment holds a text box: its words are in the comment's text, without an address, and no operation changes them")
			}
		}
	}
	ids := st.ParaIDs().IDs
	for _, name := range names {
		address := func(host *tree.Node) string {
			if id, ok := ids[host]; ok {
				return id.ID
			}
			return name
		}
		boxes := model.FindTextBoxes(roots[name])
		for _, l := range boxes.Left {
			st.Pkg.Note(address(l.Host), "content is stored in several forms for different programs (mc:AlternateContent): read shows the one for older programs, if any, and leaves out another, which holds text; no operation changes that one")
		}
		for _, c := range boxes.Copies {
			if c.Same() {
				continue
			}
			st.Pkg.Note(address(c.Host), "a text box is stored twice, and the copy for older programs reads differently from the one shown here; an edit changes the one shown and leaves that copy as it is")
		}
	}
}

// shownStoryParagraphs lists the paragraphs of the text boxes, headers,
// footers and notes read shows in view v, in storyEntries' order, as main's sections
// and references name them.
func shownStoryParagraphs(st *model.Document, main *model.XML, v model.View) []storyParagraph {
	var out []storyParagraph
	// add lists paras, of the story under root, and those of their text
	// boxes.
	add := func(root *tree.Node, paras []*tree.Node, story string) {
		if story != "" { // not the body's
			for _, p := range paras {
				out = append(out, storyParagraph{p, story})
			}
		}
		for _, p := range boxParagraphs(root, paras, v) {
			out = append(out, storyParagraph{p, "text_box"})
		}
	}
	add(st.XML.Body(), nodesOf(st.XML.Paragraphs()), "")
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
			add(x.Root(), nodesOf(model.ParagraphsIn(x.Root())), story)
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
				add(n, nodesOf(model.ParagraphsIn(n)), k.tag)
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

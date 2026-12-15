package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/build"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// keepStory gives the story root of part (held by h) paras as its
// content paragraph by paragraph, as paragraph.replace replaces one
// (rulings R2, R4, B10): the story's i-th paragraph takes the html's
// i-th, so each stays with its paragraph mark, ids and every property
// read does not show; content read shows unchanged keeps its runs
// (reuseContent), the rest is written from the runs it replaces, and the
// block element's style and CSS set what read shows
// (replaceParagraphProperties); a list item's membership is set as the
// story's list builder gives it (keepMembership). Track mode records
// only what differs. link names the part's hyperlink relationships for
// new links (nil: the part's link writer, env.storyLink). shown are
// the addresses read shows for the story's equations and placeholders
// (storyRefs).
//
// It reports false, having changed nothing, when the story is not one
// it can pair this way: other content than paragraphs and range markers
// (storyParagraphs), another number of paragraphs than the html has, a
// paragraph
// paragraph.replace refuses (another author's revision, a comment, a
// split field), an equation or placeholder sent back in another
// paragraph or out of order, with other LaTeX or text, nested
// paragraphs, a note, or paragraph CSS that does not parse. The caller
// then rebuilds the story.
func (env *Env) keepStory(h *core.Handle, part string, root *tree.Node, paras []build.Para, lists *build.Lists, link func(string) (string, error), shown map[string]string) (bool, error) {
	ps, ok := storyParagraphs(root)
	if !ok || len(ps) == 0 || len(ps) != len(paras) {
		return false, nil
	}
	pieces, owner, phs, ok := storyPieces(root, ps, shown)
	if !ok {
		return false, nil
	}
	sent := make([][]string, len(ps))
	for i, para := range paras {
		p := ps[i]
		if replaceBlocker(p, env.Author) != nil {
			return false, nil
		}
		a := para.Attrs
		if a.CSS.OK || a.IndentChars.OK {
			if _, err := html.ParagraphPropertiesWith(a.CSS.V, a.IndentChars.V, func(n string) string { return model.Side(p, n) }); err != nil {
				return false, nil
			}
		}
		for _, at := range para.Atoms {
			if at.Kind == html.AtomNote {
				return false, nil
			}
			if !isKept(at) {
				continue
			}
			k, ok := pieces[at.Ref]
			if !ok || owner[at.Ref] != p || !sameKept(at, k, phs[at.Ref]) {
				return false, nil
			}
			sent[i] = append(sent[i], at.Ref)
		}
		if !inDocumentOrder(p, sent[i], pieces) {
			return false, nil
		}
	}

	track := env.Mode == ModeTrack
	// The styles and the part's relationships are read once for the
	// story, not once per paragraph.
	reads := env.partReads(part)
	eqTemplate := ""
	for _, k := range pieces {
		if model.IsLocal(k.nodes[0], "oMath") || model.IsLocal(k.nodes[0], "oMathPara") {
			eqTemplate = math.RunProperties(k.nodes[0])
			break
		}
	}
	var inLists map[*tree.Node]model.ListInfo
	listed := func(p *tree.Node) bool {
		if inLists == nil {
			inLists = model.LoadNumbering(env.ReadModel()).ListInfo(root, model.Current)
		}
		_, ok := inLists[p]
		return ok
	}
	for i, para := range paras {
		p := ps[i]
		ru := reuseContent(reads, p, para.Atoms, pieces, true, track)
		if len(ru.cuts) > 0 {
			if err := cutRuns(h, p, ru.cuts); err != nil {
				return true, err
			}
			ru = reuseContent(reads, p, para.Atoms, pieces, true, track)
		}
		if !ru.same {
			t := replaceTarget{part: part, p: p, h: h, link: link, reads: reads,
				note: refuseNote("a note can be written only in a paragraph of the document's body")}
			if err := (&ReplaceParagraph{}).replaceContent(env, h, t, ru.atoms, sent[i], pieces, true, eqTemplate, ru); err != nil {
				return true, err
			}
		}
		if err := replaceParagraphProperties(env, h, p, para.Attrs, build.StyleOf(para.Attrs), reads.styles()); err != nil {
			return true, err
		}
		if err := env.keepMembership(h, p, para.Attrs, lists, listed); err != nil {
			return true, err
		}
	}
	return true, nil
}

// storyParagraphs lists the paragraphs of story root as read shows them,
// in order: its own, and those of the block content controls read shows
// without them (a page number gallery's w:sdt, nested ones too). False
// when the story holds anything else than these and range markers (a
// table, a content control holding one).
func storyParagraphs(root *tree.Node) ([]*tree.Node, bool) {
	var ps []*tree.Node
	var walk func(c *tree.Node, depth int) bool
	walk = func(c *tree.Node, depth int) bool {
		if depth > tree.MaxDepth {
			return false
		}
		for _, ch := range c.Elements() {
			switch {
			case model.IsW(ch, "p"):
				ps = append(ps, ch)
			case model.Classify(ch) == model.KindMarker:
			case model.IsW(ch, "sdt"):
				content := model.ChildW(ch, "sdtContent")
				if content == nil || !walk(content, depth+1) {
					return false
				}
			default:
				return false
			}
		}
		return true
	}
	if !walk(root, 0) {
		return nil, false
	}
	return ps, true
}

// storyPieces are the equations and placeholders of story root by the
// address read gives them (storyContentRefs), each with the paragraph of
// ps (the story's, storyParagraphs) that holds it (owner). False when
// a piece read shows is in a nested paragraph (a text box's), or a
// paragraph of ps holds a field that is not one placeholder: a
// paragraph's pieces are then not its own. phs are the placeholders by
// address. shown are the addresses read shows (storyContentRefs): a
// piece read does not show (in a text box's paragraph) is no piece of
// its own but part of the drawing that holds it, so a field split there
// blocks nothing.
func storyPieces(root *tree.Node, ps []*tree.Node, shown map[string]string) (pieces map[string]kept, owner map[string]*tree.Node, phs map[string]model.Placeholder, ok bool) {
	eqs, phs, _ := storyContentRefs(root, shown)
	for _, p := range ps {
		if _, blocked := model.Placeholders(p); blocked != "" {
			return nil, nil, nil, false
		}
	}
	own := make(map[*tree.Node]bool, len(ps))
	for _, p := range ps {
		own[p] = true
	}
	pieces, owner = map[string]kept{}, map[string]*tree.Node{}
	add := func(ref string, k kept) bool {
		p := enclosingParagraph(k.nodes[0])
		if !own[p] {
			return false
		}
		pieces[ref], owner[ref] = k, p
		return true
	}
	for ref, e := range eqs {
		if !add(ref, kept{ref: ref, nodes: []*tree.Node{e}}) {
			return nil, nil, nil, false
		}
	}
	for ref, ph := range phs {
		if !add(ref, kept{ref: ref, nodes: ph.Nodes, inRun: ph.InRun}) {
			return nil, nil, nil, false
		}
	}
	return pieces, owner, phs, true
}

// enclosingParagraph is the nearest w:p holding n, nil for none.
func enclosingParagraph(n *tree.Node) *tree.Node {
	for c := n.Parent(); c != nil; c = c.Parent() {
		if model.IsW(c, "p") {
			return c
		}
	}
	return nil
}

// sameKept reports whether atom a sends piece k (placeholder ph when it
// is one) back as the document has it: an equation with its LaTeX, a
// placeholder with its text unless its kind's text is not editable
// anyway, as paragraph.replace requires.
func sameKept(a html.Atom, k kept, ph model.Placeholder) bool {
	switch a.Kind {
	case html.AtomEquation:
		latex, _, _ := math.OMMLToLaTeX(k.nodes[0])
		return build.SameLaTeX(latex, a.Text, a.Display)
	case html.AtomOpaque:
		return a.Text == model.PlaceholderText(ph) || build.Textless(ph.Kind)
	}
	return false
}

// keepMembership gives story paragraph p the list membership of
// its html (a): a list item joins as the story's list builder says (no
// change when p already has it, nothing direct when its style gives it);
// a paragraph read shows in a list whose html is not a list item leaves
// it, its direct w:numPr removed (listed: whether read shows p in a
// list). Track mode records the change in a
// w:pPrChange. A paragraph that only its style puts in a list stays
// there: html cannot take it out without a w:numId 0, which read never
// shows.
func (env *Env) keepMembership(h *core.Handle, p *tree.Node, a html.ParaAttrs, lists *build.Lists, listed func(*tree.Node) bool) error {
	if !a.List.OK {
		ppr := model.ChildW(p, "pPr")
		if ppr == nil {
			return nil
		}
		np := model.ChildW(ppr, "numPr")
		if np == nil || !listed(p) {
			return nil
		}
		_, err := env.Rev.Property(h, ppr, func() error { return h.RemoveNode(np) })
		return err
	}
	ppr := model.ChildW(p, "pPr")
	made := ppr == nil
	if made {
		var err error
		if ppr, err = h.EnsureIn(p, docxedit.W("pPr")); err != nil {
			return err
		}
	}
	if _, err := env.Rev.Property(h, ppr, func() error { return lists.Apply(h, p, a) }); err != nil {
		return buildRejection(err, "html")
	}
	if made && len(ppr.Elements()) == 0 {
		return h.RemoveNode(ppr)
	}
	return nil
}

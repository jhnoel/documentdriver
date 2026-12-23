package ops

import (
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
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
// (readStory).
//
// A table of the story is kept whole (ruling B40): the html sent it
// back as read shows it (splitStoryTables, which counted tbl.gaps, the
// html paragraphs before each table), and the story has as many
// paragraphs before each table as the html, else the op is refused at
// html (storyTables.changed).
//
// It reports false, having changed nothing, when the story is not one
// it can pair this way: other content than paragraphs, tables and range
// markers (storyParagraphs), another number of paragraphs than the html
// has, a paragraph paragraph.replace refuses (another author's
// revision, a comment, a split field), an equation or placeholder sent
// back in another paragraph or out of order, with other LaTeX or text,
// nested paragraphs, a note, or paragraph CSS that does not parse. The
// caller then rebuilds the story; a story holding a table, which a
// rebuild would lose, is refused instead (storyTables.unpaired).
func (env *Env) keepStory(h *core.Handle, part string, root *tree.Node, paras []build.Para, lists *build.Lists, link func(string) (string, error), shown map[string]string, tbl *storyTables) (bool, error) {
	ps, before, ok := storyParagraphs(root)
	tables := len(before) > 0 || tbl != nil && len(tbl.gaps) > 0
	// unpaired is the outcome of a story that cannot be paired: rebuilt
	// by the caller, or refused when it holds a table.
	unpaired := func() (bool, error) {
		if !tables {
			return false, nil
		}
		return true, tbl.unpaired()
	}
	if tables && (!slices.Equal(before, tbl.gapsOrNil()) || len(ps) != len(paras)) {
		return true, tbl.changed()
	}
	if !ok || len(ps) == 0 || len(ps) != len(paras) {
		return unpaired()
	}
	pieces, owner, phs, ok := storyPieces(root, ps, shown)
	if !ok {
		return unpaired()
	}
	sent := make([][]string, len(ps))
	for i, para := range paras {
		p := ps[i]
		if replaceBlocker(p, env.Author) != nil {
			return unpaired()
		}
		a := para.Attrs
		if a.CSS.OK || a.IndentChars.OK {
			if _, err := html.ParagraphPropertiesWith(a.CSS.V, a.IndentChars.V, func(n string) string { return model.Side(p, n) }); err != nil {
				return unpaired()
			}
		}
		for _, at := range para.Atoms {
			if at.Kind == html.AtomNote {
				return unpaired()
			}
			if !isKept(at) {
				continue
			}
			k, ok := pieces[at.Ref]
			if !ok || owner[at.Ref] != p || !sameKept(at, k, phs[at.Ref]) {
				return unpaired()
			}
			sent[i] = append(sent[i], at.Ref)
		}
		if !inDocumentOrder(p, sent[i], pieces) {
			return unpaired()
		}
	}

	track := env.Mode == ModeTrack
	// The styles and the part's relationships are read once for the
	// story, not once per paragraph.
	reads := env.partReads(part)
	// A new equation takes the formatting of the story's first.
	eqTemplate := ""
	for _, p := range ps {
		if eqs := model.CurrentEquations(p); len(eqs) > 0 {
			eqTemplate = math.RunProperties(eqs[0])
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
		if ru.noDirection {
			return true, refuseDirection("html", strconv.Itoa(i+1)+" of the story")
		}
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
// without them (a page number gallery's w:sdt, nested ones too). before
// gives, for each table among them (a w:tbl, which read shows as one
// block and header.set keeps whole), the number of paragraphs before
// it. False when the story holds anything else than these and range
// markers; before then counts the tables met until then.
func storyParagraphs(root *tree.Node) (ps []*tree.Node, before []int, ok bool) {
	var walk func(c *tree.Node, depth int) bool
	walk = func(c *tree.Node, depth int) bool {
		if depth > tree.MaxDepth {
			return false
		}
		for _, ch := range c.Elements() {
			switch {
			case model.IsW(ch, "p"):
				ps = append(ps, ch)
			case model.IsW(ch, "tbl"):
				before = append(before, len(ps))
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
		return nil, before, false
	}
	return ps, before, true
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
		if inTable(k.nodes[0]) {
			return true // kept with its table, which is kept whole
		}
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

// storyTables is what header.set and footer.set keep of a story's
// tables (ruling B40; splitStoryTables).
type storyTables struct {
	// op is the operation's name ("header.set", "footer.set"), for its
	// refusals.
	op string
	// gaps are, for each table read shows of the story, in order, the
	// number of paragraphs the html has before it; nil when read shows
	// no table.
	gaps []int
}

// gapsOrNil is t's gaps, nil for a nil t.
func (t *storyTables) gapsOrNil() []int {
	if t == nil {
		return nil
	}
	return t.gaps
}

// name is the operation t serves, "header.set" for a nil t.
func (t *storyTables) name() string {
	if t == nil || t.op == "" {
		return "header.set"
	}
	return t.op
}

// changed is the refusal of html that changes, adds, moves or leaves
// out a table of the story, or has other paragraphs before one than
// the story has.
func (t *storyTables) changed() error {
	return reject("operation_failed", "html", "%s does not change a table: send the table back as read shows it, with the same paragraphs before it", t.name())
}

// unpaired is the refusal of html for a story holding a table whose
// paragraphs cannot be edited one by one (keepStory): rebuilding the
// story would lose the table.
func (t *storyTables) unpaired() error {
	return reject("operation_failed", "html", "%s keeps a story's table only while it edits each paragraph around it on its own, which this story does not allow (another author's revision, a comment, a field split across paragraphs, a note, or an equation or placeholder moved)", t.name())
}

// inTable reports whether n is inside a table (a w:tbl ancestor).
func inTable(n *tree.Node) bool {
	for c := n.Parent(); c != nil; c = c.Parent() {
		if model.IsW(c, "tbl") {
			return true
		}
	}
	return false
}

// keptTableRefs are the addresses of order (a story's equations eqs and
// placeholders phs by the address read shows, storyContentRefs) that
// are inside a table, in order: a table sent back as read shows it
// sends them back with it.
func keptTableRefs(eqs map[string]*tree.Node, phs map[string]model.Placeholder, order []string) []string {
	var out []string
	for _, ref := range order {
		var n *tree.Node
		if e, ok := eqs[ref]; ok {
			n = e
		} else if ph, ok := phs[ref]; ok && len(ph.Nodes) > 0 {
			n = ph.Nodes[0]
		}
		if n != nil && inTable(n) {
			out = append(out, ref)
		}
	}
	return out
}

// splitStoryTables parses html src of header.set or footer.set (op)
// into the story's paragraphs. readHTML is read's markup of the
// existing story (view.ReadStory; "" for none). When it shows no table,
// src holding one is refused as a table added (storyTables.changed),
// else parsed whole, as any story html. Otherwise each table read
// shows must be in src as read renders it, byte for byte, in the same
// order, and src may hold no other table: the tables are cut out, the
// html between them parsed as paragraphs, and gaps counts the
// paragraphs before each table, for keepStory to pair the story block
// by block. A table changed, added or left out is refused
// (storyTables.changed).
func splitStoryTables(op, readHTML, src string) ([]build.Para, *storyTables, error) {
	t := &storyTables{op: op}
	tables := readTables(readHTML)
	if len(tables) == 0 {
		if hasTable(src) {
			return nil, nil, t.changed()
		}
		paras, err := storyParas(src)
		return paras, t, err
	}
	var paras []build.Para
	rest := src
	for _, table := range tables {
		i := strings.Index(rest, table)
		if i < 0 || hasTable(rest[:i]) {
			return nil, nil, t.changed()
		}
		ps, err := storyParas(rest[:i])
		if err != nil {
			return nil, nil, err
		}
		paras = append(paras, ps...)
		t.gaps = append(t.gaps, len(paras))
		rest = rest[i+len(table):]
	}
	if hasTable(rest) {
		return nil, nil, t.changed()
	}
	ps, err := storyParas(rest)
	if err != nil {
		return nil, nil, err
	}
	return append(paras, ps...), t, nil
}

// storyParas parses story html src (no table) into paragraphs, as
// header.set and footer.set take them, refused at html.
func storyParas(src string) ([]build.Para, error) {
	items, err := html.ParseFragment(src, math.LaTeXToOMML)
	if err != nil {
		return nil, parseRejection(err, "html")
	}
	paras, err := build.Paragraphs(items)
	if err != nil {
		return nil, buildRejection(err, "html")
	}
	return paras, nil
}

// tableOpen and tableClose are the tags of a table in html.
const (
	tableOpen  = "<table"
	tableClose = "</table>"
)

// isTableOpen reports whether s, at a "<table", starts a table tag
// (not "<tablex").
func isTableOpen(s string) bool {
	if len(s) <= len(tableOpen) {
		return len(s) == len(tableOpen)
	}
	switch s[len(tableOpen)] {
	case ' ', '>', '/', '\t', '\n', '\r', '\f':
		return true
	}
	return false
}

// hasTable reports whether html s holds a table start tag, in any case.
func hasTable(s string) bool {
	low := ascii.Lower(s)
	for i := strings.Index(low, tableOpen); i >= 0; {
		if isTableOpen(low[i:]) {
			return true
		}
		j := strings.Index(low[i+1:], tableOpen)
		if j < 0 {
			break
		}
		i += 1 + j
	}
	return false
}

// readTables are the outermost tables of read's markup s, each as read
// wrote it, from its start tag to its end tag, in order. read escapes
// "<" in text and attribute values, so every "<table" and "</table>"
// in its markup is a tag, and its tables nest properly.
func readTables(s string) []string {
	var out []string
	depth, start := 0, 0
	for i := 0; i < len(s); {
		j := strings.IndexByte(s[i:], '<')
		if j < 0 {
			break
		}
		i += j
		switch {
		case strings.HasPrefix(s[i:], tableClose):
			if depth > 0 {
				depth--
				if depth == 0 {
					out = append(out, s[start:i+len(tableClose)])
				}
			}
			i += len(tableClose)
			continue
		case strings.HasPrefix(s[i:], tableOpen) && isTableOpen(s[i:]):
			if depth == 0 {
				start = i
			}
			depth++
		}
		i++
	}
	return out
}

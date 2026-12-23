package apply

import (
	"crypto/sha256"
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/plan"
)

// The narrowed comparison (ruling C-batch3-10). changed stays judged by
// what read shows (paragraphsByID), but only paragraphs whose read can
// have changed are rendered, on each side, from a render of chosen
// blocks (view.RenderAgentBlocks). A paragraph's read is a function of
// its own bytes, the shared parts the renderer reads and its context in
// the body. The context the renderer takes from other paragraphs, found
// in internal/docx/view, and the rule that covers each:
//
//   - the blocks next to it (list grouping, the start tags of the list
//     item and list read shows with a paragraph): a block whose
//     neighbour changed counts as changed (blockFacts' keys are compared
//     with their neighbours');
//   - list membership and labels (model.Numbering ListInfo and
//     ListMarkers, counted forward through the body): when a changed
//     block holds a numbered paragraph on either side, every numbered
//     paragraph from the first changed block on is a candidate, and a
//     candidate in a run of numbered blocks brings the whole run, as the
//     render groups it into one list (widenToLists);
//   - repeated paragraph ids ("~n", counted in document order): a block's
//     key holds its addresses, so a block whose paragraph's number moved
//     counts as changed;
//   - revision numbers (view.RevisionNumbers: a revision whose w:id an
//     earlier one holds is numbered "id~k" across the body, headers,
//     footers and notes): a changed block that holds an insertion,
//     deletion or property change takes the full comparison when a
//     revision id repeats on either side (view.RevisionIDsRepeat); with
//     none repeating every revision shows its stored id;
//   - moves and custom XML revisions (range markers that span
//     paragraphs), cell revisions, note labels and note bodies (counted
//     across the body; a paragraph's read holds its notes' reads), and
//     section breaks (which headers and footers a section shows, and the
//     sections' own reads): a changed block that holds one of them, or a
//     render of candidates that shows a note reference, takes the full
//     comparison;
//   - text boxes (list labels counted across them): a changed block that
//     holds one takes the full comparison;
//   - table numbers (data-table, TablePositions): they are on table, row
//     and cell elements, never in a paragraph's read;
//   - complex fields (fieldInstructions) and comment ranges: read per
//     paragraph group, which in the markup view is the paragraph;
//   - the shared parts (styles, numbering, settings, theme, fonts,
//     relationships, media, headers, footers, notes, comments): any part
//     but the main document part in the write set takes the full
//     comparison, as does any change outside the body's blocks (the
//     document's root, the body's own markup, content control wrappers,
//     the body-level section), and a header, footer or note paragraph
//     address that is not on both sides.
//
// Anything else takes the full comparison. The tests run both on every
// plan (Options.crossCheck) and fail when they differ.

// docFacts is what the narrowed comparison needs of one document, read
// without rendering it and without keeping its tree: its addresses, its
// body blocks and the hash of everything outside them.
type docFacts struct {
	// order are the addresses paragraphsByID compares, in its order; has
	// holds them.
	order []string
	has   map[string]bool
	// blocks are the body's top-level blocks (view.BodyBlocks), in order.
	blocks []blockFact
	// stories are the header, footer and note paragraph addresses.
	stories map[string]bool
	// skeleton is the hash of the main part outside its blocks.
	skeleton [sha256.Size]byte
	// namespaces are the root's namespace declarations (rootNamespaces).
	namespaces map[string]string
}

// blockFact is one top-level body block: the hash of its addresses and
// bytes (paraIds left out), the addresses of the paragraphs in it, which
// of those are numbered (list members), whether it holds a revision
// (kindRevision), and whether it is local: it holds no element of
// kindShared.
type blockFact struct {
	key      [sha256.Size]byte
	addrs    []string
	numbered []string
	list     bool // a paragraph block whose paragraph is numbered: one the render groups into a list
	local    bool
	revision bool
}

// readFacts reads d's docFacts.
func readFacts(d *model.Document) docFacts {
	ids := d.ParaIDs().IDs
	paras := d.XML.ShownParagraphs()
	f := docFacts{has: make(map[string]bool, len(paras)), stories: map[string]bool{}}
	f.order = make([]string, 0, len(paras))
	for _, p := range paras {
		if id, ok := ids[p]; ok && !f.has[id.ID] {
			f.has[id.ID] = true
			f.order = append(f.order, id.ID)
		}
	}
	for _, p := range view.StoryParagraphs(d) {
		if p.Comment {
			continue
		}
		id := strings.Clone(p.ID) // it may share its part's source, which the facts outlive
		f.stories[id] = true
		if !f.has[id] {
			f.has[id] = true
			f.order = append(f.order, id)
		}
	}
	lists := d.Numbering().ListInfo(d.Scope(), model.All)
	blocks := view.BodyBlocks(d)
	index := make(map[*tree.Node]int, len(blocks))
	f.blocks = make([]blockFact, len(blocks))
	for i, b := range blocks {
		index[b] = i
		f.blocks[i].local = true
		if _, ok := lists[b]; ok && model.IsW(b, "p") {
			f.blocks[i].list = true
		}
	}
	for _, p := range paras {
		id, ok := ids[p]
		if !ok {
			continue
		}
		for a := p; a != nil; a = a.Parent() {
			if i, ok := index[a]; ok {
				f.blocks[i].addrs = append(f.blocks[i].addrs, id.ID)
				if _, ok := lists[p]; ok {
					f.blocks[i].numbered = append(f.blocks[i].numbered, id.ID)
				}
				break
			}
		}
	}
	h := sha256.New()
	var buf []byte
	for i, b := range blocks {
		bf := &f.blocks[i]
		h.Reset()
		for _, a := range bf.addrs {
			buf = append(append(buf[:0], a...), 0)
			h.Write(buf)
		}
		buf = writeXMLText(h, nodeText(d.XML.Doc, b), buf, func(local string) {
			switch localKind(local) {
			case kindRevision:
				bf.revision = true
			case kindShared:
				bf.local = false
			}
		})
		h.Sum(bf.key[:0])
	}
	f.skeleton = skeletonHash(d, index)
	f.namespaces = rootNamespaces(d)
	return f
}

// nodeText is element n's text as d holds it: its span of the bytes d
// was parsed from when n is unchanged since, else its serialisation.
func nodeText(d *tree.Document, n *tree.Node) string {
	if s, e, ok := n.SpanIn(d); ok && !n.Modified() {
		return d.OriginalString()[s:e]
	}
	return string(n.Bytes())
}

// elementKind is what an element of a body block, by its local name, is
// to the reads of other paragraphs (localKind).
type elementKind int

const (
	// kindLocal elements leave other paragraphs' reads alone.
	kindLocal elementKind = iota
	// kindRevision elements (an insertion or deletion, a property
	// change) show under their stored id unless a revision id repeats in
	// the document, when they are numbered across it.
	kindRevision
	// kindShared elements reach other paragraphs' reads: a move or a
	// custom XML revision and its range markers, a cell revision, a note
	// reference, a section break, a text box.
	kindShared
)

// localKind classifies an element of a body block by its local name, in
// any namespace, which errs on the side of the full comparison.
func localKind(local string) elementKind {
	switch {
	case local == "ins", local == "del", strings.HasSuffix(local, "Change"):
		return kindRevision
	case strings.HasPrefix(local, "moveFrom"), strings.HasPrefix(local, "moveTo"),
		strings.HasPrefix(local, "cellIns"), strings.HasPrefix(local, "cellDel"), local == "cellMerge",
		strings.HasPrefix(local, "customXmlIns"), strings.HasPrefix(local, "customXmlDel"),
		strings.HasPrefix(local, "customXmlMove"),
		local == "footnoteReference", local == "endnoteReference",
		local == "sectPr", local == "txbxContent":
		return kindShared
	}
	return kindLocal
}

// skeletonHash is the hash of d's main part outside the blocks in
// inBlock: every start and end tag, and every other node but white
// space, of what a render reads around its blocks (the body, content
// control and alternate content wrappers, the body's section). Where the
// blocks stand among them is left out: an inserted or deleted block
// changes the blocks, not the skeleton. White space between blocks never
// renders. Of the root, its name and attributes count but not its
// namespace declarations or mc:Ignorable, which no render reads; they
// are rootNamespaces. It walks only the tree the tokenizer built, so its
// depth is bounded (tree.MaxDepth).
func skeletonHash(d *model.Document, inBlock map[*tree.Node]int) [sha256.Size]byte {
	h := sha256.New()
	var walk func(n *tree.Node)
	walk = func(n *tree.Node) {
		if _, ok := inBlock[n]; ok {
			return
		}
		switch n.Kind() {
		case tree.ElementNode:
			h.Write(n.StartTag())
			for c := range n.ChildrenSeq() {
				walk(c)
			}
			h.Write(n.EndTag())
		case tree.TextNode:
			if s := n.RawString(); strings.TrimSpace(s) != "" {
				h.Write([]byte(s))
			}
		default:
			h.Write([]byte(n.RawString()))
		}
	}
	if r := d.XML.Root(); r != nil {
		h.Write([]byte(r.Name()))
		for name, v := range r.AttrsSeq() {
			if name == "xmlns" || strings.HasPrefix(name, "xmlns:") || strings.HasSuffix(name, ":Ignorable") {
				continue
			}
			h.Write([]byte("\x00" + name + "=" + v))
		}
		for c := range r.ChildrenSeq() {
			walk(c)
		}
	}
	var sum [sha256.Size]byte
	h.Sum(sum[:0])
	return sum
}

// rootNamespaces returns the namespace declarations of d's root, by
// prefix ("" for the default namespace).
func rootNamespaces(d *model.Document) map[string]string {
	out := map[string]string{}
	if r := d.XML.Root(); r != nil {
		// Copies: the facts outlive the tree, whose source the values share.
		r.Declarations(func(prefix, uri string) { out[strings.Clone(prefix)] = strings.Clone(uri) })
	}
	return out
}

// narrowOK reports whether the narrowed comparison may judge the plan
// whose write set is changed: only out's main document part changed, and
// nothing of it outside its blocks.
func narrowOK(changed []string, out *model.Document, before, after docFacts) bool {
	main := plan.PartKey(out.Pkg.DocumentPartName())
	for _, name := range changed {
		if plan.PartKey(name) != main {
			return false
		}
	}
	if before.skeleton != after.skeleton {
		return false
	}
	// A declaration may be added (a paragraph id adds w14), never taken
	// away or bound to another namespace: the parts parse namespace well
	// formed, so no element of the input changes its namespace.
	for prefix, uri := range before.namespaces {
		if now, ok := after.namespaces[prefix]; !ok || now != uri {
			return false
		}
	}
	for id := range before.stories {
		if !after.stories[id] {
			return false
		}
	}
	for id := range after.stories {
		if !before.stories[id] {
			return false
		}
	}
	return true
}

// candidates returns the addresses whose read can differ between before
// and after (the rules at the top of this file), and false when the
// change is not provably local. An address not in it is unchanged.
// revisions is set when a changed block holds a revision: the change is
// local only when no revision id repeats on either side
// (view.RevisionIDsRepeat).
func candidates(before, after docFacts) (cand map[string]bool, revisions, ok bool) {
	cb := changedBlocks(before, after)
	ca := changedBlocks(after, before)
	cand = map[string]bool{}
	numbered := false
	for _, side := range []struct {
		f       docFacts
		changed []bool
	}{{before, cb}, {after, ca}} {
		for i, c := range side.changed {
			if !c {
				continue
			}
			b := side.f.blocks[i]
			if !b.local {
				return nil, false, false
			}
			revisions = revisions || b.revision
			for _, a := range b.addrs {
				cand[a] = true
			}
			numbered = numbered || len(b.numbered) > 0
		}
	}
	for _, side := range []struct {
		f       docFacts
		changed []bool
	}{{before, cb}, {after, ca}} {
		// An address outside every block (a paragraph of an alternate
		// content branch the render does not show) that is not on both
		// sides cannot be judged here.
		inBlocks := 0
		for _, b := range side.f.blocks {
			inBlocks += len(b.addrs)
		}
		if len(side.f.order)-len(side.f.stories) != inBlocks {
			return nil, false, false
		}
		if !numbered {
			continue
		}
		first := len(side.changed)
		for i, c := range side.changed {
			if c {
				first = i
				break
			}
		}
		for _, b := range side.f.blocks[first:] {
			for _, a := range b.numbered {
				cand[a] = true
			}
		}
	}
	for grew := true; grew; {
		grew = widenRuns(before, cand) || widenRuns(after, cand)
	}
	return cand, revisions, true
}

// changedBlocks marks the blocks of x that are not in y with the same
// key and the same neighbours' keys.
func changedBlocks(x, y docFacts) []bool {
	at := make(map[[sha256.Size]byte]int, len(y.blocks))
	for i, b := range y.blocks {
		at[b.key] = i
	}
	key := func(f docFacts, i int) [sha256.Size]byte {
		if i < 0 || i >= len(f.blocks) {
			return [sha256.Size]byte{}
		}
		return f.blocks[i].key
	}
	out := make([]bool, len(x.blocks))
	for i, b := range x.blocks {
		j, ok := at[b.key]
		out[i] = !ok || key(x, i-1) != key(y, j-1) || key(x, i+1) != key(y, j+1)
	}
	return out
}

// widenRuns adds to cand every address of each run of list blocks of f
// (consecutive paragraph blocks whose paragraph is numbered, which the
// render groups into one list) that holds a candidate, and reports
// whether it added any.
func widenRuns(f docFacts, cand map[string]bool) bool {
	grew := false
	for i := 0; i < len(f.blocks); {
		if !f.blocks[i].list {
			i++
			continue
		}
		begin, hit := i, false
		for ; i < len(f.blocks) && f.blocks[i].list; i++ {
			for _, a := range f.blocks[i].addrs {
				hit = hit || cand[a]
			}
		}
		if !hit {
			continue
		}
		for _, b := range f.blocks[begin:i] {
			for _, a := range b.addrs {
				if !cand[a] {
					cand[a] = true
					grew = true
				}
			}
		}
	}
	return grew
}

// renderCandidates renders the blocks of d that hold a candidate
// (view.RenderAgentBlocks, with read's options as paragraphsByID sets
// them) and returns what read shows of each paragraph in them
// (shownElements) with the paragraphs by address, and the render. It
// reports false when the render shows a note reference (a paragraph's
// read holds its notes', which a render of chosen blocks leaves out) or
// a paragraph outside the candidates that d holds (the render grouped
// more into a list than widenRuns did).
func renderCandidates(d *model.Document, f docFacts, cand map[string]bool, opt view.Options) (map[string][sha256.Size]byte, map[string]*tree.Node, *view.Rendered, bool, error) {
	if opt.Equation == nil {
		opt.Equation = math.OMMLToLaTeX
	}
	opt.SectionInventory = true // as read renders it
	ids := d.ParaIDs().IDs
	keep := map[*tree.Node]bool{}
	nodes := map[string]*tree.Node{}
	for i, b := range view.BodyBlocks(d) {
		hit := false
		for _, a := range f.blocks[i].addrs {
			hit = hit || cand[a]
		}
		if !hit {
			continue
		}
		keep[b] = true
		b.Walk(func(n *tree.Node) bool {
			if model.IsW(n, "p") {
				if id, ok := ids[n]; ok && cand[id.ID] {
					if _, seen := nodes[id.ID]; !seen {
						nodes[id.ID] = n
					}
				}
			}
			return true
		})
	}
	r, err := view.RenderAgentBlocks(d, opt, keep)
	if err != nil {
		return nil, nil, nil, false, err
	}
	if strings.Contains(r.HTML, `data-note="`) {
		return nil, nil, nil, false, nil
	}
	shown, _ := shownElements(r.HTML)
	for id := range shown {
		if !cand[id] {
			return nil, nil, nil, false, nil
		}
	}
	return shown, nodes, r, true, nil
}

// narrowChanges is paragraphChanges for a plan whose candidates are cand
// (candidates): new and deleted addresses by the facts, and each
// candidate on both sides by its read in the renders of in and out
// (renderCandidates). It reports false when a render cannot judge them.
func narrowChanges(in, out *model.Document, before, after docFacts, cand map[string]bool, opt view.Options) (changed, deleted []string, rendered *view.Rendered, ok bool, err error) {
	shownB, nodesB, _, ok, err := renderCandidates(in, before, cand, opt)
	if err != nil || !ok {
		return nil, nil, nil, ok, err
	}
	shownA, nodesA, rendered, ok, err := renderCandidates(out, after, cand, opt)
	if err != nil || !ok {
		return nil, nil, nil, ok, err
	}
	for _, id := range after.order {
		switch {
		case !before.has[id]:
			changed = append(changed, id)
		case cand[id]:
			pb, pa := nodesB[id], nodesA[id]
			if pb == nil || pa == nil {
				return nil, nil, nil, false, nil // not in a block: not judged here
			}
			if paragraphRead(shownB, id, pb) != paragraphRead(shownA, id, pa) {
				changed = append(changed, id)
			}
		}
	}
	return changed, goneFrom(before, after), rendered, true, nil
}

// judge sets f's changed and deleted paragraphs, the headers' and
// footers' reads by section and the changed paragraphs' markup, from the
// input bytes and the output's read model (f.output), whose facts are
// before and after. The narrowed comparison judges the plan when the
// change is provably local (judgeNarrow); any other plan, and every plan
// under Options.crossCheck, takes the full one: both documents rendered
// whole (paragraphsByID). The input's read model is opened again only
// here, after the working copy is gone, so the run never holds two of
// them while the operations run.
func (f *folded) judge(input []byte, before, after docFacts, opt Options) error {
	var in *model.Document
	open := func() error {
		var err error
		if in == nil {
			in, err = model.OpenDocument(input)
		}
		return err
	}
	if err := f.judgeNarrow(open, &in, before, after, opt.View); err != nil {
		return err
	}
	if f.narrowed && !opt.crossCheck {
		return nil
	}
	if err := open(); err != nil {
		return err
	}
	b, _, err := paragraphsByID(in, opt.View)
	if err != nil {
		return err
	}
	a, rendered, err := paragraphsByID(f.output, opt.View)
	if err != nil {
		return err
	}
	paras, deleted := paragraphChanges(b, a)
	markup := view.AffectedMarkupOf(rendered, f.output, paras)
	if !f.narrowed {
		f.paras, f.deleted, f.markup = paras, deleted, markup
		f.storiesBefore, f.storiesAfter = b.stories, a.stories
		return nil
	}
	switch {
	case !slices.Equal(f.paras, paras):
		return fmt.Errorf("narrowed changed %v, full %v", f.paras, paras)
	case !slices.Equal(f.deleted, deleted):
		return fmt.Errorf("narrowed deleted %v, full %v", f.deleted, deleted)
	case !maps.Equal(f.markup, markup):
		return fmt.Errorf("narrowed markup differs from the full one for changed %v", paras)
	case !maps.Equal(b.stories, a.stories):
		return fmt.Errorf("narrowed comparison kept the headers and footers, the full one did not")
	}
	return nil
}

// judgeNarrow sets f's changed and deleted paragraphs and their markup
// by the narrowed comparison, and f.narrowed, when the change is
// provably local (narrowOK, candidates, narrowChanges); otherwise it
// leaves f as it is. open opens the input's read model into *in when it
// is needed (a candidate on both sides).
func (f *folded) judgeNarrow(open func() error, in **model.Document, before, after docFacts, opt view.Options) error {
	if !narrowOK(f.changed, f.output, before, after) {
		return nil
	}
	cand, revisions, ok := candidates(before, after)
	if !ok {
		return nil
	}
	f.markup = map[string]string{}
	if len(cand) == 0 {
		f.paras, f.deleted, f.narrowed = newIn(before, after), goneFrom(before, after), true
		f.storiesBefore, f.storiesAfter = nil, nil
		return nil
	}
	if err := open(); err != nil {
		return err
	}
	if revisions && (view.RevisionIDsRepeat(*in) || view.RevisionIDsRepeat(f.output)) {
		return nil
	}
	changed, deleted, rendered, ok, err := narrowChanges(*in, f.output, before, after, cand, opt)
	if err != nil || !ok {
		return err
	}
	f.paras, f.deleted, f.narrowed = changed, deleted, true
	f.storiesBefore, f.storiesAfter = nil, nil
	f.markup = view.AffectedMarkupOf(rendered, f.output, changed)
	return nil
}

// newIn returns, in after's order, the addresses after has that
// before lacks.
func newIn(before, after docFacts) []string {
	var out []string
	for _, id := range after.order {
		if !before.has[id] {
			out = append(out, id)
		}
	}
	return out
}

// goneFrom returns, in before's order, the addresses before has that
// after lacks.
func goneFrom(before, after docFacts) []string {
	var out []string
	for _, id := range before.order {
		if !after.has[id] {
			out = append(out, id)
		}
	}
	return out
}

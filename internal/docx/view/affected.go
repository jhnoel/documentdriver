package view

import (
	"sort"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// AffectedMarkup returns, for each requested paragraph address, the agent
// markup of the body block that renders it in the markup view (for a
// paragraph in a table cell, the smallest block of the cell holding it:
// the paragraph, or its list; blockIndex): the
// "affected" markup edit reports carry (docxdriver's commands/mod.rs
// affected_markup). One render serves every address; a text box's
// paragraph has the markup of the smallest block of the box holding it,
// an address no block lists is found by its rendered id attribute, and
// an address not rendered at all is absent from the result. A paragraph
// of a header, footer or note (StoryParagraphs) has the markup of the
// smallest block of the story holding it. Markup that references notes is followed by the asides read
// writes, cut to those notes (withNotes): what read shows of that
// address (ruling B43).
//
// The render emits only what the addresses need: the top-level body
// blocks that hold their paragraphs (whole lists, as the markup groups
// them) and the headers and footers that hold their story paragraphs;
// the rest of the document is laid out, never rendered. A note paragraph,
// or a document rendered without an equation converter, takes the full
// render, as does an address whose markup references a note (a
// filtered render emits no note bodies). The result is
// AffectedMarkupFull's.
func AffectedMarkup(d *model.Document, paraIDs []string, opt Options) (map[string]string, error) {
	found := map[string]string{}
	if len(paraIDs) == 0 {
		return found, nil
	}
	if opt.Equation == nil {
		// ErrNoEquation depends on every part the full render renders.
		return AffectedMarkupFull(d, paraIDs, opt)
	}
	ids := d.ParaIDs().IDs
	opt.StoriesOnce = true // an address has the markup of its first rendering
	r := newRenderer(d, d.XML, Markup, opt, nil, true)
	f, ok := r.affectedFilter(ids, paraIDs)
	if !ok {
		return AffectedMarkupFull(d, paraIDs, opt)
	}
	out := r.renderParts(ids, f)
	if r.err != nil {
		return nil, r.err
	}
	found = markupOf(out, paraIDs, blockIndex(out, ids), func(s string) string { return s })
	for _, m := range found {
		if strings.Contains(m, noteRefAttr) {
			return AffectedMarkupFull(d, paraIDs, opt)
		}
	}
	return found, nil
}

// AffectedMarkupFull is AffectedMarkup from a render of the whole
// document: the reference the filtered render is tested against.
func AffectedMarkupFull(d *model.Document, paraIDs []string, opt Options) (map[string]string, error) {
	found := map[string]string{}
	if len(paraIDs) == 0 {
		return found, nil
	}
	r, err := Render(d, Markup, opt)
	if err != nil {
		return nil, err
	}
	return markupOf(r, paraIDs, blockIndex(r, d.ParaIDs().IDs), agentForm(LoadStyles(d.Pkg))), nil
}

// blockSpan is where a paragraph's markup is: body block i, or within
// it, its inner block j (Block.Inner; -1 for the block itself), or, with
// j inBox, region i (a text box's block, RegionBox).
type blockSpan struct{ i, j int }

// inBox is the blockSpan.j of a text box's block.
const inBox = -2

// blockIndex maps each body paragraph address to the first body block
// listing its paragraph and, for a table, to the smallest of the
// table's inner blocks listing it (a cell's paragraph, or the list it is
// an item of), so a cell paragraph is reported as read shows it in its
// cell, not as the whole table.
func blockIndex(r *Rendered, ids map[*tree.Node]model.ParaID) map[string]blockSpan {
	blockOf := map[string]blockSpan{}
	for i, b := range r.Blocks {
		for _, p := range b.Paragraphs {
			if id, ok := ids[p]; ok {
				if _, seen := blockOf[id.ID]; !seen {
					blockOf[id.ID] = blockSpan{i, -1}
				}
			}
		}
		for j, n := range b.Inner {
			for _, p := range n.Paragraphs {
				id, ok := ids[p]
				if !ok {
					continue
				}
				if at := blockOf[id.ID]; at.i == i && (at.j < 0 || n.End-n.Start < b.Inner[at.j].End-b.Inner[at.j].Start) {
					blockOf[id.ID] = blockSpan{i, j}
				}
			}
		}
	}
	for i, g := range r.Regions {
		if g.Kind != RegionBox {
			continue
		}
		for _, p := range g.Paragraphs {
			id, ok := ids[p]
			if !ok {
				continue // another story's, found by its id attribute
			}
			if at, seen := blockOf[id.ID]; !seen || at.j == inBox && g.End-g.Start < r.Regions[at.i].End-r.Regions[at.i].Start {
				blockOf[id.ID] = blockSpan{i, inBox}
			}
		}
	}
	return blockOf
}

// affectedFilter selects what rendering the paragraphs with addresses
// want needs: for a body paragraph the top-level body block holding it
// (found through its ancestors, so a text box or table cell paragraph
// selects its block), for a header or footer paragraph that part. It
// sets the renderer's story addresses. It reports false when an address
// is a note paragraph's: the notes need the whole body.
func (r *renderer) affectedFilter(ids map[*tree.Node]model.ParaID, want []string) (*renderFilter, bool) {
	f := &renderFilter{blocks: blockFilter{}, chrome: map[string]bool{}}
	wanted := make(map[string]bool, len(want))
	for _, id := range want {
		wanted[id] = true
	}
	story := r.storyParagraphs(ids)
	r.story = make(map[*tree.Node]model.ParaID, len(story))
	for _, p := range story {
		r.story[p.Node] = model.ParaID{ID: p.ID, Ord: -1}
		if !wanted[p.ID] {
			continue
		}
		if p.Part == footnotesPart || p.Part == endnotesPart {
			return nil, false
		}
		f.chrome[p.Part] = true
	}
	b := r.main.Body()
	if b == nil {
		return f, true
	}
	top := map[*tree.Node]bool{}
	for _, c := range effectiveStoryChildren(b, "p", "tbl") {
		top[c] = true
	}
	for n, id := range ids {
		if !wanted[id.ID] {
			continue
		}
		for a := n; a != nil; a = a.Parent() {
			if top[a] {
				f.blocks[a] = true
				break
			}
		}
	}
	return f, true
}

// agentForm turns full markup into agent markup (AgentHTML) with the
// document's style catalog.
func agentForm(styles *Styles) func(string) string {
	catalog := styles.Catalog()
	def, hasDef := styles.DefaultParagraphStyle()
	return func(html string) string { return AgentHTML(html, catalog, def, hasDef) }
}

// markupOf finds each address's markup in a rendering, through form:
// agentForm for a full render, the identity for one in agent mode. Each
// is followed by its notes (withNotes). A piece of the rendering is cut
// once, whatever number of addresses it holds.
func markupOf(r *Rendered, paraIDs []string, blockOf map[string]blockSpan, form func(string) string) map[string]string {
	blocks := map[blockSpan]string{}
	regions := map[int]string{}
	found := map[string]string{}
	notes := newNoteIndex(r, form)
	inBody, inHTML := idPlaces{html: r.Body}, idPlaces{html: r.HTML}
	stories := storyRegions{r: r}
	for _, id := range paraIDs {
		at, ok := blockOf[id]
		if !ok {
			if n, has := inBody.first(id); has {
				i := sort.Search(len(r.Blocks), func(i int) bool { return n < r.Blocks[i].End })
				at, ok = blockSpan{i, -1}, i < len(r.Blocks) && r.Blocks[i].Start <= n
			}
		}
		if !ok {
			n, has := inHTML.first(id)
			if !has {
				continue
			}
			i := stories.at(n)
			if i < 0 {
				continue
			}
			m, done := regions[i]
			if !done {
				m = notes.withNotes(form(r.HTML[r.Regions[i].Start:r.Regions[i].End]))
				regions[i] = m
			}
			found[id] = m
			continue
		}
		m, done := blocks[at]
		if !done {
			text := ""
			if at.j == inBox {
				g := r.Regions[at.i]
				text = r.HTML[g.Start:g.End]
			} else {
				b := r.Blocks[at.i]
				start, end := b.Start, b.End
				if at.j >= 0 {
					n := b.Inner[at.j]
					start, end = b.Start+n.Start, b.Start+n.End
				}
				text = r.Body[start:end]
			}
			m = notes.withNotes(form(text))
			blocks[at] = m
		}
		found[id] = m
	}
	return found
}

// idPlaces finds where the markup html first has an id attribute, its text
// gone through once, when first asked for.
type idPlaces struct {
	html   string
	places map[string]int
}

// first returns the offset of the first id="id" in the markup, and whether
// it has one.
func (x *idPlaces) first(id string) (int, bool) {
	if x.places == nil {
		x.places = map[string]int{}
		const attr = `id="`
		for from := 0; ; {
			n := strings.Index(x.html[from:], attr)
			if n < 0 {
				break
			}
			at := from + n
			from = at + len(attr)
			if v, _, ok := strings.Cut(x.html[from:], `"`); ok {
				if _, seen := x.places[v]; !seen {
					x.places[v] = at
				}
			}
		}
	}
	at, ok := x.places[id]
	return at, ok
}

// storyRegions finds the smallest region of a story holding an offset of
// r's HTML. Regions nest or are apart.
type storyRegions struct {
	r *Rendered
	// order are the regions' indexes by start, outer before inner; within
	// is, for each, the place in order of the one around it, or -1.
	order, within []int
}

// at is the index of the smallest region of r whose markup holds the
// offset at: a header's or footer's, a note's or a text box's block (the
// paragraph, or the list holding it, in a table's cell too, as for a body
// paragraph), or a header or footer; -1 when none does.
func (x *storyRegions) at(at int) int {
	regions := x.r.Regions
	if x.order == nil {
		x.order = []int{}
		for i, g := range regions {
			if g.Part != "" {
				x.order = append(x.order, i)
			}
		}
		sort.SliceStable(x.order, func(a, b int) bool {
			g, h := regions[x.order[a]], regions[x.order[b]]
			return g.Start < h.Start || g.Start == h.Start && g.End > h.End
		})
		x.within = make([]int, len(x.order))
		around := -1
		for k, i := range x.order {
			for around >= 0 && regions[x.order[around]].End <= regions[i].Start {
				around = x.within[around]
			}
			x.within[k] = around
			around = k
		}
	}
	k := sort.Search(len(x.order), func(k int) bool { return regions[x.order[k]].Start > at }) - 1
	for ; k >= 0; k = x.within[k] {
		if i := x.order[k]; at < regions[i].End {
			return i
		}
	}
	return -1
}

// AffectedMarkupOf is AffectedMarkup from r, a whole-document agent
// render of d (RenderAgent, with an equation converter), for a caller
// that already holds one: nothing is rendered again.
func AffectedMarkupOf(r *Rendered, d *model.Document, paraIDs []string) map[string]string {
	if len(paraIDs) == 0 {
		return map[string]string{}
	}
	return markupOf(r, paraIDs, blockIndex(r, d.ParaIDs().IDs), func(s string) string { return s })
}

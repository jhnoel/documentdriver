package ops

import (
	"errors"
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// SlideDelete is slide.delete: remove the slide from the slide list
// (p:sldIdLst), the custom shows (p:custShowLst) and the sections
// (p14:sectionLst), remove the presentation's relationships to it, and
// delete the slide part with every part only it reaches (its notes
// slide, comments, tags, charts, embeddings and media no other part
// uses), each with its relationships part. Parts the rest of the deck
// reaches (layouts, masters, the notes master, comment authors, shared
// media) stay. It refuses the only slide, a slide another part links to
// (a hyperlink or action on another slide, a zoom), and a slide the
// presentation part names from anything but its slide list and custom
// shows.
type SlideDelete struct {
	Slide string
}

// Name implements Op.
func (*SlideDelete) Name() string { return "slide.delete" }

// SlideReorder is slide.reorder: move the slide immediately before or
// after another slide in the slide list. When the deck has sections the
// slide also moves into the other slide's section, beside it; a section
// left empty stays. A move that leaves the slide order as it was
// changes nothing.
type SlideReorder struct {
	Slide, To string
	// Position is "before" or "after".
	Position string
}

// Name implements Op.
func (*SlideReorder) Name() string { return "slide.reorder" }

// refuse returns the operation_failed error of a slide operation at
// field, which the edit result reports at that field of the operation.
func refuse(field, hint, format string, args ...any) error {
	e := cli.Errorf(cli.CodeOperationFailed, field, format, args...)
	e.Hint = hint
	return e
}

// slideAt resolves a slide address of field: not_found at the field
// when the deck's slide list has no such slide (or an earlier operation
// deleted it).
func (t *Tx) slideAt(field, slide string) (string, error) {
	part, err := t.slidePart(slide)
	if errors.Is(err, edit.ErrBadAddress) {
		e := cli.Errorf(cli.CodeNotFound, field, "%s", strings.TrimPrefix(err.Error(), "edit: "))
		e.Hint = "slides are as `" + cli.Spell("pptx", "read") + "` lists them, such as slide3"
		e.Cause = err
		return "", e
	}
	return part, err
}

// sldEntry is one p:sldId of the slide list whose relationship resolves
// to a slide part of the package.
type sldEntry struct {
	el   *tree.Node
	part string
	id   string // p:sldId@id, which sections refer to
}

// slideEntries returns the p:sldId elements of the presentation root's
// p:sldIdLst whose relationship resolves to a part the package has, in
// order, with the part each names.
func (t *Tx) slideEntries(root *tree.Node, prels *opc.Rels) []sldEntry {
	var out []sldEntry
	lst := derive.Child(root, derive.PML, "sldIdLst")
	if lst == nil {
		return nil
	}
	for e := range lst.ElementsSeq() {
		if !derive.Is(e, derive.PML, "sldId") {
			continue
		}
		rid, ok := derive.AttrNS(e, derive.REL, "id")
		if !ok {
			continue
		}
		r, ok := prels.Get(rid)
		if !ok || r.External() {
			continue
		}
		part, err := prels.TargetPart(r)
		if err != nil || !t.pkg.Has(part) {
			continue
		}
		id, _ := e.Attr("id")
		out = append(out, sldEntry{el: e, part: part, id: id})
	}
	return out
}

// entryOf returns the one slide list entry of part, or an
// operation_failed at field when the list names the slide more than
// once.
func entryOf(entries []sldEntry, part, field string) (sldEntry, error) {
	var found []sldEntry
	for _, e := range entries {
		if opc.PartKey(e.part) == opc.PartKey(part) {
			found = append(found, e)
		}
	}
	switch len(found) {
	case 1:
		return found[0], nil
	case 0:
		return sldEntry{}, fmt.Errorf("%s is not in the slide list", part)
	}
	return sldEntry{}, refuse(field, "", "the slide list names %s %d times; the tool does not choose one", edit.SlideName(part), len(found))
}

// sectionSlides returns the p14:sldId elements of the presentation's
// sections (p14:sectionLst/p14:section/p14:sldIdLst) that name slide id,
// and whether the presentation has sections at all.
func sectionSlides(root *tree.Node, id string) ([]*tree.Node, bool) {
	var out []*tree.Node
	has := false
	root.Walk(func(n *tree.Node) bool {
		if n.Kind() != tree.ElementNode {
			return false
		}
		if derive.Is(n, derive.P14, "sectionLst") {
			has = true
		}
		if derive.Is(n, derive.P14, "sldId") && derive.Is(n.Parent(), derive.P14, "sldIdLst") {
			if v, _ := n.Attr("id"); v == id {
				out = append(out, n)
			}
			return false
		}
		return true
	})
	return out, has
}

// apply deletes the slide and what only it reaches.
func (o *SlideDelete) apply(t *Tx) error {
	part, err := t.slideAt("at", o.Slide)
	if err != nil {
		return err
	}
	name := edit.SlideName(part)
	slides, err := t.ws.Slides()
	if err != nil {
		return err
	}
	if len(slides) < 2 {
		return refuse("at", "add a slide before deleting this one", "%s is the only slide; a presentation keeps at least one", name)
	}
	if _, err := t.pkg.Rels(part); err != nil {
		return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "at", Message: "the slide's relationships cannot be read, so what only it holds cannot be found", Detail: err.Error(), Cause: err}
	}
	pres, err := t.ws.Presentation()
	if err != nil {
		return err
	}
	prels, err := t.pkg.Rels(pres)
	if err != nil {
		return err
	}
	key := opc.PartKey(part)
	owned, in, err := t.heldBy(part, pres)
	if err != nil {
		return err
	}
	stale, folded, err := t.unusedLinks(name, in)
	if err != nil {
		return err
	}
	rids := map[string]bool{}
	for _, r := range prels.All() {
		if r.External() {
			continue
		}
		if tp, err := prels.TargetPart(r); err == nil && opc.PartKey(tp) == key {
			rids[r.ID] = true
		}
	}
	h, err := t.ws.PresentationRegion()
	if err != nil {
		return err
	}
	gone, ids, err := namesOf(h.Elem(0), rids)
	if err != nil {
		return refuse("at", "", "%s: %v", name, err)
	}
	for id := range ids {
		sec, _ := sectionSlides(h.Elem(0), id)
		gone = append(gone, sec...)
	}
	for _, e := range gone {
		if err := h.RemoveNode(e); err != nil {
			return err
		}
	}
	if len(rids) > 0 {
		t.ws.DeclarePart(prels.Name())
		for _, rid := range slices.Sorted(maps.Keys(rids)) {
			prels.Remove(rid)
		}
	}
	for _, src := range slices.Sorted(maps.Keys(folded)) {
		if err := t.unfold(src, folded[src]); err != nil {
			return err
		}
	}
	for _, l := range stale {
		rels, err := t.pkg.Rels(l.src)
		if err != nil {
			return err
		}
		t.ws.DeclarePart(rels.Name())
		rels.Remove(l.rid)
	}
	for _, p := range owned {
		if rp := opc.RelsName(p); t.pkg.Has(rp) {
			if err := t.dropPart(rp); err != nil {
				return err
			}
		}
		if err := t.dropPart(p); err != nil {
			return err
		}
	}
	t.ws.SlidesChanged()
	t.deletedSlides = append(t.deletedSlides, name)
	return nil
}

// relEdge is one internal relationship of the package: the keys of its
// source ("/" for the package) and target parts, the source's name and
// the relationship's id.
type relEdge struct{ src, target, name, rid string }

// heldBy returns the slide part and every part only it holds, sorted:
// the parts the slide reaches through internal relationships that no
// relationship from a part outside that set targets (the rule media
// release follows: a part goes only when nothing else in the package,
// reached or not, refers to it). It also returns the relationships to
// the slide from parts outside the set other than the presentation. A
// relationships part that cannot be read refuses the operation: what it
// refers to is unknown.
func (t *Tx) heldBy(part, pres string) ([]string, []inLink, error) {
	var edges []relEdge
	for _, n := range t.pkg.Names() {
		src, ok := relsSource(n)
		if !ok {
			continue
		}
		rels, err := t.pkg.Rels(src)
		if err != nil {
			return nil, nil, refuse("at", "", "%s cannot be read, so what refers to %s cannot be known: %v", n, edit.SlideName(part), err)
		}
		for _, r := range rels.All() {
			if r.External() {
				continue
			}
			if tp, err := rels.TargetPart(r); err == nil {
				edges = append(edges, relEdge{opc.PartKey(src), opc.PartKey(tp), src, r.ID})
			}
		}
	}
	key := opc.PartKey(part)
	mine, _ := t.pkg.Reach(part, nil, nil)
	owned := maps.Clone(mine)
	keepOwned(owned, edges, key)
	var in []inLink
	for _, e := range edges {
		if _, inside := owned[e.src]; e.target == key && !inside && e.src != opc.PartKey(pres) {
			in = append(in, inLink{e.name, e.rid})
		}
	}
	var out []string
	for _, k := range slices.Sorted(maps.Keys(owned)) {
		out = append(out, owned[k])
	}
	return out, in, nil
}

// keepOwned removes from owned every part that a part outside it targets,
// until none is left; key, the slide, always stays. Each edge is looked at
// at most twice, however long the chain of parts.
func keepOwned(owned map[string]string, edges []relEdge, key string) {
	from := map[string][]string{} // the targets of each owned part
	var gone []string             // parts targeted from outside owned
	for _, e := range edges {
		if e.target == key {
			continue
		}
		if _, in := owned[e.src]; in {
			from[e.src] = append(from[e.src], e.target)
		} else {
			gone = append(gone, e.target)
		}
	}
	for len(gone) > 0 {
		t := gone[len(gone)-1]
		gone = gone[:len(gone)-1]
		if _, held := owned[t]; held {
			delete(owned, t)
			gone = append(gone, from[t]...)
		}
	}
}

// inLink is a relationship rid of part src to the slide being deleted.
type inLink struct{ src, rid string }

// unusedLinks returns the relationships to the slide that nothing in
// their part refers to any more (left by an object.delete of the shape
// whose action used it), which slide.delete removes with the slide. A
// relationship an attribute still uses is a link (a hyperlink or action
// that jumps to the slide, a zoom): it refuses the operation, as does a
// part that cannot be read to tell. One used only by the entry of a slide
// folded in outline view (foldedSlide) is no link: it is among those
// returned, and its id is in folded under its part, so that the entry
// goes with it.
func (t *Tx) unusedLinks(name string, in []inLink) (stale []inLink, folded map[string]map[string]bool, err error) {
	folded = map[string]map[string]bool{}
	folds := map[string]map[string]bool{} // the ids foldedSlide entries use, by part
	var links []string
	used := map[string]map[string]bool{}
	for _, l := range in {
		u, ok := used[l.src]
		if !ok {
			u = map[string]bool{}
			f := map[string]bool{}
			folds[l.src] = f
			if pt, err := t.pkg.Part(l.src); err == nil {
				if doc, err := pt.Tree(); err == nil {
					doc.Root().Walk(func(n *tree.Node) bool {
						for _, a := range n.Attrs() {
							if isRelAttr(n, a) {
								if foldedSlide(n) {
									f[a.Value] = true
								} else {
									u[a.Value] = true
								}
							}
						}
						return true
					})
				} else {
					u = nil
				}
			} else {
				u = nil
			}
			used[l.src] = u
		}
		if u != nil && !u[l.rid] {
			stale = append(stale, l)
			if folds[l.src][l.rid] {
				if folded[l.src] == nil {
					folded[l.src] = map[string]bool{}
				}
				folded[l.src][l.rid] = true
			}
			continue
		}
		links = append(links, fmt.Sprintf("%s (relationship %s)", linkSource(l.src), l.rid))
	}
	if len(links) > 0 {
		return nil, nil, refuse("at", "remove the links and actions that jump to it first, or delete the objects that hold them", "%s is the target of %s; deleting it would leave a link to a part that is gone", name, strings.Join(links, ", "))
	}
	return stale, folded, nil
}

// foldedSlide reports whether n is the entry of a slide folded to its
// title in outline view (p:sld in the p:sldLst of p:outlineViewPr in the
// view properties part): how the editor last showed the slide, not a link
// to it.
func foldedSlide(n *tree.Node) bool {
	if !derive.Is(n, derive.PML, "sld") {
		return false
	}
	p := n.Parent()
	return derive.Is(p, derive.PML, "sldLst") && derive.Is(p.Parent(), derive.PML, "outlineViewPr")
}

// unfold removes from part src the foldedSlide entries that name one of
// the relationships rids; the list stays, empty or not.
func (t *Tx) unfold(src string, rids map[string]bool) error {
	h, err := t.ws.PartRegion(src)
	if err != nil {
		return err
	}
	var gone []*tree.Node
	h.Elem(0).Walk(func(n *tree.Node) bool {
		if n.Kind() != tree.ElementNode {
			return false
		}
		if foldedSlide(n) && slices.ContainsFunc(n.Attrs(), func(a tree.Attribute) bool { return rids[a.Value] && isRelAttr(n, a) }) {
			gone = append(gone, n)
		}
		return true
	})
	for _, n := range gone {
		if err := h.RemoveNode(n); err != nil {
			return err
		}
	}
	return nil
}

// isRelAttr reports whether attribute a of element n is in the
// relationships namespace (r:id, r:embed, r:link), whose value names a
// relationship of the part.
func isRelAttr(n *tree.Node, a tree.Attribute) bool {
	prefix, local, ok := strings.Cut(a.Name, ":")
	if !ok || prefix == "xmlns" {
		return false
	}
	v, ok := derive.AttrNS(n, derive.REL, local)
	return ok && v == a.Value
}

// linkSource names the part a link comes from: a slide by its address,
// anything else by its part name.
func linkSource(part string) string {
	if strings.HasPrefix(opc.PartKey(part), "/ppt/slides/") {
		return edit.SlideName(part)
	}
	return part
}

// namesOf returns the elements of the presentation part that name the
// slide through one of the relationship ids rids (its p:sldId entries
// and the p:sld entries of custom shows), and the p:sldId@id of each
// slide list entry. Any other element holding one of the ids is an
// error: the tool does not know what removing the slide would do to it.
func namesOf(root *tree.Node, rids map[string]bool) ([]*tree.Node, map[string]bool, error) {
	var out []*tree.Node
	ids := map[string]bool{}
	var other []string
	root.Walk(func(n *tree.Node) bool {
		if n.Kind() != tree.ElementNode {
			return false
		}
		for _, a := range n.Attrs() {
			if !rids[a.Value] || !isRelAttr(n, a) {
				continue
			}
			switch p := n.Parent(); {
			case derive.Is(n, derive.PML, "sldId") && derive.Is(p, derive.PML, "sldIdLst"):
				out = append(out, n)
				if id, ok := n.Attr("id"); ok {
					ids[id] = true
				}
			case derive.Is(n, derive.PML, "sld") && derive.Is(p, derive.PML, "sldLst") && derive.Is(p.Parent(), derive.PML, "custShow"):
				out = append(out, n)
			default:
				other = append(other, n.Name())
			}
		}
		return true
	})
	if len(other) > 0 {
		return nil, nil, fmt.Errorf("the presentation part also names it from %s, which the tool does not edit", strings.Join(other, ", "))
	}
	return out, ids, nil
}

// apply moves the slide beside the other one, in the slide list and,
// when the deck has sections, into the other slide's section.
func (o *SlideReorder) apply(t *Tx) error {
	part, err := t.slideAt("at", o.Slide)
	if err != nil {
		return err
	}
	to, err := t.slideAt("to", o.To)
	if err != nil {
		return err
	}
	if opc.PartKey(part) == opc.PartKey(to) {
		return refuse("to", "", "a slide cannot be placed relative to itself")
	}
	slides, err := t.ws.Slides()
	if err != nil {
		return err
	}
	order := moved(slides, part, to, o.Position)
	if slices.Equal(order, slides) {
		return nil
	}
	pres, err := t.ws.Presentation()
	if err != nil {
		return err
	}
	prels, err := t.pkg.Rels(pres)
	if err != nil {
		return err
	}
	h, err := t.ws.PresentationRegion()
	if err != nil {
		return err
	}
	root := h.Elem(0)
	entries := t.slideEntries(root, prels)
	x, err := entryOf(entries, part, "at")
	if err != nil {
		return err
	}
	y, err := entryOf(entries, to, "to")
	if err != nil {
		return err
	}
	if err := reslot(h, x.el, y.el, o.Position); err != nil {
		return err
	}
	xs, has := sectionSlides(root, x.id)
	if has {
		ys, _ := sectionSlides(root, y.id)
		for _, c := range []struct {
			field, slide string
			n            int
		}{{"at", part, len(xs)}, {"to", to, len(ys)}} {
			if c.n != 1 {
				return refuse(c.field, "", "the sections (p14:sectionLst) list %s %d times, not once; the tool does not choose its section", edit.SlideName(c.slide), c.n)
			}
		}
		if err := reslot(h, xs[0], ys[0], o.Position); err != nil {
			return err
		}
	}
	t.ws.SlidesChanged()
	// Every slide whose index the move changes: the moved one and those
	// between its old and new place.
	for i, s := range order {
		if opc.PartKey(s) != opc.PartKey(slides[i]) {
			t.movedSlides = append(t.movedSlides, edit.SlideName(s))
		}
	}
	return nil
}

// reslot moves n immediately before or after ref. When both are entries
// of one list, the whitespace between the entries stays where it is:
// each entry whose place changes is replaced, in its place, by a copy
// of the one that goes there (an entry is one empty element, p:sldId or
// p14:sldId, so the copy is its bytes), and moves that end where they
// started leave the list's bytes as they were. Entries of two lists (a
// slide joining another section) move as put moves them. An entry placed
// beside itself (two slides of one id, listed once) stays where it is.
func reslot(h *core.Handle, n, ref *tree.Node, position string) error {
	if n == ref {
		return nil
	}
	list := n.Parent()
	if list == nil || list != ref.Parent() {
		return put(h, n, ref, position)
	}
	var cur, want []*tree.Node
	for e := range list.ElementsSeq() {
		cur = append(cur, e)
		switch {
		case e == n:
		case e != ref:
			want = append(want, e)
		case position == "before":
			want = append(want, n, e)
		default:
			want = append(want, e, n)
		}
	}
	// Copy every entry that changes place while all are in the list
	// (their namespaces in scope), then put each copy in its place.
	cp := make([]*tree.Node, len(cur))
	for i, e := range cur {
		if want[i] == e {
			continue
		}
		c, err := h.Workspace().Copy(want[i])
		if err != nil {
			return err
		}
		cp[i] = c
	}
	for i, c := range cp {
		if c == nil {
			continue
		}
		if err := h.ReplaceWith(cur[i], c); err != nil {
			return err
		}
	}
	return nil
}

// put moves n immediately before or after ref through the region h.
func put(h *core.Handle, n, ref *tree.Node, position string) error {
	if position == "before" {
		return h.PutBefore(n, ref)
	}
	return h.PutAfter(n, ref)
}

// moved returns the slide order with part moved immediately before or
// after to.
func moved(slides []string, part, to, position string) []string {
	var out []string
	for _, s := range slides {
		if opc.PartKey(s) != opc.PartKey(part) {
			out = append(out, s)
		}
	}
	for i, s := range out {
		if opc.PartKey(s) == opc.PartKey(to) {
			if position == "after" {
				i++
			}
			return slices.Insert(out, i, part)
		}
	}
	return slides
}

// DeletedSlides returns the addresses (slide3) of the slides the plan
// deleted so far, in the order deleted.
func (t *Tx) DeletedSlides() []string { return slices.Clone(t.deletedSlides) }

// MovedSlides returns the addresses of the slides whose index a
// slide.reorder changed so far (the moved slide and those it passed),
// each once, in the order first changed.
func (t *Tx) MovedSlides() []string {
	var out []string
	for _, s := range t.movedSlides {
		if !slices.Contains(out, s) {
			out = append(out, s)
		}
	}
	return out
}

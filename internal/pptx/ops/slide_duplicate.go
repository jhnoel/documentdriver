package ops

import (
	"fmt"
	"maps"
	"path"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// SlideDuplicate is slide.duplicate: copy the slide to a new slide part
// (slideN, N one more than any slide part name in use or deleted by the
// plan) placed right after it in the slide list and its section, or,
// with To, immediately before or after To and in To's section. The copy
// shares what other parts also use (the layout, the notes master, the
// comment authors, other slides) and the media (pictures, audio, video),
// as object.duplicate shares pictures; every other part only the slide
// holds (its notes slide, comments, tags, charts with their workbooks,
// embedded objects, diagrams, controls) is copied under a new name, so
// that no two slides share it. Relationship ids and object ids are kept;
// every a16:creationId and p14:creationId gets a new value from the
// transaction's ids.Source. A relationship of the copied notes slide (or
// any copied part but the slide) to the source slide that no attribute
// uses (the notes slide's own back-reference) points at the copy; links
// and actions that jump to a slide, the source included, keep their
// target. Copied comments are renumbered after their author's lastIdx (or
// the highest index the author uses in the deck, when that is larger),
// which is raised. Custom shows do not list the copy.
type SlideDuplicate struct {
	Slide string
	// To is the slide to place the copy beside ("" for right after
	// Slide); Position is "before" or "after" it.
	To, Position string
	// Alias is the slide alias the copy is bound to ("" for none).
	Alias string
}

// Name implements Op.
func (*SlideDuplicate) Name() string { return "slide.duplicate" }

// minSlideID and maxSlideID bound p:sldId@id: ST_SlideId.
const (
	minSlideID = 256
	maxSlideID = 2147483647
)

// maxCommentIdx bounds p:cm@idx and p:cmAuthor@lastIdx: ST_Index is an
// xsd:unsignedInt.
const maxCommentIdx = 4294967295

// sharedRels are the relationship types whose targets a copy shares
// even when only the slide holds them: media (as object.duplicate shares
// pictures), slides a link jumps to, and custom XML data.
var sharedRels = []string{ctypes.RelImage, ctypes.RelMedia, ctypes.RelAudio, ctypes.RelVideo,
	ctypes.RelHdphoto, ctypes.RelModel3d, ctypes.RelHyperlink, ctypes.RelSlide, ctypes.RelCustomXml}

// apply copies the slide and places the copy.
func (o *SlideDuplicate) apply(t *Tx) error {
	part, err := t.slideAt("at", o.Slide)
	if err != nil {
		return err
	}
	anchor, field, position := part, "at", "after"
	if o.To != "" {
		if anchor, err = t.slideAt("to", o.To); err != nil {
			return err
		}
		field, position = "to", o.Position
	}
	if _, err := t.pkg.Rels(part); err != nil {
		return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "at", Message: "the slide's relationships cannot be read, so what it holds cannot be copied", Detail: cli.Explain(err), Cause: err}
	}
	if pt, err := t.pkg.Part(part); err != nil {
		return err
	} else if _, err := pt.Tree(); err != nil {
		return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "at", Message: "the slide part is not well formed, so it cannot be copied", Detail: cli.Explain(err), Cause: err}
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
	src, err := entryOf(entries, part, "at")
	if err != nil {
		return err
	}
	at, err := entryOf(entries, anchor, field)
	if err != nil {
		return err
	}
	secs, hasSections := sectionSlides(root, at.id)
	if hasSections && len(secs) != 1 {
		return refuse(field, "", "the sections (p14:sectionLst) list %s %d times, not once; the tool does not choose the copy's section", edit.SlideName(anchor), len(secs))
	}
	id, err := nextSlideID(root, "at")
	if err != nil {
		return err
	}
	srcRel, ok := prels.Get(relAttr(src.el))
	if !ok {
		return fmt.Errorf("the slide list entry of %s has no relationship", edit.SlideName(part))
	}
	owned, _, err := t.heldBy(part, pres)
	if err != nil {
		return err
	}
	copies, err := t.copySet(part, owned)
	if err != nil {
		return err
	}
	names, err := t.newNames(copies)
	if err != nil {
		return err
	}
	c := &slideCopy{t: t, slide: part, names: names, guids: map[string]string{}, creation: map[string]string{}}
	if err := c.authors(copies, prels); err != nil {
		return err
	}
	for _, p := range copies {
		if err := c.copyPart(p); err != nil {
			return err
		}
	}
	if err := c.raiseLastIdx(); err != nil {
		return err
	}
	copied := names[opc.PartKey(part)]
	t.ws.DeclarePart(prels.Name())
	rid, err := prels.Add(srcRel.Type, relTarget(pres, copied), false)
	if err != nil {
		return err
	}
	cw := h.Workspace()
	cp, err := cw.Copy(src.el)
	if err != nil {
		return err
	}
	set := []core.NodeAttr{{Node: cp, Name: "id", Value: id}, {Node: cp, Name: relAttrName(src.el), Value: rid}}
	if err := cw.Insert(pres, beside(at.el, position), cp, set); err != nil {
		return err
	}
	if hasSections {
		sc, err := cw.Copy(secs[0])
		if err != nil {
			return err
		}
		if err := cw.Insert(pres, beside(secs[0], position), sc, []core.NodeAttr{{Node: sc, Name: "id", Value: id}}); err != nil {
			return err
		}
	}
	t.ws.SlidesChanged()
	t.createdSlides = append(t.createdSlides, edit.SlideName(copied))
	t.copyStalePictures(map[string]string{edit.SlideName(part): edit.SlideName(copied)})
	t.bindSlide(o.Alias, copied)
	return nil
}

// beside is the position immediately before or after e.
func beside(e *tree.Node, position string) core.Position {
	if position == "before" {
		return core.Before(e)
	}
	return core.JustAfter(e)
}

// relAttrName returns the qualified name of the r:id attribute of a
// slide list entry, in the prefix the presentation part uses.
func relAttrName(e *tree.Node) string {
	for _, a := range e.Attrs() {
		if _, local, _ := strings.Cut(a.Name, ":"); local == "id" && isRelAttr(e, a) {
			return a.Name
		}
	}
	return "r:id"
}

// relAttr returns the relationship id a slide list entry names.
func relAttr(e *tree.Node) string {
	v, _ := derive.AttrNS(e, derive.REL, "id")
	return v
}

// nextSlideID returns one more than the largest p:sldId@id of the slide
// list and of the ids the sections list (256 for none). When only the
// sections leave no id above theirs, it is the lowest one neither lists.
// It refuses at field when the slide list holds the largest ST_SlideId.
func nextSlideID(root *tree.Node, field string) (string, error) {
	highest, used := int64(minSlideID-1), map[int64]bool{}
	if lst := derive.Child(root, derive.PML, "sldIdLst"); lst != nil {
		for e := range lst.ElementsSeq() {
			if !derive.Is(e, derive.PML, "sldId") {
				continue
			}
			v, _ := e.Attr("id")
			if n, err := strconv.ParseInt(strings.TrimSpace(v), 10, 64); err == nil {
				highest, used[n] = max(highest, n), true
			}
		}
	}
	if highest >= maxSlideID {
		return "", refuse(field, "", "the slide list uses id %d; no slide id above it is left (the largest is %d)", highest, maxSlideID)
	}
	walkSectionIDs(root, func(id int64) { highest, used[id] = max(highest, id), true })
	next := highest + 1
	if next > maxSlideID {
		for next = minSlideID; used[next]; {
			next++
		}
	}
	return strconv.FormatInt(next, 10), nil
}

// walkSectionIDs calls visit with each slide id the presentation's
// sections list. An id a section lists for a slide that is
// gone is not free: a new slide with it would be in that section too. A
// value past ST_SlideId is no slide's id and does not count.
func walkSectionIDs(root *tree.Node, visit func(id int64)) {
	root.Walk(func(n *tree.Node) bool {
		if derive.Is(n, derive.P14, "sldId") && derive.Is(n.Parent(), derive.P14, "sldIdLst") {
			v, _ := n.Attr("id")
			if id, err := strconv.ParseInt(strings.TrimSpace(v), 10, 64); err == nil && id <= maxSlideID {
				visit(id)
			}
		}
		return n.Kind() == tree.ElementNode
	})
}

// copySet returns the parts the copy gets its own copy of, the slide
// first: the parts reached from the slide through internal
// relationships, among owned (the parts only the slide holds, heldBy),
// not through a relationship of a shared type (sharedRels), in the
// order first reached. A slide with modern comments is refused: their
// thread and slide markers are not renumbered.
func (t *Tx) copySet(slide string, owned []string) ([]string, error) {
	own := map[string]bool{}
	for _, p := range owned {
		own[opc.PartKey(p)] = true
	}
	out := []string{slide}
	seen := map[string]bool{opc.PartKey(slide): true}
	for i := 0; i < len(out); i++ {
		rels, err := t.pkg.Rels(out[i])
		if err != nil {
			return nil, err
		}
		for _, r := range rels.All() {
			if r.External() || slices.ContainsFunc(sharedRels, func(s string) bool { return ctypes.Is(r.Type, s) }) {
				continue
			}
			tp, err := rels.TargetPart(r)
			if err != nil || !t.pkg.Has(tp) {
				continue
			}
			k := opc.PartKey(tp)
			if !own[k] || seen[k] {
				continue
			}
			if ctypes.Is(r.Type, ctypes.RelComments) && !t.legacyComments(tp) {
				return nil, refuse("at", "", "%s has modern comments (%s); the tool does not copy them", edit.SlideName(slide), tp)
			}
			seen[k] = true
			out = append(out, tp)
		}
	}
	return out, nil
}

// legacyComments reports whether part is a PresentationML comments
// part (p:cmLst), by its content type.
func (t *Tx) legacyComments(part string) bool {
	pt, err := t.pkg.Part(part)
	if err != nil {
		return false
	}
	ct, err := pt.ContentType()
	return err == nil && ct == ctypes.CTPresentationmlComments
}

// newNames returns a new part name for each part to copy, by PartKey:
// the same folder and stem with the next free number (slide3.xml
// becomes slideN.xml, Microsoft_Excel_Worksheet.xlsx
// Microsoft_Excel_Worksheet1.xlsx), N one more than the largest in use
// by a part, by a relationship target (a dangling one must not come to
// point at a new part) or by a part the plan deleted, and no slide's file
// name in any folder (slideFiles).
func (t *Tx) newNames(parts []string) (map[string]string, error) {
	targets, err := t.relTargets()
	if err != nil {
		return nil, err
	}
	taken := map[string]bool{}
	highest := map[string]int{}
	note := func(name string) {
		taken[opc.PartKey(name)] = true
		k, n := numbered(name)
		highest[k] = max(highest[k], n)
	}
	for _, n := range t.pkg.Names() {
		note(n)
	}
	for _, n := range targets {
		note(n)
	}
	for _, n := range t.retired {
		note(n)
	}
	slides := t.slideFiles()
	out := map[string]string{}
	for _, p := range parts {
		dir, stem, ext := splitNumbered(p)
		k, _ := numbered(p)
		for {
			highest[k]++
			name := dir + stem + strconv.Itoa(highest[k]) + ext
			if !taken[opc.PartKey(name)] && !slides[ascii.Lower(path.Base(name))] {
				note(name)
				out[opc.PartKey(p)] = name
				break
			}
		}
	}
	return out, nil
}

// slideFiles returns the file names, lower case, of the presentation's
// slides and of the parts the plan deleted, whatever their folder: a
// slide's address is its file name alone, so no new slide takes one.
func (t *Tx) slideFiles() map[string]bool {
	out := map[string]bool{}
	if slides, err := t.ws.Slides(); err == nil {
		for _, s := range slides {
			out[ascii.Lower(path.Base(s))] = true
		}
	}
	for _, n := range t.retired {
		out[ascii.Lower(path.Base(n))] = true
	}
	return out
}

// splitNumbered splits a part name into its folder (with the slash),
// the stem of its file name before any trailing digits, and its
// extension (with the dot).
func splitNumbered(name string) (dir, stem, ext string) {
	dir, file := path.Split(name)
	ext = path.Ext(file)
	stem = strings.TrimSuffix(file, ext)
	return dir, strings.TrimRight(stem, "0123456789"), ext
}

// numbered returns the case-blind key of a part name's folder, stem and
// extension, and the number its file name carries before the extension
// (0 for none, or one too large to read).
func numbered(name string) (string, int) {
	dir, stem, ext := splitNumbered(name)
	_, file := path.Split(name)
	digits := strings.TrimSuffix(strings.TrimPrefix(file, stem), ext)
	n, err := strconv.Atoi(digits)
	if err != nil || n < 0 || n > 1<<30 {
		n = 0
	}
	return ascii.Lower(dir+stem) + "|" + ascii.Lower(ext), n
}

// slideCopy is one slide.duplicate's copying state: the new names, the
// new creation ids by original value, and the comment renumbering.
type slideCopy struct {
	t     *Tx
	slide string
	names map[string]string // new part name by PartKey of the original
	// guids and creation are the new a16:creationId and p14:creationId
	// values by original value, one per distinct original.
	guids, creation map[string]string
	// cmAuthors is the comment authors region, its p:cmAuthor elements
	// by id and the last index each uses, when comments are copied.
	cmAuthors *core.Handle
	authorEl  map[string]*tree.Node
	lastIdx   map[string]int
	raised    map[string]bool
}

// authors opens the comment authors part when the copy includes
// comments, reading each author's lastIdx, raised in memory to the highest
// index the author's comments use (commentIndexes). It refuses when the
// presentation has none, or an author has no readable lastIdx.
func (c *slideCopy) authors(copies []string, prels *opc.Rels) error {
	if !slices.ContainsFunc(copies, c.t.legacyComments) {
		return nil
	}
	name := ""
	for _, r := range prels.All() {
		if !r.External() && ctypes.Is(r.Type, ctypes.RelCommentAuthors) {
			if tp, err := prels.TargetPart(r); err == nil && c.t.pkg.Has(tp) {
				name = tp
				break
			}
		}
	}
	if name == "" {
		return refuse("at", "", "%s has comments, but the presentation has no comment authors part to number their copies by", edit.SlideName(c.slide))
	}
	h, err := c.t.ws.PartRegion(name)
	if err != nil {
		return refuse("at", "", "the comment authors part %s cannot be read: %v", name, err)
	}
	c.cmAuthors, c.authorEl, c.lastIdx, c.raised = h, map[string]*tree.Node{}, map[string]int{}, map[string]bool{}
	for e := range h.Elem(0).ElementsSeq() {
		if !derive.Is(e, derive.PML, "cmAuthor") {
			continue
		}
		id, _ := e.Attr("id")
		last, ok := e.Attr("lastIdx")
		n, err := strconv.Atoi(last)
		if !ok || err != nil || n < 0 {
			return refuse("at", "", "comment author %s has no readable lastIdx (%q) to number copied comments after", id, last)
		}
		c.authorEl[id], c.lastIdx[id] = e, min(max(n, c.t.commentIndexes()[id]), maxCommentIdx)
	}
	return nil
}

// commentIndexes returns the highest index (p:cm@idx) each author uses in
// the legacy comments of the deck, by authorId, read once per plan: a copy
// raises its authors' lastIdx past the indexes it gives. A comments part
// that cannot be read and an index that is no ST_Index are passed over.
func (t *Tx) commentIndexes() map[string]int {
	if t.commentIdx != nil {
		return t.commentIdx
	}
	t.commentIdx = map[string]int{}
	for _, name := range t.pkg.Names() {
		if !t.legacyComments(name) {
			continue
		}
		pt, err := t.pkg.Part(name)
		if err != nil {
			continue
		}
		data, err := pt.Text()
		if err != nil {
			continue
		}
		used := map[string]int{}
		_, err = rewriteAttrs(data, nil, func(space string, n *tree.Node) []attrValue {
			if n.Local() == "cm" && slices.Contains(derive.PML, space) {
				a, _ := n.Attr("authorId")
				v, _ := n.Attr("idx")
				if i, err := strconv.Atoi(strings.TrimSpace(v)); err == nil && i <= maxCommentIdx {
					used[a] = max(used[a], i)
				}
			}
			return nil
		})
		if err != nil {
			continue
		}
		for a, i := range used {
			t.commentIdx[a] = max(t.commentIdx[a], i)
		}
	}
	return t.commentIdx
}

// raiseLastIdx writes the lastIdx of every author whose comments were
// copied, refusing one past ST_Index.
func (c *slideCopy) raiseLastIdx() error {
	for _, id := range slices.Sorted(maps.Keys(c.raised)) {
		if c.lastIdx[id] > maxCommentIdx {
			return refuse("at", "", "comment author %s has no index left for the copied comments (the largest is %d)", id, maxCommentIdx)
		}
		if err := c.cmAuthors.SetNodeAttr(c.authorEl[id], "lastIdx", strconv.Itoa(c.lastIdx[id])); err != nil {
			return err
		}
	}
	return nil
}

// copyPart adds the copy of part src under its new name, its XML with
// new creation ids (and, for comments, new indexes), and the copy of
// its relationships with targets moved to the copies.
func (c *slideCopy) copyPart(src string) error {
	t := c.t
	pt, err := t.pkg.Part(src)
	if err != nil {
		return err
	}
	data, err := pt.Bytes()
	if err != nil {
		return err
	}
	ct, err := pt.ContentType()
	if err != nil {
		return err
	}
	used := map[string]bool{}
	if t.pkg.IsXML(src) {
		text, err := pt.Text()
		if err != nil {
			return err
		}
		out, err := c.rewrite(src, text, used)
		switch {
		case err == nil:
			data = []byte(out)
		case t.legacyComments(src) || opc.PartKey(src) == opc.PartKey(c.slide):
			return refuse("at", "", "%s cannot be read to copy it: %v", src, err)
		default:
			// A part the slide holds that is not well formed cannot be
			// copied: a second copy of the defect would be the tool's
			// (contract section 10), so the operation refuses.
			if _, terr := pt.Tree(); terr != nil {
				err = terr
			}
			return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "at", Message: "the slide holds a part that cannot be read, so it cannot be copied", Detail: cli.Explain(err), Cause: err}
		}
	}
	name := c.names[opc.PartKey(src)]
	t.ws.DeclarePart(opc.ContentTypesName)
	if _, err := t.pkg.AddPart(name, data, ct); err != nil {
		return err
	}
	t.ws.DeclarePart(name)
	rp := opc.RelsName(src)
	if !t.pkg.Has(rp) {
		return nil
	}
	return c.copyRels(src, name, used)
}

// copyRels adds the relationships part of the copy name of src: src's
// relationships with their ids, each internal one to a copied part
// retargeted to the copy, and one to the source slide from a part other
// than the slide that no attribute uses (used) to the copied slide.
func (c *slideCopy) copyRels(src, name string, used map[string]bool) error {
	t := c.t
	rels, err := t.pkg.Rels(src)
	if err != nil {
		return err
	}
	slideKey := opc.PartKey(c.slide)
	retarget := map[string]string{}
	for _, r := range rels.All() {
		if r.External() {
			continue
		}
		tp, err := rels.TargetPart(r)
		if err != nil {
			continue
		}
		k := opc.PartKey(tp)
		to := c.names[k]
		if k == slideKey && (opc.PartKey(src) == slideKey || used[r.ID]) {
			continue // a link to the source slide keeps jumping there
		}
		if to == "" {
			continue
		}
		v := relTarget(name, to)
		if strings.HasPrefix(r.Target, "/") {
			v = to
		}
		if i := strings.IndexAny(r.Target, "#?"); i >= 0 {
			v += r.Target[i:]
		}
		retarget[r.ID] = v
	}
	rpt, err := t.pkg.Part(rels.Name())
	if err != nil {
		return err
	}
	data, err := rpt.Text()
	if err != nil {
		return err
	}
	ct, err := rpt.ContentType()
	if err != nil {
		return err
	}
	out, err := rewriteAttrs(data, nil, func(_ string, n *tree.Node) []attrValue {
		if n.Local() != "Relationship" {
			return nil
		}
		id, _ := n.Attr("Id")
		if v, ok := retarget[id]; ok {
			return []attrValue{{"Target", v}}
		}
		return nil
	})
	if err != nil {
		return err
	}
	rn := opc.RelsName(name)
	if _, err := t.pkg.AddPart(rn, []byte(out), ct); err != nil {
		return err
	}
	t.ws.DeclarePart(rn)
	return nil
}

// rewrite returns the XML of a copied part with every a16:creationId
// and p14:creationId given a new value and, in a comments part, every
// comment renumbered after its author's lastIdx (replies' p15:parentCm
// following), recording in used every attribute value the part holds.
func (c *slideCopy) rewrite(src, data string, used map[string]bool) (string, error) {
	var renum map[string][]int
	var next map[string]int
	if c.t.legacyComments(src) && c.cmAuthors != nil {
		var err error
		if renum, err = c.renumber(src, data); err != nil {
			return "", err
		}
		next = map[string]int{}
	}
	// The k-th comment of an author with index idx is renumbered in
	// document order; a reply names its parent by author and old index.
	parent := map[string]int{}
	return rewriteAttrs(data, used, func(space string, n *tree.Node) []attrValue {
		switch {
		case n.Local() == "creationId" && slices.Contains(derive.A16, space):
			old, _ := n.Attr("id")
			g, ok := c.guids[old]
			if !ok {
				g = c.t.ids().GUID()
				c.guids[old] = g
			}
			return []attrValue{{"id", g}}
		case n.Local() == "creationId" && slices.Contains(derive.P14, space):
			old, _ := n.Attr("val")
			v, ok := c.creation[old]
			if !ok {
				v = creationValue(c.t.ids().GUID())
				c.creation[old] = v
			}
			return []attrValue{{"val", v}}
		case renum != nil && n.Local() == "cm" && slices.Contains(derive.PML, space):
			a, _ := n.Attr("authorId")
			old, _ := n.Attr("idx")
			k := next[a]
			next[a]++
			if k >= len(renum[a]) {
				return nil
			}
			if _, seen := parent[a+"\x00"+old]; !seen {
				parent[a+"\x00"+old] = renum[a][k]
			}
			return []attrValue{{"idx", strconv.Itoa(renum[a][k])}}
		case renum != nil && n.Local() == "parentCm" && slices.Contains(derive.P15, space):
			a, _ := n.Attr("authorId")
			old, _ := n.Attr("idx")
			if v, ok := parent[a+"\x00"+old]; ok {
				return []attrValue{{"idx", strconv.Itoa(v)}}
			}
		}
		return nil
	})
}

// renumber assigns each comment of a comments part, by author in
// document order, the next index after its author's last (lastIdx),
// raising it. It refuses a comment whose author the comment authors do not
// list.
func (c *slideCopy) renumber(src, data string) (map[string][]int, error) {
	out := map[string][]int{}
	var missing string
	_, err := rewriteAttrs(data, nil, func(space string, n *tree.Node) []attrValue {
		if n.Local() != "cm" || !slices.Contains(derive.PML, space) {
			return nil
		}
		a, _ := n.Attr("authorId")
		if _, ok := c.authorEl[a]; !ok {
			missing = a
			return nil
		}
		c.lastIdx[a]++
		c.raised[a] = true
		out[a] = append(out[a], c.lastIdx[a])
		return nil
	})
	if err != nil {
		return nil, err
	}
	if missing != "" {
		return nil, refuse("at", "", "a comment of %s names author %q, which the comment authors do not list", src, missing)
	}
	return out, nil
}

// creationValue turns a GUID into a p14:creationId value: an unsigned
// 32-bit number from its first eight hex digits, never 0.
func creationValue(guid string) string {
	n, err := strconv.ParseUint(strings.TrimPrefix(guid, "{")[:8], 16, 32)
	if err != nil || n == 0 {
		n = 1
	}
	return strconv.FormatUint(n, 10)
}

// attrValue is an attribute value to write on an element.
type attrValue struct{ name, value string }

// attrRewriter is the tree.Visitor of rewriteAttrs.
type attrRewriter struct {
	src   string
	ns    tree.NSStack
	used  map[string]bool
	pick  func(space string, n *tree.Node) []attrValue
	edits []xmlscan.Edit
}

// Start records the element's namespaces and attribute values, and the
// edits pick asks for on its existing attributes.
func (r *attrRewriter) Start(n *tree.Node) error {
	r.ns.Push(n)
	if r.used != nil {
		for _, v := range n.AttrsSeq() {
			r.used[v] = true
		}
	}
	for _, a := range r.pick(r.ns.Space(n), n) {
		start, end, ok := n.AttrSpan(a.name)
		if !ok {
			continue
		}
		r.edits = append(r.edits, xmlscan.Edit{Start: start, End: end, Text: xmlscan.EscapeAttr(a.value, r.src[start-1])})
	}
	return nil
}

// End drops the element's namespaces.
func (r *attrRewriter) End(*tree.Node) error {
	r.ns.Pop()
	return nil
}

// Leaf ignores text and other leaves.
func (*attrRewriter) Leaf(*tree.Node) error { return nil }

// rewriteAttrs scans the XML src and returns it with the values of the
// attributes pick names, per element (given the element's namespace),
// replaced; bytes outside them are copied. When used is not nil it
// receives every attribute value of the document.
func rewriteAttrs(src string, used map[string]bool, pick func(space string, n *tree.Node) []attrValue) (string, error) {
	r := &attrRewriter{src: src, used: used, pick: pick}
	if err := tree.ScanString(src, r); err != nil {
		return "", err
	}
	return xmlscan.Apply(src, r.edits)
}

// CreatedSlides returns the addresses of the slides slide.duplicate made
// so far, in the order made.
func (t *Tx) CreatedSlides() []string { return slices.Clone(t.createdSlides) }

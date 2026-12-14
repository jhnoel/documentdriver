package ops

import (
	"fmt"
	"path"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// SlideAdd is slide.add: a new slide part (slideN, numbered as
// slide.duplicate numbers its copy) made from the layout, holding the
// layout's placeholders as PowerPoint makes them for a new slide
// (derive.NewSlidePlaceholders): empty, with no transform, so that they
// take their position and formatting from the layout. It goes at the
// end of the slide list and of the last section, or, with To,
// immediately before or after To and in To's section.
type SlideAdd struct {
	// Layout is the layout's address as read lists it (slideLayout2) or
	// its part name.
	Layout string
	// To is the slide to place the new slide beside ("" for the end of
	// the deck); Position is "before" or "after" it.
	To, Position string
}

// Name implements Op.
func (*SlideAdd) Name() string { return "slide.add" }

// Extension URIs PowerPoint writes the creation ids under (the
// p14:creationId of a slide, the a16:creationId of an object), as in
// every PowerPoint 16 slide of the corpus.
const (
	extSlideCreationID  = "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"
	extObjectCreationID = "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}"
)

// layoutRef is a layout the presentation's masters list: its part, and
// the type of the master's relationship to it (transitional or strict).
type layoutRef struct{ part, relType string }

// layouts returns the layouts the masters of the presentation's
// p:sldMasterIdLst list in their p:sldLayoutIdLst, in order, each once.
// A master that cannot be read lists none, as read leaves it out.
func (t *Tx) layouts(root *tree.Node, prels *opc.Rels) []layoutRef {
	var out []layoutRef
	seen := map[string]bool{}
	for _, mid := range derive.ListRIDs(root, "sldMasterIdLst", "sldMasterId") {
		master, ok := t.relPart(prels, mid, ctypes.RelSlideMaster)
		if !ok {
			continue
		}
		mrels, err := t.pkg.Rels(master)
		if err != nil {
			continue
		}
		pt, err := t.pkg.Part(master)
		if err != nil {
			continue
		}
		doc, err := pt.Tree()
		if err != nil {
			continue
		}
		for _, lid := range derive.ListRIDs(doc.Root(), "sldLayoutIdLst", "sldLayoutId") {
			if layout, ok := t.relPart(mrels, lid, ctypes.RelSlideLayout); ok && !seen[opc.PartKey(layout)] {
				seen[opc.PartKey(layout)] = true
				r, _ := mrels.Get(lid)
				out = append(out, layoutRef{layout, r.Type})
			}
		}
	}
	return out
}

// relPart returns the part relationship rid of rels targets, when it is
// an internal relationship of type want to a part the package has.
func (t *Tx) relPart(rels *opc.Rels, rid, want string) (string, bool) {
	r, ok := rels.Get(rid)
	if !ok || r.External() || !ctypes.Is(r.Type, want) {
		return "", false
	}
	part, err := rels.TargetPart(r)
	if err != nil || !t.pkg.Has(part) {
		return "", false
	}
	return part, true
}

// layoutAt resolves the layout field: the listed layout whose part name
// is arg (with or without the leading slash), or whose address (the
// part's file name without .xml, as read lists it) or file name is. A
// name two listed layouts share refuses the operation.
func layoutAt(list []layoutRef, arg string) (layoutRef, error) {
	var found []layoutRef
	for _, l := range list {
		if strings.EqualFold(l.part, arg) || strings.EqualFold(l.part, "/"+arg) {
			return l, nil
		}
		if base := path.Base(l.part); strings.EqualFold(base, arg) || strings.EqualFold(strings.TrimSuffix(base, ".xml"), arg) {
			found = append(found, l)
		}
	}
	switch len(found) {
	case 0:
		e := cli.Errorf(cli.CodeNotFound, "layout", "the deck has no slide layout %q", arg)
		e.Hint = "layouts are as `pptx read` lists them, such as slideLayout2"
		return layoutRef{}, e
	case 1:
		return found[0], nil
	}
	return layoutRef{}, refuse("layout", "give the layout's part name", "%d layouts are named %s; the tool does not choose one", len(found), arg)
}

// apply makes the slide and places it.
func (o *SlideAdd) apply(t *Tx) error {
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
	lay, err := layoutAt(t.layouts(root, prels), o.Layout)
	if err != nil {
		return err
	}
	lt, err := t.pkg.Part(lay.part)
	if err != nil {
		return err
	}
	ldoc, err := lt.Tree()
	if err != nil {
		return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "layout", Message: "the layout is not well formed, so its placeholders cannot be read", Detail: err.Error(), Cause: err}
	}
	var anchor sldEntry
	var secs []*tree.Node
	_, hasSections := sectionSlides(root, "")
	if o.To != "" {
		to, err := t.slideAt("to", o.To)
		if err != nil {
			return err
		}
		if anchor, err = entryOf(t.slideEntries(root, prels), to, "to"); err != nil {
			return err
		}
		if secs, _ = sectionSlides(root, anchor.id); hasSections && len(secs) != 1 {
			return refuse("to", "", "the sections (p14:sectionLst) list %s %d times, not once; the tool does not choose the new slide's section", edit.SlideName(to), len(secs))
		}
	}
	lst := derive.Child(root, derive.PML, "sldIdLst")
	if lst == nil {
		// Where p:sldIdLst goes among the presentation's children is the
		// schema's (CT_Presentation), which the generated tables do not
		// hold yet; the tool does not write a child order of its own.
		return refuse("", "", "the presentation has no slide list (p:sldIdLst); slide.add does not create one yet")
	}
	id, err := nextSlideID(root, "layout")
	if err != nil {
		return err
	}
	name, err := t.newSlideName()
	if err != nil {
		return err
	}
	data, err := newSlideXML(ldoc.Root(), t.ids().GUID)
	if err != nil {
		return refuse("layout", "", "a slide cannot be made from %s: %v", lay.part, err)
	}
	t.ws.DeclarePart(opc.ContentTypesName)
	if _, err := t.pkg.AddPart(name, data, ctypes.CTApplicationVndOpenxmlformatsOfficedocumentPresentationmlSlideXml); err != nil {
		return err
	}
	t.ws.DeclarePart(name)
	srels, err := t.pkg.Rels(name)
	if err != nil {
		return err
	}
	t.ws.DeclarePart(srels.Name())
	if _, err := srels.Add(lay.relType, relTarget(name, lay.part), false); err != nil {
		return err
	}
	slideRel, ok := ctypes.Rebase(lay.relType, ctypes.RelSlide)
	if !ok {
		return fmt.Errorf("edit: layout relationship type %q has no vocabulary", lay.relType)
	}
	t.ws.DeclarePart(prels.Name())
	rid, err := prels.Add(slideRel, relTarget(pres, name), false)
	if err != nil {
		return err
	}
	cw := h.Workspace()
	if o.To != "" {
		if err := insertEntry(cw, pres, beside(anchor.el, o.Position), id, rid); err != nil {
			return err
		}
	} else {
		if err := insertEntry(cw, pres, core.Into(lst), id, rid); err != nil {
			return err
		}
	}
	if hasSections {
		if err := o.section(cw, pres, root, secs, id); err != nil {
			return err
		}
	}
	t.ws.SlidesChanged()
	t.createdSlides = append(t.createdSlides, edit.SlideName(name))
	return nil
}

// section lists the new slide id in its section: beside To's entry
// (secs, the one entry the sections have for To), or at the end of the
// last section.
func (o *SlideAdd) section(cw *core.Workspace, pres string, root *tree.Node, secs []*tree.Node, id string) error {
	if o.To != "" {
		return insertSectionEntry(cw, pres, beside(secs[0], o.Position), id)
	}
	var last *tree.Node
	root.Walk(func(n *tree.Node) bool {
		if n.Kind() != tree.ElementNode {
			return false
		}
		if derive.Is(n, derive.P14, "section") && derive.Is(n.Parent(), derive.P14, "sectionLst") {
			last = n
			return false
		}
		return true
	})
	if last == nil {
		return nil // an empty section list: the slide has no section to join
	}
	lst := derive.Child(last, derive.P14, "sldIdLst")
	if lst == nil {
		return refuse("layout", "", "the last section of the deck has no slide list (p14:sldIdLst) to put the new slide in")
	}
	return insertSectionEntry(cw, pres, core.Into(lst), id)
}

// insertEntry inserts a new slide list entry, p:sldId with the slide id
// and relationship id, at p, in the prefixes in scope there.
func insertEntry(cw *core.Workspace, pres string, p core.Position, id, rid string) error {
	c := p.Container()
	pfx, _ := c.LookupNamespace(c.Space())
	rel, decl := relPrefix(c)
	frag := "<" + qname(pfx, "sldId") + decl + ` id="` + id + `" ` + rel + `:id="` + xmlscan.EscapeAttr(rid, '"') + `"/>`
	n, err := parseOne(cw, c, frag)
	if err != nil {
		return err
	}
	return cw.Insert(pres, p, n, nil)
}

// insertSectionEntry inserts a new p14:sldId with the slide id at p, in
// a section's slide list.
func insertSectionEntry(cw *core.Workspace, pres string, p core.Position, id string) error {
	c := p.Container()
	pfx, _ := c.LookupNamespace(c.Space())
	n, err := parseOne(cw, c, "<"+qname(pfx, "sldId")+` id="`+id+`"/>`)
	if err != nil {
		return err
	}
	return cw.Insert(pres, p, n, nil)
}

// parseOne parses frag, one element, as content of c.
func parseOne(cw *core.Workspace, c *tree.Node, frag string) (*tree.Node, error) {
	nodes, err := cw.Parse(c, []byte(frag), nil)
	if err != nil {
		return nil, err
	}
	if len(nodes) != 1 {
		return nil, fmt.Errorf("edit: %d nodes for one slide list entry", len(nodes))
	}
	return nodes[0], nil
}

// relPrefix returns the prefix the relationships namespace has in scope
// at c, or "r" with the declaration to add when it has none.
func relPrefix(c *tree.Node) (string, string) {
	for _, u := range derive.REL {
		if p, ok := c.LookupNamespace(u); ok && p != "" {
			return p, ""
		}
	}
	return "r", ` xmlns:r="` + derive.REL[0] + `"`
}

// qname is local with prefix pfx ("" for the default namespace).
func qname(pfx, local string) string {
	if pfx == "" {
		return local
	}
	return pfx + ":" + local
}

// newSlideName returns the part name of a new slide: slideN.xml in the
// folder of the deck's first slide (/ppt/slides/ for a deck without
// one), N one more than any slide part name in use, targeted or deleted
// by the plan (Tx.newNames).
func (t *Tx) newSlideName() (string, error) {
	dir := "/ppt/slides/"
	if slides, err := t.ws.Slides(); err == nil && len(slides) > 0 {
		dir = path.Dir(slides[0]) + "/"
	}
	template := dir + "slide.xml"
	names, err := t.newNames([]string{template})
	if err != nil {
		return "", err
	}
	return names[opc.PartKey(template)], nil
}

// newSlideXML returns the bytes of a new slide made from the layout (a
// p:sldLayout root), as PowerPoint writes one (derive.NewSlidePlaceholders
// cites the corpus): an empty group shape tree holding the layout's
// placeholders, ids from 2, each with an empty p:spPr, its p:ph's type,
// orient, sz and idx, an a16:creationId and, where it takes text, an
// empty text body; the slide's p14:creationId; and the master's colour
// map. The namespaces are those the layout uses (transitional or
// strict). guid supplies the creation ids.
func newSlideXML(layout *tree.Node, guid func() string) ([]byte, error) {
	ns := func(fam []string) string {
		for _, u := range fam {
			if _, ok := layout.LookupNamespace(u); ok {
				return u
			}
		}
		return fam[0]
	}
	var b strings.Builder
	b.WriteString("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n")
	b.WriteString(`<p:sld xmlns:a="` + ns(derive.DML) + `" xmlns:r="` + ns(derive.REL) + `" xmlns:p="` + ns(derive.PML) + `">`)
	b.WriteString(`<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>`)
	b.WriteString(`<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>`)
	for k, sp := range derive.NewSlidePlaceholders(layout) {
		id := k + 2
		cnv := derive.Path(sp, derive.PML, "nvSpPr", "cNvPr")
		lname, _ := cnv.Attr("name")
		ph := derive.Path(sp, derive.PML, "nvSpPr", "nvPr", "ph")
		b.WriteString(`<p:sp><p:nvSpPr><p:cNvPr id="` + strconv.Itoa(id) + `" name="` + xmlscan.EscapeAttr(placeholderName(lname, id), '"') + `">`)
		b.WriteString(`<a:extLst><a:ext uri="` + extObjectCreationID + `"><a16:creationId xmlns:a16="` + derive.A16[0] + `" id="` + guid() + `"/></a:ext></a:extLst></p:cNvPr>`)
		b.WriteString(`<p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph`)
		for _, a := range []string{"type", "orient", "sz", "idx"} {
			if v, ok := ph.Attr(a); ok {
				b.WriteString(" " + a + `="` + xmlscan.EscapeAttr(v, '"') + `"`)
			}
		}
		b.WriteString(`/></p:nvPr></p:nvSpPr><p:spPr/>`)
		if t, _ := ph.Attr("type"); derive.PlaceholderHasText(t) {
			b.WriteString(`<p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>`)
		}
		b.WriteString(`</p:sp>`)
	}
	b.WriteString(`</p:spTree><p:extLst><p:ext uri="` + extSlideCreationID + `"><p14:creationId xmlns:p14="` + derive.P14[0] + `" val="` + creationValue(guid()) + `"/></p:ext></p:extLst></p:cSld>`)
	b.WriteString(`<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>`)
	if _, err := tree.ParseString(b.String()); err != nil {
		return nil, err
	}
	return []byte(b.String()), nil
}

// placeholderName is the name PowerPoint gives a new slide's
// placeholder with id id copied from the layout's placeholder named
// name: the name without the number after it, then id - 1 ("Title 1"
// for id 2). An empty name stays empty.
func placeholderName(name string, id int) string {
	stem := strings.TrimSpace(strings.TrimRight(name, "0123456789"))
	if stem == "" {
		return ""
	}
	return stem + " " + strconv.Itoa(id-1)
}

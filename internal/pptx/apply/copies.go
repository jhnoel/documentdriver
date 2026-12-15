package apply

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops"
)

// copySources maps the output address of every object the plan made as
// a copy (object.duplicate, a group's copy, every object of a slide
// slide.duplicate made) to the address in the input of the object it
// was copied from, through copies of copies, and lists the objects it
// made fresh.
type copySources struct {
	// objects maps each object the plan created on a slide still in
	// the deck to its source on the same slide, or to "" when it was
	// made fresh (ops.Tx.ObjectCopies).
	objects map[string]string
	// slides maps a copied slide (lower case) to the input slide it was
	// copied from.
	slides map[string]string
}

// created returns the output address of every object the plan created
// on a slide still in the deck, fresh or as a copy (the keys of
// objects): plan.MarkNew marks every hazard on them new. Objects of a
// slide the plan made whole need no entry: the input has no hazards
// there to match.
func (c copySources) created() map[string]bool {
	out := make(map[string]bool, len(c.objects))
	for addr := range c.objects {
		out[addr] = true
	}
	return out
}

// copiesOf reads the plan's copies from tx: the objects it made as
// copies on each of slides (the slides that are still in the deck) and
// the slides slide.duplicate made, each resolved to its source in the
// input deck in.
func copiesOf(in string, tx *ops.Tx, slides []string) (copySources, error) {
	var c copySources
	for _, s := range slides {
		m, err := tx.ObjectCopies(s)
		if err != nil {
			return c, err
		}
		for k, v := range m {
			if c.objects == nil {
				c.objects = map[string]string{}
			}
			c.objects[k] = v
		}
	}
	sc, err := tx.SlideCopies()
	if err != nil || len(sc) == 0 {
		return c, err
	}
	p, err := opc.Open(in)
	if err != nil {
		return c, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return c, err
	}
	rels, err := p.Rels(d.PresPart)
	if err != nil {
		return c, err
	}
	byID := inputSlideIDs(d, rels)
	for _, s := range sc {
		part, ok := byID[s.SourceID]
		if !ok {
			continue
		}
		if c.slides == nil {
			c.slides = map[string]string{}
		}
		c.slides[ascii.Lower(s.Slide)] = model.ShortName(part)
	}
	return c, nil
}

// inputSlideIDs maps each p:sldId@id of deck d's slide list to the
// slide part its entry names through rels, the presentation part's
// relationships. An id more than one entry holds, or whose entry names
// no part, is left out: its slide cannot be derived.
func inputSlideIDs(d *model.Deck, rels *opc.Rels) map[string]string {
	out := map[string]string{}
	dup := map[string]bool{}
	lst := derive.Child(d.Pres.Root(), derive.PML, "sldIdLst")
	if lst == nil {
		return out
	}
	for e := range lst.ElementsSeq() {
		id, ok := e.Attr("id")
		if !ok || !derive.Is(e, derive.PML, "sldId") {
			continue
		}
		if _, seen := out[id]; seen || dup[id] {
			dup[id] = true
			delete(out, id)
			continue
		}
		rid, ok := derive.AttrNS(e, derive.REL, "id")
		if !ok {
			continue
		}
		r, ok := rels.Get(rid)
		if !ok || r.External() {
			continue
		}
		if part, err := rels.TargetPart(r); err == nil {
			out[id] = part
		}
	}
	return out
}

// source returns the input address of the object at output address
// addr (slide3/s1001) when the plan made it as a copy, and false when
// it did not or the source cannot be derived. It follows copies of
// copies across both kinds: an object copied on a slide, then that
// slide copied, then the copy's object copied again. Each step moves to
// an object that existed before the copy was made, so the chain ends;
// the bound only guards a map that would say otherwise.
func (c copySources) source(addr string) (string, bool) {
	copied := false
	for range len(c.objects) + len(c.slides) + 1 {
		if src, ok := c.objects[addr]; ok {
			if src == "" {
				return "", false // made fresh, or its source is gone
			}
			addr, copied = src, true
			continue
		}
		slide, id, ok := strings.Cut(addr, "/")
		if !ok {
			return "", false
		}
		from, ok := c.slides[ascii.Lower(slide)]
		if !ok {
			return addr, copied
		}
		addr, copied = from+"/"+id, true
	}
	return "", false
}

// nameSources ends the detail of each new hazard on a copy whose source
// has the same kind in the input deck in with the source's address
// (ruling C21): "; copied from slide1/s61, which has it in the input".
// The input's hazards are the read model's and inset-overflow, read
// once per source slide; a source on a slide the input does not have
// (one slide.add made) has none.
func nameSources(in string, c copySources, hz []Hazard) error {
	if len(c.objects) == 0 && len(c.slides) == 0 {
		return nil
	}
	var d *model.Deck
	had := map[string]map[string]bool{} // by lower-case slide: kind and address
	for i := range hz {
		h := &hz[i]
		if !h.New {
			continue
		}
		src, ok := c.source(h.ID)
		if !ok {
			continue
		}
		slide, _, _ := strings.Cut(src, "/")
		key := ascii.Lower(slide)
		set, read := had[key]
		if !read {
			if d == nil {
				p, err := opc.Open(in)
				if err != nil {
					return err
				}
				defer p.Close()
				if d, err = model.OpenDeck(p); err != nil {
					return err
				}
			}
			var err error
			if set, err = slideHazards(d, slide); err != nil {
				return err
			}
			had[key] = set
		}
		if set[h.Kind+" "+src] {
			h.Detail += "; copied from " + src + ", which has it in the input"
		}
	}
	return nil
}

// slideHazards returns the set of kind and address of every hazard
// slide has in deck d as result reports them: the read model's, and
// inset-overflow on each object. A slide d does not have has none.
func slideHazards(d *model.Deck, slide string) (map[string]bool, error) {
	set := map[string]bool{}
	part, err := d.ResolveSlide(slide)
	if err != nil {
		return set, nil //nolint:nilerr // a slide the plan added: no hazards in the input
	}
	s, err := d.ReadSlide(part)
	if err != nil {
		return nil, err
	}
	for _, x := range hazards(s) {
		set[x.Kind+" "+x.ID] = true
	}
	for _, o := range s.Objects {
		for _, x := range insetHazards(s.Name, o) {
			set[x.Kind+" "+x.ID] = true
		}
	}
	return set, nil
}

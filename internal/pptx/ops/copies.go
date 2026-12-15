package ops

import (
	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// ObjectCopies returns, for slide (an address such as slide3), every
// object the plan created there that is still on the slide, its address
// (slide3/s1001) mapped to the address of the object on the same slide
// it was copied from, or to "" when it is not a copy of one
// (edit.Workspace.CreatedObjects). On a slide slide.duplicate made,
// that source is an object of the copy, which SlideCopies maps on to
// its own source.
func (t *Tx) ObjectCopies(slide string) (map[string]string, error) {
	part, err := t.slidePart(slide)
	if err != nil {
		return nil, err
	}
	pairs, err := t.ws.CreatedObjects(part)
	if err != nil {
		return nil, err
	}
	name := edit.SlideName(part)
	out := make(map[string]string, len(pairs))
	for c, s := range pairs {
		out[name+"/"+c.Short()] = ""
		if !s.IsZero() {
			out[name+"/"+c.Short()] = name + "/" + s.Short()
		}
	}
	return out, nil
}

// SlideCopy is a slide slide.duplicate made that is still in the deck:
// its address, and the slide id (p:sldId@id) by which the input's
// slide list names the slide it was copied from, followed through
// copies of copies.
type SlideCopy struct {
	Slide    string
	SourceID string
}

// SlideCopies returns the slides slide.duplicate made that are still in
// the slide list, in list order, each with its input source's slide
// id: the edit core's provenance of the copied p:sldId entry. The id is
// the input's, so the caller resolves it against the input deck, where
// the source still is even if a later operation deleted it (a detached
// entry no longer resolves its r:id prefix). An entry whose source has
// no id is left out.
func (t *Tx) SlideCopies() ([]SlideCopy, error) {
	if len(t.createdSlides) == 0 {
		return nil, nil
	}
	pres, err := t.ws.Presentation()
	if err != nil {
		return nil, err
	}
	prels, err := t.pkg.Rels(pres)
	if err != nil {
		return nil, err
	}
	doc, err := t.ws.Core().Tree(pres)
	if err != nil {
		return nil, err
	}
	made := map[string]bool{}
	for _, s := range t.createdSlides {
		made[ascii.Lower(s)] = true
	}
	var out []SlideCopy
	for _, e := range t.slideEntries(doc.Root(), prels) {
		if !made[ascii.Lower(edit.SlideName(e.part))] {
			continue
		}
		src := t.ws.InputSource(e.el)
		if src == nil {
			continue
		}
		if id, ok := src.Attr("id"); ok {
			out = append(out, SlideCopy{Slide: edit.SlideName(e.part), SourceID: id})
		}
	}
	return out, nil
}

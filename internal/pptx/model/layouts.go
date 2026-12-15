package model

import (
	"errors"
	"fmt"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// LayoutInfo is one slide layout as the deck summary lists it.
type LayoutInfo struct {
	// Part is the layout's part name; its address is ShortName(Part)
	// (slideLayout2).
	Part string
	// Name is p:cSld@name, when HasName.
	Name    string
	HasName bool
	// Type is p:sldLayout@type, when HasType.
	Type    string
	HasType bool
	// Master is the part name of the master whose layout list names it.
	Master string
	// Placeholders are the placeholders a slide slide.add makes from the
	// layout gets, in order (derive.NewSlidePlaceholders).
	Placeholders []derive.PhRef
}

// Layouts lists the deck's slide layouts: for each master of the
// presentation's p:sldMasterIdLst, in order, the layouts of its
// p:sldLayoutIdLst, in order, each once. A master or layout whose part
// is missing or cannot be read is left out, with an omission whose Prop
// is the part name (the relationship id when the part is not known).
func (d *Deck) Layouts() ([]LayoutInfo, []Omission) {
	var out []LayoutInfo
	var om []Omission
	seen := map[string]bool{}
	prels, err := d.pkg.Rels(d.PresPart)
	if err != nil {
		return nil, []Omission{{d.PresPart, "relationships cannot be read: " + cli.Explain(err)}}
	}
	for _, mid := range derive.ListRIDs(d.Pres.Root(), "sldMasterIdLst", "sldMasterId") {
		master, doc, err := d.target(prels, mid, ctypes.RelSlideMaster)
		if err != nil {
			om = append(om, Omission{master, cli.Explain(err)})
			continue
		}
		mrels, err := d.pkg.Rels(master)
		if err != nil {
			om = append(om, Omission{master, "relationships cannot be read: " + cli.Explain(err)})
			continue
		}
		for _, lid := range derive.ListRIDs(doc.Root(), "sldLayoutIdLst", "sldLayoutId") {
			layout, ldoc, err := d.target(mrels, lid, ctypes.RelSlideLayout)
			if err != nil {
				om = append(om, Omission{layout, cli.Explain(err)})
				continue
			}
			if seen[opc.PartKey(layout)] {
				continue
			}
			seen[opc.PartKey(layout)] = true
			root := ldoc.Root()
			info := LayoutInfo{Part: layout, Master: master}
			if c := derive.Child(root, derive.PML, "cSld"); c != nil {
				info.Name, info.HasName = c.Attr("name")
			}
			info.Type, info.HasType = root.Attr("type")
			for _, sp := range derive.NewSlidePlaceholders(root) {
				ph, _ := derive.ReadPh(sp)
				info.Placeholders = append(info.Placeholders, ph)
			}
			out = append(out, info)
		}
	}
	return out, om
}

// target resolves relationship id rid of rels, which must be an
// internal relationship of type want, to its part and parsed tree. The
// returned name is the part name, or the id when the part is not known.
func (d *Deck) target(rels *opc.Rels, rid, want string) (string, *tree.Document, error) {
	r, ok := rels.Get(rid)
	if !ok {
		return rid, nil, fmt.Errorf("relationship %s of %s is missing", rid, rels.Name())
	}
	if r.External() || !relType(r.Type, want) {
		return rid, nil, fmt.Errorf("relationship %s of %s is not an internal %s relationship", rid, rels.Name(), ctypes.Last(want))
	}
	name, err := rels.TargetPart(r)
	if err != nil {
		return rid, nil, err
	}
	if !d.pkg.Has(name) {
		return name, nil, fmt.Errorf("the part is missing")
	}
	pt, err := d.pkg.Part(name)
	if err != nil {
		return name, nil, err
	}
	doc, err := pt.Tree()
	if err != nil {
		return name, nil, errors.New("the part cannot be read: " + cli.Explain(err))
	}
	return name, doc, nil
}

package model

import "github.com/jhnoel/documentdriver/internal/ooxml/coreprops"

// Properties returns the deck's core properties (coreprops.Read), by
// key: only the properties docProps/core.xml holds, empty when the deck
// has none. Core properties that cannot be read, or a property that
// cannot be read on its own, are left out with an omission whose Prop is
// the part name as the summary shows parts (/docProps/core.xml, or
// /_rels/.rels when the package relationships do not locate one part).
func (d *Deck) Properties() (map[string]string, []Omission) {
	p, _, notes := coreprops.Read(d.pkg)
	var om []Omission
	for _, n := range notes {
		om = append(om, Omission{"/" + n.At, n.Reason})
	}
	return p.Map(), om
}

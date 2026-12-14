package model

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
)

// hyperlinksOf sets o's effective Hyperlink rows (inherit.Hyperlinks)
// and their origin: local when the shape stores one of the rows,
// master when every row comes from its master. A boolean cell whose
// stored value is not a boolean is left out of its entry with an
// omission naming hyperlinks[i] and the cell.
func hyperlinksOf(o *Object, r *inherit.Resolver, s *inherit.Shape) {
	links := r.Hyperlinks(s)
	if len(links) == 0 {
		return
	}
	origin := inherit.Master
	for i := range links {
		if links[i].Origin == inherit.Local {
			origin = inherit.Local
		}
		for _, cell := range links[i].Bad {
			o.Omitted = append(o.Omitted, Omission{
				Prop:   "hyperlinks[" + strconv.Itoa(i) + "]." + cell,
				Reason: "Hyperlink." + links[i].Name + "." + cell + " is not a boolean",
			})
		}
	}
	// A new pointer, not &links: taking the local's address would move
	// it to the heap on every call, links or not.
	o.Hyperlinks = new([]inherit.Hyperlink)
	*o.Hyperlinks = links
	setOrigin(o, "hyperlinks", origin)
}

package apply

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// inputDeleted returns the addresses of deleted, in order and each
// once, that the input drawing had (docs/contract.md §4: deleted lists
// only what the input had). A page, object or shape data row an earlier
// op of the plan made and a later one deleted is left out. A field
// address is kept when its object is in the input (fields are
// positional). An address on an input page that cannot be read is
// kept. The input is read only when something was deleted, and
// only the pages the deletions are on.
func inputDeleted(input []byte, base, units string, deleted []string) ([]string, error) {
	out := make([]string, 0, len(deleted))
	if len(deleted) == 0 {
		return out, nil
	}
	summary, err := read.Document(input, base)
	if err != nil {
		return nil, err
	}
	pages := map[string]bool{}
	for _, e := range summary.Pages {
		pages[e.ID] = true
	}
	var drawing *read.Pages
	pageRead := map[string]*pageParts{}
	listed := map[string]bool{}
	for _, a := range deleted {
		if listed[a] {
			continue
		}
		addr, err := vsd.Parse(a)
		if err != nil {
			// Not an address this check models: kept as the op gave it.
			listed[a] = true
			out = append(out, a)
			continue
		}
		page := containerOf(addr)
		if !pages[page] {
			continue
		}
		if addr.Kind != vsd.KindPage {
			in, ok := pageRead[page]
			if !ok {
				if drawing == nil {
					if drawing, err = read.OpenPages(input); err != nil {
						return nil, err
					}
					defer drawing.Close()
				}
				in, err = readPageParts(drawing, base, page, units)
				if err != nil {
					in = nil // unreadable: what was deleted from it is kept
				}
				pageRead[page] = in
			}
			if in != nil && !inputHas(in, addr, a) {
				continue
			}
		}
		listed[a] = true
		out = append(out, a)
	}
	return out, nil
}

// inputHas reports whether the input page in has the object, shape data
// row or field a (parsed as addr).
func inputHas(in *pageParts, addr vsd.Address, a string) bool {
	switch addr.Kind {
	case vsd.KindLayer:
		return in.layers[a]
	case vsd.KindProp:
		_, ok := in.props[a]
		return ok
	case vsd.KindField:
		_, ok := in.objects[vsd.ShapeID(containerOf(addr), addr.Shape, addr.Dup)]
		return ok
	default:
		_, ok := in.objects[a]
		return ok
	}
}

// outputLacks returns deleted without the layer addresses the output
// drawing (sealed) still has: a layer is addressed by its name, so a
// layer deleted or renamed and then added or renamed back under the
// same name is not deleted (docs/contract.md §4: addresses that no
// longer exist). Other addresses are kept as they are; an output page
// that cannot be read keeps its layer addresses. Only the pages of
// layer addresses are read, once each; a drawing that cannot be opened
// keeps them all.
func outputLacks(sealed []byte, base, units string, deleted []string) []string {
	out := deleted[:0:0]
	var drawing *read.Pages
	pageRead := map[string]*pageParts{}
	for _, a := range deleted {
		addr, err := vsd.Parse(a)
		if err != nil || addr.Kind != vsd.KindLayer {
			out = append(out, a)
			continue
		}
		page := containerOf(addr)
		in, ok := pageRead[page]
		if !ok {
			if drawing == nil {
				if drawing, err = read.OpenPages(sealed); err != nil {
					return deleted
				}
				defer drawing.Close()
			}
			in, err = readPageParts(drawing, base, page, units)
			if err != nil {
				in = nil // unreadable: the deletion is kept
			}
			pageRead[page] = in
		}
		if in == nil || !in.layers[a] {
			out = append(out, a)
		}
	}
	return out
}

// markDeadAliases marks, in dead, each alias of aliases whose address
// one op just deleted (del), or lies under one it deleted (an object on
// a deleted page, a row of a deleted object): an alias to what a later
// op deleted leaves the result's aliases. Aliases an op defines after
// the deletion are not marked.
func markDeadAliases(aliases map[string]string, del []string, dead map[string]bool) {
	if len(del) == 0 {
		return
	}
	gone := map[string]bool{}
	for _, d := range del {
		gone[d] = true
	}
	for name, a := range aliases {
		for p := a; p != ""; {
			if gone[p] {
				dead[name] = true
				break
			}
			i := strings.LastIndexByte(p, '/')
			if i < 0 {
				break
			}
			p = p[:i]
		}
	}
}

// dropAliases removes the aliases dead names from aliases.
func dropAliases(aliases map[string]string, dead map[string]bool) {
	for name := range dead {
		delete(aliases, name)
	}
}

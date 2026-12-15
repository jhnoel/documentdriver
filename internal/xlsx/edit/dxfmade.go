package edit

import (
	"errors"
	"strconv"
	"strings"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Differential formats the plan made and nothing names (rulings A5,
// R2(a)): a conditional format set and deleted in the same plan, or
// replaced by one with another format, leaves dxfs entries it appended
// that no rule names. Finish removes them, last first, and stops at the
// first one something names, so only trailing entries go and no dxfId
// shifts; when every entry the plan appended goes, the dxfs element is
// as the input had it (its count as stored, or no dxfs at all), and a
// styles part the plan added for them goes with its relationship and
// content type override. A plan whose net effect is nothing then
// writes nothing.

// dxfsInput is the dxfs list as the plan found it, recorded before the
// plan's first dxf append.
type dxfsInput struct {
	// recorded is set once the rest is.
	recorded bool
	// entries is the number of its entries (sml.Entries); a dxfId at or
	// above it names an entry this plan appended.
	entries int
	// list is whether the styles part had a dxfs element, and xml its
	// bytes as stored.
	list bool
	xml  string
}

// recordDxfs records the dxfs list as it is now in dxfsIn, once: WithDxf
// calls it before its first append, when the list still holds the
// input's entries only. The part must be open.
func (st *Styles) recordDxfs() {
	if st.dxfsIn.recorded {
		return
	}
	st.dxfsIn = dxfsInput{recorded: true, entries: len(st.table.Dxfs)}
	if c := sml.MainChild(st.h.Elem(0), "dxfs"); c != nil {
		st.dxfsIn.list, st.dxfsIn.xml = true, string(c.Bytes())
	}
}

// dropMadeDxfs removes the trailing dxfs entries this plan appended
// that nothing names at the end of the plan (dxfNamed), restoring the
// list as the input had it when all of them go, and the styles part
// itself when the plan added it and it is DefaultStyles again. It does
// nothing when the plan appended no dxf. Finish calls it before the
// sheets are flushed, while their overlays hold what the plan wrote.
func (w *Workspace) dropMadeDxfs() error {
	st := w.styles
	if st == nil || st.h == nil || !st.dxfsIn.recorded || len(st.table.Dxfs) <= st.dxfsIn.entries {
		return nil
	}
	named, err := w.dxfNamed(st.dxfsIn.entries)
	if err != nil {
		return err
	}
	keep := len(st.table.Dxfs)
	for keep > st.dxfsIn.entries && !named[keep-1] {
		keep--
	}
	if keep == len(st.table.Dxfs) {
		return nil
	}
	root := st.h.Elem(0)
	c := sml.MainChild(root, "dxfs")
	if c == nil {
		return nil
	}
	entries, _ := sml.Entries(c, "dxf")
	if len(entries) != len(st.table.Dxfs) {
		// Not the list the plan appended to: leave it.
		return nil
	}
	for _, e := range entries[keep:] {
		if err := st.h.RemoveNode(e); err != nil {
			return err
		}
	}
	st.table.Dxfs = st.table.Dxfs[:keep]
	switch {
	case keep > st.dxfsIn.entries:
		// Some made entries stay: the count is the true number (C5).
		return st.h.SetAttr(core.Path{SML.Name("dxfs")}, "count", strconv.Itoa(keep))
	case !st.dxfsIn.list:
		if err := st.h.RemoveNode(c); err != nil {
			return err
		}
	default:
		// The input's own element, bytes and all (its count as stored,
		// an empty one self-closed), parsed where it was.
		nodes, err := w.core.Parse(root, []byte(st.dxfsIn.xml), nil)
		if err != nil {
			return err
		}
		if len(nodes) != 1 {
			return errors.New("edit: the input's dxfs did not parse as one element")
		}
		if err := st.h.ReplaceWith(c, nodes[0]); err != nil {
			return err
		}
	}
	return w.dropAddedStyles()
}

// dropAddedStyles deletes the styles part this plan added
// (addStylesPart), its workbook relationship and its content type
// override, when the part holds DefaultStyles again: nothing the plan
// appended to it is left.
func (w *Workspace) dropAddedStyles() error {
	st := w.styles
	if !st.added {
		return nil
	}
	pt, err := w.pkg.Part(st.part)
	if err != nil {
		return err
	}
	b, err := pt.Bytes()
	if err != nil {
		return err
	}
	if string(b) != DefaultStyles(st.ns) {
		return nil
	}
	rels, err := w.pkg.Rels(w.wb)
	if err != nil {
		return err
	}
	for _, r := range rels.All() {
		if p, err := rels.TargetPart(r); err == nil && !r.External() && opc.PartKey(p) == opc.PartKey(st.part) {
			rels.Remove(r.ID)
		}
	}
	if err := w.DeletePart(st.part); err != nil {
		return err
	}
	w.styles = nil
	return nil
}

// dxfNamed returns the dxfIds of at least from that the plan's writes
// name: an attribute named dxfId, or ending in DxfId (a table's
// headerRowDxfId), in a tag the plan wrote. The texts looked at are the
// elements an open sheet's overlay holds (and the whole text of an
// open sheet the plan added or rewrote), and every part other than the
// styles part that the plan added or changed. A tag naming an id is the
// plan's unless the input held the same tag, byte for byte, in the same
// place (the element the overlay replaced, or the part's original): an
// entry at or above from did not exist in the input, so an input
// reference to one was dangling, and a rule the plan kept as it was
// does not keep a made entry alive. A text that cannot be lexed names
// every id.
func (w *Workspace) dxfNamed(from int) (map[int]bool, error) {
	named := map[int]bool{}
	// diff marks the ids of the tags of cur not matched by an equal tag
	// of in (a multiset), and reports false when one cannot be lexed.
	diff := func(in, cur []string) bool {
		held := map[string]int{}
		for _, x := range in {
			if !scanDxfTags(x, from, func(tag string, _ []int) { held[tag]++ }) {
				return false
			}
		}
		for _, x := range cur {
			ok := scanDxfTags(x, from, func(tag string, ids []int) {
				if held[tag] > 0 {
					held[tag]--
					return
				}
				for _, id := range ids {
					named[id] = true
				}
			})
			if !ok {
				return false
			}
		}
		return true
	}
	all := func() map[int]bool {
		for i := from; i < len(w.styles.table.Dxfs); i++ {
			named[i] = true
		}
		return named
	}
	done := map[string]bool{opc.PartKey(w.styles.part): true}
	for k, s := range w.open {
		done[k] = true
		var in, cur []string
		switch {
		case s.added:
			cur = append(cur, s.base)
		case s.gen > 0:
			orig, _, err := s.part.OriginalString()
			if err != nil {
				return nil, err
			}
			in, cur = append(in, orig), append(cur, s.base)
		}
		for local, x := range s.elems {
			if s.gen == 0 && !s.added {
				was, _ := s.BaseElement(local)
				in = append(in, was)
			}
			cur = append(cur, x)
		}
		if !diff(in, cur) {
			return all(), nil
		}
	}
	for _, k := range w.core.Declared().Parts() {
		if done[k] || !w.pkg.Has(k) {
			continue
		}
		pt, err := w.pkg.Part(k)
		if err != nil {
			return nil, err
		}
		ch, err := pt.Modified()
		if err != nil {
			return nil, err
		}
		if !ch {
			continue
		}
		b, err := pt.Bytes()
		if err != nil {
			return nil, err
		}
		orig, _, err := pt.OriginalString()
		if err != nil {
			return nil, err
		}
		if !diff([]string{orig}, []string{string(b)}) {
			return all(), nil
		}
	}
	return named, nil
}

// scanDxfTags calls fn with each tag of src (a part or a run of whole
// elements) that has an attribute named dxfId or ending in DxfId whose
// value is an index of at least from, and those indexes, in document
// order; it reports false when src cannot be lexed.
func scanDxfTags(src string, from int, fn func(tag string, ids []int)) bool {
	if !strings.Contains(src, "xfId") {
		return true
	}
	var ids []int
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return false
		}
		i = t.End
		ids = ids[:0]
		for a := range xmlscan.Attrs(src, t) {
			name := a.Name(src)
			if j := strings.IndexByte(name, ':'); j >= 0 {
				name = name[j+1:]
			}
			if name != "dxfId" && !strings.HasSuffix(name, "DxfId") {
				continue
			}
			if id, ok := sml.ParseIndex(a.Value(src)); ok && id >= from {
				ids = append(ids, id)
			}
		}
		if len(ids) > 0 {
			fn(src[t.Start:t.End], ids)
		}
	}
	return true
}

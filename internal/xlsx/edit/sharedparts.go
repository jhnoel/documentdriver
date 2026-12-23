package edit

import "github.com/jhnoel/documentdriver/internal/opc"

// PartShared reports whether a source other than the sheet (another
// sheet, usually) has an internal relationship to part: a change to it
// for this sheet changes what the other shows. The package's
// relationships are counted in one walk, on the first call; a part added
// since has the one relationship its sheet took. A relationships part
// that does not parse counts nothing.
func (s *Sheet) PartShared(part string) (bool, error) {
	if s.w.partRefs == nil {
		refs := map[string]int{}
		s.w.reach("/", "", func(_ opc.Relationship, target string) { refs[opc.PartKey(target)]++ })
		s.w.partRefs = refs
	}
	own, err := s.RelsTo(part)
	return s.w.partRefs[opc.PartKey(part)] > own, err
}

// RelsTo returns the number of the sheet's internal relationships that
// target part.
func (s *Sheet) RelsTo(part string) (int, error) {
	rels, err := s.w.pkg.Rels(s.ref.Part)
	if err != nil {
		return 0, err
	}
	n, key := 0, opc.PartKey(part)
	for _, r := range rels.All() {
		if r.External() {
			continue
		}
		if target, err := rels.TargetPart(r); err == nil && opc.PartKey(target) == key {
			n++
		}
	}
	return n, nil
}

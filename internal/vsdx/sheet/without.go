package sheet

// Without returns a copy of s that does not store the cell at k: the
// sheet as it would be with that one cell removed, its other cells,
// rows and deletions as they are. s is not changed; the copy shares
// nothing it could change in s. It returns s itself when s stores no
// cell at k.
func (s *Sheet) Without(k Key) *Sheet {
	if s == nil {
		return nil
	}
	if _, ok := s.Cell(k); !ok {
		return s
	}
	out := *s
	out.entries = make([]cellEntry, 0, len(s.entries)-1)
	for _, e := range s.entries {
		if e.key != k {
			out.entries = append(out.entries, e)
		}
	}
	if s.cells != nil {
		out.cells = make(map[Key]Cell, len(s.cells)-1)
		for key, c := range s.cells {
			if key != k {
				out.cells[key] = c
			}
		}
	}
	return &out
}

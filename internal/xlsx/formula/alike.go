package formula

import (
	"slices"
	"strings"
)

// likeness is what the positions of a shared group's references say
// about its members under an edit.
type likeness uint8

const (
	// unsure: the members' formulas have to be compared.
	unsure likeness = iota
	// same: every member reads true from the shifted master.
	same
	// differ: some member does not.
	differ
)

// alike decides by position, without writing any member's formula,
// whether the members of a shared group still read true from one shifted
// master after an edit: the cost is the group's references once, not
// once a member.
type alike struct {
	master  Cell
	edit    Edit
	onSheet bool
	refs    []alikeRef
	// ok is false for a text that does not lex cleanly, which is never
	// decided here.
	ok bool
	// plain says that each reference stands apart from the text around
	// it, whatever cells it names (alike.write).
	plain bool
}

// alikeRef is one reference of the master's text; edited is set when it
// may be on the edited sheet, span for a 3-D one; pos is where its text
// starts, text and prefix the lengths of its text and of the prefix in it.
type alikeRef struct {
	r                 Range
	edited, span      bool
	pos, text, prefix int
}

// newAlike reads the references of group g, whose cells are on the
// edited sheet when onSheet.
func newAlike(g Group, sh Sheets, e Edit, onSheet bool) alike {
	a := alike{master: g.Master, edit: e, onSheet: onSheet, ok: Validate(g.Text) == nil}
	toks := Lex(g.Text)
	a.plain = sh.Own != "" && !strings.Contains(g.Text, "#")
	for i, t := range toks {
		if t.Kind != Ref {
			continue
		}
		if i > 0 && toks[i-1].Text == ":" || i+1 < len(toks) && toks[i+1].Text == ":" {
			a.plain = false
		}
		pre, body, ok := SplitQualified(t.Text)
		if !ok {
			continue
		}
		r, isErr, ok := ParseRefBody(body)
		if !ok || isErr {
			continue
		}
		edited := true
		switch {
		case pre.HasBook || afterRefError(toks, i):
			edited = false
		case pre.ThreeD():
		case pre.HasSheet():
			edited = strings.EqualFold(pre.First, e.Sheet)
		default:
			edited = sh.Own == "" || onSheet
		}
		a.refs = append(a.refs, alikeRef{r, edited, pre.ThreeD(), t.Pos, len(t.Text), len(pre.Text)})
	}
	return a
}

// members decides for cells, moved giving a cell's place after the edit
// (false for one the edit deletes).
func (a alike) members(cells []Cell, moved func(Cell) (Cell, bool)) likeness {
	if !a.ok {
		return unsure
	}
	var lo, hi, first, last Cell // the least and greatest coordinates; the moves
	n := 0
	mixed := false // the members do not all move alike
	for _, c := range cells {
		c2, ok := moved(c)
		if !ok {
			continue
		}
		last = Cell{Row: c2.Row - c.Row, Col: c2.Col - c.Col}
		if n == 0 {
			lo, hi, first = c, c, last
		}
		n++
		lo.Row, hi.Row = min(lo.Row, c.Row), max(hi.Row, c.Row)
		lo.Col, hi.Col = min(lo.Col, c.Col), max(hi.Col, c.Col)
		mixed = mixed || last != first
	}
	if n == 0 {
		return unsure
	}
	lo.Row, hi.Row = lo.Row-a.master.Row, hi.Row-a.master.Row
	lo.Col, hi.Col = lo.Col-a.master.Col, hi.Col-a.master.Col
	out := same
	for _, ref := range a.refs {
		// A reference some member's distance takes off the grid refuses
		// or not by member.
		for _, c := range []Cell{ref.r.From, ref.r.To} {
			if ref.r.Kind != Cols && !c.RowAbs && (c.Row+lo.Row < 1 || c.Row+hi.Row > MaxRows) ||
				ref.r.Kind != Rows && !c.ColAbs && (c.Col+lo.Col < 1 || c.Col+hi.Col > MaxCols) {
				return unsure
			}
		}
		switch a.ref(ref, lo, hi, mixed) {
		case unsure:
			out = unsure
		case differ:
			if out == same {
				out = differ
			}
		}
	}
	return out
}

// ref decides for one reference, whose relative coordinates the members
// move by lo to hi: mixed says the members do not all move alike.
func (a alike) ref(ref alikeRef, lo, hi Cell, mixed bool) likeness {
	e := a.edit
	if e.rows() && ref.r.Kind == Cols || !e.rows() && ref.r.Kind == Rows {
		return same
	}
	// Along the edit's axis: the reference's ends, and the master.
	type end struct {
		at  int
		abs bool
	}
	ends := [2]end{{ref.r.From.Row, ref.r.From.RowAbs}, {ref.r.To.Row, ref.r.To.RowAbs}}
	master, dlo, dhi := a.master.Row, lo.Row, hi.Row
	if !e.rows() {
		ends = [2]end{{ref.r.From.Col, ref.r.From.ColAbs}, {ref.r.To.Col, ref.r.To.ColAbs}}
		master, dlo, dhi = a.master.Col, lo.Col, hi.Col
	}
	if ends[0].abs && ends[1].abs {
		return same // the edit changes it the same way for every member
	}
	if !ref.edited {
		if mixed {
			return differ // it stays, at two distances from its members
		}
		return same
	}
	if ref.span && mixed {
		return unsure // it refuses for the members that move
	}
	beyond := a.beyond()
	if !e.insert() && !ends[0].abs && !ends[1].abs && min(ends[0].at, ends[1].at)+dlo >= e.At && max(ends[0].at, ends[1].at)+dhi < beyond {
		return same // deleted, for every member
	}
	for _, p := range ends {
		if p.abs {
			if !e.insert() && p.at >= e.At && p.at < beyond {
				return unsure // clipped, by where the other end is
			}
			continue
		}
		from, to := p.at+dlo, p.at+dhi
		if to == e.limit() || e.insert() && to >= e.At && to+e.Count > e.limit() {
			return unsure // the end of the sheet stays, or refuses
		}
		if mixed {
			if p.at != master {
				return unsure
			}
			continue // each member's own row or column: it moves with it
		}
		switch {
		case to < e.At || from >= beyond:
		case from < e.At && to >= beyond:
			return differ // the first member's stays, the last one's moves
		default:
			return unsure
		}
	}
	return same
}

// beyond is the first place of the edited sheet that moves.
func (a alike) beyond() int {
	if a.edit.insert() {
		return a.edit.At
	}
	return a.edit.At + a.edit.Count
}

// runs parts cells, whose own places stay, where the edit reaches one of
// the references they read: within a run no reference passes from before
// the edit to inside it or beyond it.
func (a alike) runs(cells []Cell) [][]Cell {
	var cuts []int
	for _, ref := range a.refs {
		if !ref.edited || a.edit.rows() && ref.r.Kind == Cols || !a.edit.rows() && ref.r.Kind == Rows {
			continue
		}
		for _, c := range []Cell{ref.r.From, ref.r.To} {
			at, abs := c.Row-a.master.Row, c.RowAbs
			if !a.edit.rows() {
				at, abs = c.Col-a.master.Col, c.ColAbs
			}
			if !abs {
				cuts = append(cuts, a.edit.At-at, a.beyond()-at)
			}
		}
	}
	slices.Sort(cuts)
	cuts = slices.Compact(cuts)
	byRun := map[int][]Cell{}
	for _, c := range cells {
		at := c.Row
		if !a.edit.rows() {
			at = c.Col
		}
		i, found := slices.BinarySearch(cuts, at)
		if found {
			i++
		}
		byRun[i] = append(byRun[i], c)
	}
	out := make([][]Cell, 0, len(byRun))
	for i := range len(cuts) + 1 {
		if run := byRun[i]; len(run) > 0 {
			out = append(out, run)
		}
	}
	return out
}

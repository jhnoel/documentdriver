package formula

import "strings"

// SharedSize is how many bytes of formula text, at least, DecideShared
// writes out for the members of shared group g under edit e: nothing for
// a group that stays shared, whole or in the two parts its own sheet's
// edit cuts it into, else each plain formula and each new master once. It is reckoned from the numbers of the references, without
// writing a text, and stops as soon as it is over room. A group DecideShared may
// refuse counts nothing.
func SharedSize(g Group, sh Sheets, e Edit, room int64) int64 {
	members, err := groupMembers(g)
	if err != nil || e.check() != nil || sh.Own == "" {
		return 0
	}
	g.Master = Cell{Row: g.Master.Row, Col: g.Master.Col}
	onSheet := strings.EqualFold(sh.Own, e.Sheet)
	a := newAlike(g, sh, e, onSheet)
	if !a.ok {
		return 0
	}
	if kept, known := a.reads(members, g.Master); kept || !known {
		return 0
	}
	var written []Cell
	if onSheet {
		var sides [2][]Cell
		for _, c := range members {
			if m2, ok := a.moved(c); ok && m2 == c {
				sides[0] = append(sides[0], c)
			} else if ok {
				sides[1] = append(sides[1], c)
			}
		}
		split := true
		for _, side := range sides {
			if len(side) == 0 {
				continue
			}
			kept, known := a.reads(side, side[0])
			if !known {
				return 0
			}
			split = split && kept
		}
		if split {
			return 0
		}
		written = append(sides[0], sides[1]...)
	} else {
		runs := a.runs(members)
		written = make([]Cell, len(runs))
		for i, run := range runs {
			written[i] = run[0]
		}
	}
	fixed := int64(len(g.Text))
	for _, ref := range a.refs {
		fixed -= int64(ref.text)
	}
	var size int64
	for _, c := range written {
		size += fixed
		for i := range a.refs {
			n, ok := a.size(&a.refs[i], c)
			if !ok {
				return 0
			}
			size += int64(n)
		}
		if size > room {
			break
		}
	}
	return size
}

// TranslatedSize is how many bytes Translate(text, from, c) makes for all
// of cells together, reckoned without writing them; it stops as soon as
// it is over room. It is 0 when Translate refuses one it comes to.
func TranslatedSize(text string, from Cell, cells []Cell, room int64) int64 {
	a := newAlike(Group{Master: from, Text: text}, Sheets{}, Edit{}, false)
	var size int64
	for _, c := range cells {
		size += int64(len(text))
		for i := range a.refs {
			ref := &a.refs[i]
			r, ok := ref.r.translated(c.Row-from.Row, c.Col-from.Col)
			if !ok {
				return 0
			}
			if r != ref.r {
				size += int64(ref.prefix + r.textLen() - ref.text)
			}
		}
		if size > room {
			break
		}
	}
	return size
}

// moved is c's place after the edit, false for one the edit deletes.
func (a alike) moved(c Cell) (Cell, bool) {
	if !a.onSheet {
		return c, true
	}
	r, gone, past := shiftRange(Range{Kind: Cells, From: c, To: c, Single: true}, a.edit)
	return r.From, !gone && past == nil
}

// reads reports whether each of cells reads true after the edit from what
// the member master reads then, comparing references and not texts; known
// is false when that cannot be told.
func (a alike) reads(cells []Cell, master Cell) (kept, known bool) {
	switch a.members(cells, a.moved) {
	case same:
		return true, true
	case differ:
		return false, true
	}
	m2, ok := a.moved(master)
	if !ok {
		return false, true
	}
	for _, c := range cells {
		c2, ok := a.moved(c)
		if !ok {
			continue
		}
		for i := range a.refs {
			ref := &a.refs[i]
			from, fromGone, ok1 := a.after(ref, master)
			want, gone, ok2 := a.after(ref, c)
			if !ok1 || !ok2 {
				return false, false
			}
			if gone != fromGone {
				return false, true
			}
			if gone {
				continue
			}
			if got, ok := from.translated(c2.Row-m2.Row, c2.Col-m2.Col); !ok || got != want {
				return false, true
			}
		}
	}
	return true, true
}

// write is what member c of the group whose master's text is src reads
// after the edit, Shift(Translate(src, master, c)), and whether the edit
// put #REF! into it, written from the numbers of the references; ok is
// false for what only Translate and Shift can tell.
func (a alike) write(src string, c Cell) (text string, gained, ok bool) {
	if !a.ok || !a.plain {
		return "", false, false
	}
	var b strings.Builder
	b.Grow(len(src) + 2*len(a.refs))
	at := 0
	for i := range a.refs {
		ref := &a.refs[i]
		r, gone, ok := a.after(ref, c)
		if !ok {
			return "", false, false
		}
		if !gone && r == ref.r {
			// The same place; as it is written unless it moved there and back.
			if from, _ := ref.r.translated(c.Row-a.master.Row, c.Col-a.master.Col); from == r {
				continue
			}
		}
		b.WriteString(src[at : ref.pos+ref.prefix])
		at = ref.pos + ref.text
		if gone {
			b.WriteString("#REF!")
			gained = true
		} else {
			r.write(&b)
		}
	}
	if at == 0 {
		return src, false, true
	}
	b.WriteString(src[at:])
	return b.String(), gained, true
}

// after is what member c reads by ref after the edit: gone when the edit
// deletes it, ok false when the edit or c's distance may refuse it.
func (a alike) after(ref *alikeRef, c Cell) (r Range, gone, ok bool) {
	r, ok = ref.r.translated(c.Row-a.master.Row, c.Col-a.master.Col)
	if !ok || !ref.edited {
		return r, false, ok
	}
	moved, gone, past := shiftRange(r, a.edit)
	if past != nil || ref.span && (gone || moved != r) {
		return r, false, false
	}
	return moved, gone, true
}

// size is the length of ref's text as member c has it after the edit; ok
// is after's.
func (a alike) size(ref *alikeRef, c Cell) (n int, ok bool) {
	r, gone, ok := a.after(ref, c)
	switch {
	case !ok:
		return 0, false
	case gone:
		return ref.prefix + len("#REF!"), true
	case r == ref.r:
		// Never moved, or moved and moved back, which may spell it otherwise.
		return min(ref.text, ref.prefix+r.textLen()), true
	}
	return ref.prefix + r.textLen(), true
}

// translated is r with its relative coordinates moved by dr rows and dc
// columns, as Translate moves them; ok is false when one leaves the grid.
func (r Range) translated(dr, dc int) (n Range, ok bool) {
	ok = true
	move := func(c Cell) Cell {
		if r.Kind != Cols {
			if !c.RowAbs {
				c.Row += dr
			}
			ok = ok && c.Row >= 1 && c.Row <= MaxRows
		}
		if r.Kind != Rows {
			if !c.ColAbs {
				c.Col += dc
			}
			ok = ok && c.Col >= 1 && c.Col <= MaxCols
		}
		return c
	}
	n = r
	n.From, n.To = move(r.From), move(r.To)
	if r.Single {
		n.To = n.From
	}
	return n, ok
}

// textLen is the length of r.String().
func (r Range) textLen() int {
	one := func(c Cell) int {
		n := 0
		if r.Kind != Rows {
			for v := c.Col; v > 0; v = (v - 1) / 26 {
				n++
			}
			if c.ColAbs {
				n++
			}
		}
		if r.Kind != Cols {
			for v := c.Row; v > 0; v /= 10 {
				n++
			}
			if c.RowAbs {
				n++
			}
		}
		return n
	}
	if r.Kind == Cells && r.Single {
		return one(r.From)
	}
	return one(r.From) + 1 + one(r.To)
}

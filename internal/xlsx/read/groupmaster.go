package read

import (
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// masterGroup is a shared-formula master, by its position in
// Index.Masters, and the group its cells go to.
type masterGroup struct{ master, group int }

// of returns the group of a cell whose master is the given one of ix (at
// least 1): the group of the master of the same si before it when this
// master's text is that one's formula written for its cell, else a group
// of its own. The cells come in document order, so a master is compared
// once, with the one before it.
func (g *grouper) of(ix *sheet.Index, master int) int {
	m := ix.Masters()[master-1]
	last, ok := g.last[m.SI]
	if ok && last.master == master {
		return last.group
	}
	group := master
	if ok {
		p := ix.Masters()[last.master-1]
		text, err := formula.Translate(p.Text, formula.Cell{Row: p.Row, Col: p.Col}, formula.Cell{Row: m.Row, Col: m.Col})
		if err == nil && text == m.Text {
			group = last.group
		}
	}
	if g.last == nil {
		g.last = map[int]masterGroup{}
	}
	g.last[m.SI] = masterGroup{master, group}
	return group
}

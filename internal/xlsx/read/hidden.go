package read

import (
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Bounds of the formulas a values read writes out only to note what is
// wrong with them: a master of at most shortMaster bytes always is, longer
// ones up to maxHidden bytes in all.
const (
	shortMaster = 256
	maxHidden   = 4 << 20
)

// entryIn is entry for a read that shows view. The entry of a cell the
// view shows is entry's, and so are its notes; a cell it does not show
// costs little: a formulas read looks at the text of a shared string once,
// and a values read stops writing out long shared formulas past maxHidden
// (their notes stop there too).
func (c *converter) entryIn(rc *sheet.RawCell, view model.View) (model.Entry, bool) {
	switch view {
	case model.ViewFormulas:
		return c.formulaEntry(rc)
	case model.ViewValues:
		return c.valueEntry(rc)
	}
	return c.entry(rc)
}

// formulaEntry is entryIn of the formulas view: a shared string known to
// have a value, so one that notes nothing, is read again only for a cell
// that is shown.
func (c *converter) formulaEntry(rc *sheet.RawCell) (model.Entry, bool) {
	idx, ok := sml.ParseIndex(rc.V)
	if rc.T != "s" || !rc.HasV || !ok {
		return c.entry(rc)
	}
	if !c.fits.has(idx) {
		e, shown := c.entry(rc)
		if e.Value.Kind == model.String {
			if c.fits == nil {
				c.fits = newBitset(c.sst.Len())
			}
			c.fits.set(idx)
		}
		return e, shown
	}
	e, _ := c.complete(rc, model.Entry{Formula: c.formulaText(rc)})
	if e.Shown(model.ViewFormulas) {
		e.Value, _ = c.value(rc)
	}
	return e, true
}

// valueEntry is entryIn of the values view: the child of a long shared
// formula in a cell without a readable value is written out only within
// maxHidden.
func (c *converter) valueEntry(rc *sheet.RawCell) (model.Entry, bool) {
	v, ok := c.value(rc)
	if !ok && rc.F.Present && rc.F.Type == sheet.Shared && rc.F.Text == "" && rc.Master > 0 && !c.longMaster[rc.Master] {
		if n := len(c.ix.Masters()[rc.Master-1].Text); n > shortMaster {
			if c.hidden >= maxHidden {
				return c.complete(rc, model.Entry{})
			}
			c.hidden += n
		}
	}
	return c.complete(rc, model.Entry{Value: v, Formula: c.formulaText(rc)})
}

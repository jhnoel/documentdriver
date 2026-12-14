package read

import (
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// properties returns the workbook's core properties by key (only those
// docProps/core.xml holds), adding a NotePart note for what cannot be
// read.
func properties(b *Book) map[string]string {
	p, _, notes := coreprops.Read(b.pkg)
	for _, n := range notes {
		b.Notes.Add(model.NotePart, n.At, n.Reason)
	}
	return p.Map()
}

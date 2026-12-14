package read

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
)

// properties returns the document's core properties as read shows them
// (only the properties the part holds; {} when it has none), noting on
// pkg what could not be read.
func properties(pkg *model.Package) Object {
	p, _, notes := coreprops.Read(pkg.OPC())
	for _, n := range notes {
		pkg.Note(n.At, n.Reason)
	}
	out := Object{}
	for _, kv := range p.Pairs() {
		out[kv[0]] = kv[1]
	}
	return out
}

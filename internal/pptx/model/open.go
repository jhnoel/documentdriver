package model

import (
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// Open opens the deck file at path: its package and its presentation
// (OpenDeck). A failure is opc's: an *opc.OpenError, an
// *opc.LimitError, an *opc.PartError or an *opc.MainPartError, each an
// Explainer worded once for the four tools (rule R7); the caller
// closes the package.
func Open(path string) (*opc.Package, *Deck, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, nil, err
	}
	d, err := OpenDeck(p)
	if err != nil {
		p.Close() //nolint:errcheck // the open failed: closing releases the file, and its error adds nothing
		return nil, nil, err
	}
	return p, d, nil
}

// presentation locates the package's presentation part (the target of
// its one internal officeDocument relationship) and parses it. A
// package without one or with several (ruling C-batch3-8), whose
// relationship names no part, or whose part
// cannot be read or has another root than p:presentation is an
// *opc.MainPartError; package relationships that cannot be read are
// opc's *opc.PartError.
func presentation(p *opc.Package) (string, *tree.Document, error) {
	rels, err := p.Rels("/")
	if err != nil {
		return "", nil, err
	}
	var name string
	count := 0
	for _, r := range rels.All() {
		if relType(r.Type, ctypes.RelOfficeDocument) && !r.External() {
			if count++; count > 1 {
				continue
			}
			if name, err = rels.TargetPart(r); err != nil {
				return "", nil, &opc.MainPartError{Kind: "presentation", Err: err}
			}
		}
	}
	if count > 1 {
		return "", nil, &opc.MainPartError{Kind: "presentation", Several: count, Rel: "officeDocument"}
	}
	doc, err := p.MainPart(name, "presentation", "presentation", func(n *tree.Node) bool { return derive.Is(n, derive.PML, "presentation") })
	if err != nil {
		return "", nil, err
	}
	return name, doc, nil
}

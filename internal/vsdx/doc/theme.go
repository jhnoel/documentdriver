package doc

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/vsdx/theme"
)

// themeState is the document's theme part, read on first use: the
// parsed theme (nil when there is none) and why it could not be read.
type themeState struct {
	read bool
	t    *theme.Theme
	err  error
}

// Theme returns the document's theme part (MS-VSDX 2.3.3.11: the
// target of the document part's theme relationship), parsed on first
// use and kept. It returns nil and no error when the document has no
// theme relationship, and an error naming the part when the part is
// missing, malformed or not a DrawingML theme; the error is the same
// on every call.
func (d *Document) Theme() (*theme.Theme, error) {
	if d == nil {
		return nil, nil
	}
	if d.theme.read {
		return d.theme.t, d.theme.err
	}
	d.theme.read = true
	d.theme.t, d.theme.err = d.readTheme()
	return d.theme.t, d.theme.err
}

// readTheme reads the theme part related from the document part.
func (d *Document) readTheme() (*theme.Theme, error) {
	if d.Pkg == nil {
		return nil, nil
	}
	rels, err := d.Pkg.Rels(d.Part)
	if err != nil {
		return nil, fmt.Errorf("document relationships: %w", err)
	}
	rel, ok := relByType(rels, ctypes.RelTheme)
	if !ok {
		return nil, nil
	}
	part, ok := relTarget(rels, rel)
	if !ok || !d.Pkg.Has(part) {
		return nil, fmt.Errorf("theme relationship %s has no part", rel.ID)
	}
	doc, err := partTree(d.Pkg, part)
	if err != nil {
		return nil, fmt.Errorf("theme part %s: %w", part, err)
	}
	t, err := theme.Parse(doc.Root())
	if err != nil {
		return nil, fmt.Errorf("theme part %s: %w", part, err)
	}
	return t, nil
}

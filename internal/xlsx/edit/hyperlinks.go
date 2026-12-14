package edit

import (
	"fmt"
	"maps"
	"slices"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The sheet's relationships, for cell hyperlinks (range.set_hyperlink,
// range.delete_hyperlink). The relationships part is a small part,
// edited through opc.Rels and declared whole when it changes.

// Rel returns relationship rid of the sheet's relationships, and
// whether there is one. The error is the relationships part failing to
// parse.
func (s *Sheet) Rel(rid string) (opc.Relationship, bool, error) {
	rels, err := s.w.pkg.Rels(s.ref.Part)
	if err != nil {
		return opc.Relationship{}, false, err
	}
	r, ok := rels.Get(rid)
	return r, ok, nil
}

// AddHyperlinkRel adds an external hyperlink relationship (TargetMode
// External, ctypes.RelHyperlink) to url to the sheet's relationships,
// creating the part when the sheet has none (with a content type
// override when the package has no default for .rels), and returns its
// id.
func (s *Sheet) AddHyperlinkRel(url string) (string, error) {
	rels, err := s.w.pkg.Rels(s.ref.Part)
	if err != nil {
		return "", err
	}
	s.w.core.DeclarePart(rels.Name())
	if !s.w.pkg.Has(rels.Name()) {
		s.w.core.DeclarePart(opc.ContentTypesName)
	}
	return rels.Add(ctypes.RelHyperlink, url, true)
}

// RemoveRel removes relationship rid from the sheet's relationships, if
// it is there.
func (s *Sheet) RemoveRel(rid string) error {
	rels, err := s.w.pkg.Rels(s.ref.Part)
	if err != nil {
		return err
	}
	if _, ok := rels.Get(rid); !ok {
		return nil
	}
	s.w.core.DeclarePart(rels.Name())
	rels.Remove(rid)
	return nil
}

// AttrValuesOutside returns every attribute value (decoded) of the
// top-level elements of the sheet other than sheetData and except, as
// the overlay leaves them: a superset of the relationship ids they name
// (drawing, legacyDrawing, tableParts and the rest), so that a
// relationship whose id is not in it is named by none of them.
// sheetData holds no relationship ids. An element xmlscan cannot lex is
// an error.
func (s *Sheet) AttrValuesOutside(except string) (map[string]bool, error) {
	out := map[string]bool{}
	locals := slices.Sorted(maps.Keys(worksheetOrder()))
	for _, l := range locals {
		if l == "sheetData" || l == except {
			continue
		}
		x, ok, err := s.Element(l)
		if err != nil {
			return nil, err
		}
		for i := 0; ok && i < len(x); {
			t, err := xmlscan.Next(x, i)
			if err != nil {
				return nil, fmt.Errorf("edit: %s: %w", l, err)
			}
			for a := range xmlscan.Attrs(x, t) {
				out[a.Value(x)] = true
			}
			i = t.End
		}
	}
	return out, nil
}

// Strict reports whether the sheet is in the Strict main namespace.
func (s *Sheet) Strict() bool { return s.lay.ns == sml.NSStrict }

package edit

import (
	"errors"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// customPart is the custom properties part a drawing without one gets for
// RecalcDocument (docs/vsdx-design.md, decision c); CustomPart is the
// one a drawing has.
const customPart = "/docProps/custom.xml"

// customTarget is customPart relative to the package relationships.
const customTarget = "docProps/custom.xml"

// The custom properties vocabulary and its value types (OPC document
// properties, ECMA-376 Part 1, 22.3).
const (
	customNS   = "http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"
	customVTNS = "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"
	// customFMTID is the format id every corpus custom property carries
	// (and the MS how-to's RecalcDocument example).
	customFMTID = "{D5CDD505-2E9C-101B-9397-08002B2CF9AE}"
)

// ErrCustomUnreadable is returned by SetRecalcDocument when
// CustomPart exists but cannot be read as a Properties part:
// the part is left as it is (a defect the input had never blocks the
// save) and the caller reports that RecalcDocument was not set.
var ErrCustomUnreadable = errors.New("vsdx edit: the custom properties cannot be read; RecalcDocument not set")

// SetRecalcDocument asks Visio to recalculate the document on open: it
// sets the RecalcDocument custom property true (notes section 2, [C]).
//   - No custom.xml: the part is added (one property, pid 2) with its
//     Override and its package relationship.
//   - A custom.xml with RecalcDocument true: nothing changes.
//   - One with RecalcDocument otherwise: that property's value becomes
//     <vt:bool>true</vt:bool>, nothing else changes.
//   - When the root does not bind the vt prefix, the value element
//     written declares it (trueValue).
//   - One without it: a property is added before </Properties> with
//     pid one more than the largest pid there (at least 2), the other
//     bytes kept.
//   - A missing relationship or Override for an existing part is added.
//
// Edits are byte edits of the small part (xmlscan.Apply), declared as a
// whole part. It reports whether anything changed.
func (w *Workspace) SetRecalcDocument() (bool, error) {
	part := w.CustomPart()
	if !w.pkg.Has(part) {
		body := `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
			`<Properties xmlns="` + customNS + `" xmlns:vt="` + customVTNS + `">` + recalcProperty("", 2, "", false) + `</Properties>`
		if err := w.AddPart(customPart, []byte(body), ctypes.CTCustomProperties); err != nil {
			return false, err
		}
		// A package relationship that already names the missing part
		// (a corpus drawing has one) is reused: a second would be a
		// duplicate relationship.
		hasRel, err := w.hasCustomRel(part)
		if err != nil {
			return false, err
		}
		if !hasRel {
			if _, err := w.AddRel("/", ctypes.RelCustomProperties, customTarget); err != nil {
				return false, err
			}
		}
		return true, nil
	}
	pt, err := w.pkg.Part(part)
	if err != nil {
		return false, ErrCustomUnreadable
	}
	cur, err := pt.Bytes()
	if err != nil {
		return false, ErrCustomUnreadable
	}
	next, changed, err := recalcEdit(string(cur))
	if err != nil {
		return false, ErrCustomUnreadable
	}
	if changed {
		w.core.DeclarePart(part)
		pt.SetBytes([]byte(next))
	}
	fixed, err := w.ensureCustomLinks(part)
	return changed || fixed, err
}

// CustomPart returns the name of the custom properties part: the target
// of the first custom-properties relationship of the package, whatever it
// is called, or docProps/custom.xml when no relationship names a part the
// package has.
func (w *Workspace) CustomPart() string {
	rels, err := w.pkg.Rels("/")
	if err != nil {
		return customPart
	}
	for _, rel := range rels.All() {
		if rel.External() || !ctypes.Is(rel.Type, ctypes.RelCustomProperties) {
			continue
		}
		if target, err := rels.TargetPart(rel); err == nil && w.pkg.Has(target) {
			return target
		}
	}
	return customPart
}

// ensureCustomLinks adds the package relationship and the Override of
// the existing custom properties part when either is missing, reporting
// whether it added one.
func (w *Workspace) ensureCustomLinks(part string) (bool, error) {
	added := false
	hasRel, err := w.hasCustomRel(part)
	if err != nil {
		return false, err
	}
	if !hasRel {
		if _, err := w.AddRel("/", ctypes.RelCustomProperties, customTarget); err != nil {
			return false, err
		}
		added = true
	}
	ct, err := w.pkg.ContentTypes()
	if err != nil {
		return added, err
	}
	if _, ok := ct.Override(part); !ok {
		w.core.DeclarePart(opc.ContentTypesName)
		if err := ct.SetOverride(part, ctypes.CTCustomProperties); err != nil {
			return added, err
		}
		added = true
	}
	return added, nil
}

// hasCustomRel reports whether the package has a custom-properties
// relationship whose target is part.
func (w *Workspace) hasCustomRel(part string) (bool, error) {
	rels, err := w.pkg.Rels("/")
	if err != nil {
		return false, err
	}
	for _, rel := range rels.All() {
		if rel.External() || !ctypes.Is(rel.Type, ctypes.RelCustomProperties) {
			continue
		}
		if target, err := rels.TargetPart(rel); err == nil && opc.PartKey(target) == opc.PartKey(part) {
			return true, nil
		}
	}
	return false, nil
}

// recalcProperty returns a RecalcDocument property element, its name
// under the qualifier ns ("" or a prefix and its colon), with pid and
// the value element trueValue(vt, declare) gives.
func recalcProperty(ns string, pid int, vt string, declare bool) string {
	return `<` + ns + `property fmtid="` + customFMTID + `" pid="` + strconv.Itoa(pid) + `" name="RecalcDocument">` + trueValue(vt, declare) + `</` + ns + `property>`
}

// trueValue returns the value element <vt:bool>true</vt:bool> with the
// prefix vt ("" for "vt"). With declare, the element binds the prefix
// to the value types namespace itself: the root of the part does not
// (Lucidchart writes a bare Properties root, corpus apache-poi
// github260.vsdx), and the value element is the only element vsdx
// writes that uses it.
func trueValue(vt string, declare bool) string {
	if vt == "" {
		vt = "vt"
	}
	decl := ""
	if declare {
		decl = ` xmlns:` + vt + `="` + customVTNS + `"`
	}
	return `<` + vt + `:bool` + decl + `>true</` + vt + `:bool>`
}

// recalcEdit returns src with RecalcDocument true, and whether it
// changed, by one token walk (xmlscan) and xmlscan.Apply. src that is
// not a Properties part, or that does not lex, is an error.
func recalcEdit(src string) (string, bool, error) {
	var (
		depth, maxPID      = 0, 1
		inRecalc           = false
		rootEnd            = -1
		sawRoot            = false
		valStart, valEnd   = -1, -1
		valText, ns        string
		inValue, foundProp bool
	)
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return "", false, err
		}
		switch t.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			local := t.Local(src)
			if depth == 0 {
				if local != "Properties" {
					return "", false, errors.New("not a Properties part")
				}
				sawRoot = true
				ns = strings.TrimSuffix(t.Name(src), local)
			}
			if depth == 1 && local == "property" {
				if a, ok := xmlscan.FindAttr(src, t, "pid"); ok {
					if n, err := strconv.Atoi(a.Value(src)); err == nil && n > maxPID {
						maxPID = n
					}
				}
				name := ""
				if a, ok := xmlscan.FindAttr(src, t, "name"); ok {
					name = a.Value(src)
				}
				inRecalc = name == "RecalcDocument" && t.Kind == xmlscan.StartTag
				if inRecalc {
					foundProp = true
				}
			}
			if depth == 2 && inRecalc && t.Kind == xmlscan.StartTag {
				inValue = true
				valStart, valEnd = t.Start, -1
			}
			if t.Kind == xmlscan.StartTag {
				depth++
			}
		case xmlscan.EndTag:
			depth--
			if depth == 2 && inValue {
				valEnd = t.End
				inValue = false
			}
			if depth == 1 {
				inRecalc = false
			}
			if depth == 0 {
				rootEnd = t.Start
			}
		case xmlscan.Text:
			if inValue {
				valText += src[t.Start:t.End]
			}
		}
		i = t.End
	}
	if !sawRoot || rootEnd < 0 {
		return "", false, errors.New("no Properties element")
	}
	prefix, bound := vtPrefix(src)
	if foundProp {
		if valStart >= 0 && valEnd > valStart && xmlscan.DecodeText(valText) == "true" && isBoolElement(src, valStart, prefix) {
			return src, false, nil
		}
		if valStart < 0 || valEnd < 0 {
			return "", false, errors.New("RecalcDocument has no value element")
		}
		out, err := xmlscan.Apply(src, []xmlscan.Edit{{Start: valStart, End: valEnd, Text: trueValue(prefix, !bound)}})
		return out, err == nil, err
	}
	out, err := xmlscan.Apply(src, []xmlscan.Edit{{Start: rootEnd, End: rootEnd, Text: recalcProperty(ns, maxPID+1, prefix, !bound)}})
	return out, err == nil, err
}

// vtPrefix returns the prefix the root element binds to the value types
// namespace and true, or "vt" and false when the root binds none (most
// corpus parts bind vt; Lucidchart's do not).
func vtPrefix(src string) (string, bool) {
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			break
		}
		if t.IsElement() {
			for a := range xmlscan.Attrs(src, t) {
				if name, ok := strings.CutPrefix(a.Name(src), "xmlns:"); ok && a.Value(src) == customVTNS {
					return name, true
				}
			}
			break
		}
		i = t.End
	}
	return "vt", false
}

// isBoolElement reports whether the element starting at start is
// <prefix:bool>.
func isBoolElement(src string, start int, prefix string) bool {
	t, err := xmlscan.Next(src, start)
	return err == nil && t.Name(src) == prefix+":bool"
}

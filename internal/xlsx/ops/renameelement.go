package ops

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The rename element kernel (chunk K16): pure.

// RenameElement rewrites one top-level worksheet element for sheet old
// becoming name (local its local name, xml its bytes): in
// conditionalFormatting the <formula> texts, in dataValidations the
// formula1/formula2 texts (RenameChecked; an *InvalidFormula for one it
// refuses), in hyperlinks each
// hyperlink@location of a link without a relationship (RenameText). Any other element is returned as it
// is. It returns the number of texts changed.
func RenameElement(local, xml, old, name string) (string, int, error) {
	if local != "conditionalFormatting" && local != "dataValidations" && local != "hyperlinks" {
		return xml, 0, nil
	}
	var edits []xmlscan.Edit
	if local == "hyperlinks" {
		v := &renameElementVisitor{src: xml, fn: func(text string) string { return formula.Rename(text, old, name) }}
		if err := tree.ScanString(xml, v); err != nil {
			return "", 0, err
		}
		edits = v.edits
	} else {
		var err error
		edits, err = elementFormulaEdits(local, xml, func(text string) (string, error) {
			out, ok := RenameChecked(text, old, name)
			if !ok {
				return "", &InvalidFormula{}
			}
			return out, nil
		})
		if err != nil {
			return "", 0, err
		}
	}
	if len(edits) == 0 {
		return xml, 0, nil
	}
	out, err := xmlscan.Apply(xml, edits)
	if err != nil {
		return "", 0, err
	}
	return out, len(edits), nil
}

// elementFormulaEdits returns the byte edits that fn (a formula text in,
// its rewrite out) makes to the formula texts of xml's
// conditionalFormatting or dataValidations elements. xml is either a
// run of sibling elements that starts with such an element (what
// Sheet.Element returns), or a wrapper (the caller's renameRoot) whose
// top-level children are such elements. FormulaTexts matches by local
// name, so namespace declarations do not matter; each element is
// walked with xmlscan and passed to it as its own substring, with its
// start offset added to the spans it yields. The rule index restarts
// per element and the rewrites do not use it.
func elementFormulaEdits(local, xml string, fn func(string) (string, error)) ([]xmlscan.Edit, error) {
	root, err := xmlscan.Next(xml, 0)
	if err != nil {
		return nil, err
	}
	if !root.IsElement() {
		return nil, fmt.Errorf("rename element: not an element")
	}
	if root.Local(xml) == local {
		return siblingFormulaEdits(local, xml, 0, len(xml), fn)
	}
	if root.Kind == xmlscan.EmptyTag {
		if root.End != len(xml) {
			return nil, fmt.Errorf("rename element: trailing content after root element")
		}
		return nil, nil
	}
	contentEnd, end, err := xmlscan.ElementEnd(xml, root)
	if err != nil {
		return nil, err
	}
	if end != len(xml) {
		return nil, fmt.Errorf("rename element: trailing content after root element")
	}
	return siblingFormulaEdits(local, xml, root.End, contentEnd, fn)
}

// siblingFormulaEdits returns fn's byte edits to the formula texts of
// the local elements among the sibling nodes of xml[from:to]: text,
// comments and other elements between them are skipped.
func siblingFormulaEdits(local, xml string, from, to int, fn func(string) (string, error)) ([]xmlscan.Edit, error) {
	var edits []xmlscan.Edit
	for i := from; i < to; {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return nil, err
		}
		switch t.Kind {
		case xmlscan.Comment, xmlscan.PI, xmlscan.CData, xmlscan.Text:
			i = t.End
		case xmlscan.StartTag, xmlscan.EmptyTag:
			end := t.End
			if t.Kind == xmlscan.StartTag {
				if _, end, err = xmlscan.ElementEnd(xml, t); err != nil {
					return nil, err
				}
			}
			if end > to {
				return nil, fmt.Errorf("rename element: element runs past its parent")
			}
			if t.Local(xml) == local {
				child, err := formulaEdits(local, xml[t.Start:end], t.Start, fn)
				if err != nil {
					return nil, err
				}
				edits = append(edits, child...)
			}
			i = end
		default:
			return nil, fmt.Errorf("rename element: unexpected markup")
		}
	}
	return edits, nil
}

// formulaEdits returns the byte edits fn makes to the formula texts
// sheet.FormulaTexts yields for one conditionalFormatting or
// dataValidations element child's bytes, offset by base.
func formulaEdits(local, child string, base int, fn func(string) (string, error)) ([]xmlscan.Edit, error) {
	var edits []xmlscan.Edit
	err := sheet.FormulaTexts(local, child, func(_, start, end int, text string) error {
		changed, err := fn(text)
		if err != nil {
			return err
		}
		if changed == text {
			return nil
		}
		edits = append(edits, xmlscan.Edit{Start: base + start, End: base + end, Text: sheet.EscapeFormula(child, start, changed)})
		return nil
	})
	if err != nil {
		return nil, err
	}
	return edits, nil
}

// renameElementVisitor collects the rewrites of a hyperlinks element
// scan: the hyperlink locations fn changes, as byte edits for
// xmlscan.Apply.
type renameElementVisitor struct {
	src string
	ns  tree.NSStack
	// fn is a location in, its rewrite out (formula.Rename).
	fn    func(string) string
	edits []xmlscan.Edit
}

// Start records the edit for a hyperlink node's location attribute
// whose decoded value fn changes, keeping the attribute's
// quote (a hyperlink with a relationship keeps its location, a place in
// the relationship's target): the replacement is xmlscan.EscapeAttr of the changed decoded
// value, at the raw span tree.Node.AttrSpan returns.
func (v *renameElementVisitor) Start(n *tree.Node) error {
	v.ns.Push(n)
	if n.Local() != "hyperlink" || linkRID(&v.ns, n) != "" {
		return nil
	}
	value, ok := n.Attr("location")
	if !ok {
		return nil
	}
	changed := v.fn(value)
	if changed == value {
		return nil
	}
	start, end, ok := n.AttrSpan("location")
	if !ok || start < 1 || start > len(v.src) {
		return fmt.Errorf("rename element: missing location attribute")
	}
	v.edits = append(v.edits, xmlscan.Edit{Start: start, End: end, Text: xmlscan.EscapeAttr(changed, v.src[start-1])})
	return nil
}

// linkRID returns the relationship id (r:id) of element n, its namespace
// scope pushed on ns; "" for none (a hyperlink inside the workbook).
func linkRID(ns *tree.NSStack, n *tree.Node) string {
	if id, ok := ns.AttrNS(n, sml.NSRel, "id"); ok {
		return id
	}
	id, _ := ns.AttrNS(n, sml.NSRelStrict, "id")
	return id
}

// End drops the element's namespace scope.
func (v *renameElementVisitor) End(_ *tree.Node) error {
	v.ns.Pop()
	return nil
}

// Leaf does nothing: hyperlink locations are read in Start.
func (v *renameElementVisitor) Leaf(_ *tree.Node) error {
	return nil
}

// linkRenames is what a rename did to one sheet's hyperlinks: the
// ranges (hyperlink@ref, parsed and normalised) of the links whose
// location it rewrote, in document order, and whether it rewrote the
// location of a link whose ref does not parse (read leaves that link
// out, so its sheet stands for it).
type linkRenames struct {
	areas    []formula.Range
	unparsed bool
}

// renamedLinks returns the linkRenames of xml, a worksheet's
// <hyperlinks> element as Sheet.Element gives it (decls the
// worksheet root's namespace declarations), for sheet old becoming
// name: the links whose location formula.Rename rewrites, as
// RenameElement's visitor decides. An element that ReadHyperlinks cannot
// read as one hyperlinks element (RenameElement has rewritten it all
// the same) is unparsed: its sheet stands for its links.
func renamedLinks(xml, decls, old, name string) linkRenames {
	list, err := sheet.ReadHyperlinks(xml, decls)
	if err != nil {
		return linkRenames{unparsed: true}
	}
	var out linkRenames
	for _, h := range list.Links {
		if h.RID != "" || h.Location == "" || formula.Rename(h.Location, old, name) == h.Location {
			continue
		}
		if !h.AreaOK {
			out.unparsed = true
			continue
		}
		out.areas = append(out.areas, h.Area)
	}
	return out
}

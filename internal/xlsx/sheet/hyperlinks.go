package sheet

import (
	"errors"
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Hyperlink is one <hyperlink> of a worksheet's <hyperlinks> element,
// its attributes decoded (CT_Hyperlink: ref, r:id, location, tooltip,
// display; nothing else is defined).
type Hyperlink struct {
	// Ref is hyperlink@ref as stored; Area is it parsed
	// (formula.ParseArea, normalised) and AreaOK whether it parsed.
	Ref    string
	Area   formula.Range
	AreaOK bool
	// RID is the r:id attribute (the relationships namespace of either
	// flavour, found by namespace, not by prefix); "" when absent.
	RID string
	// Location, Display and Tooltip are the attributes, "" when absent.
	Location, Display, Tooltip string
	// Start and End are the element's byte span in the xml Hyperlinks
	// read (0 in an Index).
	Start, End int
}

// hyperlinkOf reads the attributes of a <hyperlink> start tag n, its
// namespace scope pushed on ns.
func hyperlinkOf(ns *tree.NSStack, n *tree.Node) Hyperlink {
	var h Hyperlink
	h.Ref, _ = n.Attr("ref")
	h.Area, h.AreaOK = formula.ParseArea(h.Ref)
	if v, ok := ns.AttrNS(n, sml.NSRel, "id"); ok {
		h.RID = v
	} else if v, ok := ns.AttrNS(n, sml.NSRelStrict, "id"); ok {
		h.RID = v
	}
	h.Location, _ = n.Attr("location")
	h.Display, _ = n.Attr("display")
	h.Tooltip, _ = n.Attr("tooltip")
	return h
}

// Hyperlinks returns the worksheet's hyperlinks in document order
// (hyperlinks/hyperlink in either main namespace; other children are
// skipped).
func (ix *Index) Hyperlinks() []Hyperlink { return ix.hyperlinks }

// HyperlinkList is a <hyperlinks> element read by ReadHyperlinks: where
// its content ends (the start of its end tag; the end of the element for
// a self-closing one, which then has no content) and its hyperlinks.
type HyperlinkList struct {
	ContentEnd int
	// Empty is true for a self-closing <hyperlinks/>.
	Empty bool
	Links []Hyperlink
}

// ReadHyperlinks reads xml, one <hyperlinks> element of a worksheet as
// edit.Sheet.Element gives it, in the scope of decls (the worksheet
// root's namespace declarations as written, " xmlns=... xmlns:r=..."),
// so that an r:id whose prefix the root declares resolves. Spans are
// offsets into xml. Errors: xml that is not one well-formed element, a
// root other than hyperlinks, or a child of it other than hyperlink.
func ReadHyperlinks(xml, decls string) (HyperlinkList, error) {
	head := "<w" + decls + ">"
	v := &linkVisitor{base: len(head)}
	if err := tree.ScanString(head+xml+"</w>", v); err != nil {
		return HyperlinkList{}, err
	}
	if v.err != nil {
		return HyperlinkList{}, v.err
	}
	if v.roots != 1 {
		return HyperlinkList{}, errors.New("sheet: not one hyperlinks element")
	}
	return v.list, nil
}

// linkVisitor is ReadHyperlinks' scan: the wrapper at depth 1, the
// hyperlinks element at depth 2, its hyperlink children at depth 3.
type linkVisitor struct {
	ns    tree.NSStack
	depth int
	base  int
	roots int
	cur   Hyperlink
	list  HyperlinkList
	err   error
}

// Start records the hyperlinks root and reads each hyperlink's
// attributes.
func (v *linkVisitor) Start(n *tree.Node) error {
	v.ns.Push(n)
	v.depth++
	switch v.depth {
	case 2:
		v.roots++
		if n.Local() != "hyperlinks" {
			v.err = fmt.Errorf("sheet: %s is not a hyperlinks element", n.Local())
		}
	case 3:
		if n.Local() != "hyperlink" {
			v.err = fmt.Errorf("sheet: unexpected hyperlinks child %s", n.Local())
		}
		v.cur = hyperlinkOf(&v.ns, n)
	}
	return nil
}

// End records a hyperlink's span and the root's content end.
func (v *linkVisitor) End(n *tree.Node) error {
	start, end, _ := n.Span()
	switch v.depth {
	case 2:
		et := n.EndTag()
		v.list.Empty = et == nil
		v.list.ContentEnd = end - v.base - len(et)
	case 3:
		v.cur.Start, v.cur.End = start-v.base, end-v.base
		v.list.Links = append(v.list.Links, v.cur)
	}
	v.depth--
	v.ns.Pop()
	return nil
}

// Leaf ignores text and comments: only elements matter.
func (v *linkVisitor) Leaf(*tree.Node) error { return nil }

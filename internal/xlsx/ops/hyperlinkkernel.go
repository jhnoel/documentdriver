package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The hyperlink kernel: pure over a <hyperlinks> element's bytes and
// its sheet.ReadHyperlinks list.

// LinkSpec is one <hyperlink> to write: Ref its range as the sheet
// stores it ("A1", "B2:C3"), RID its relationship id, and Location,
// Display and Tooltip its attributes; "" leaves an attribute out.
type LinkSpec struct {
	Ref, RID, Location, Display, Tooltip string
}

// LinkElement returns spec as a <hyperlink> element in the sheet's
// element prefix p ("" or "x:"), its attributes in the schema's order
// (ref, r:id, location, tooltip, display) and escaped. relPrefix is the
// prefix bound to relNS (the sheet's relationships namespace) where the
// element goes; "" when none is, and the element then declares
// xmlns:r itself, as some writers do. With wrap, the element is
// returned inside a new <hyperlinks> element of its own.
func LinkElement(p, relPrefix, relNS string, spec LinkSpec, wrap bool) (string, error) {
	var w splice.Writer
	if wrap {
		w.Start(p + "hyperlinks")
	}
	w.Start(p + "hyperlink")
	if spec.RID != "" && relPrefix == "" {
		relPrefix = "r"
		w.Attr("xmlns:r", relNS)
	}
	w.Attr("ref", spec.Ref)
	for _, a := range [][2]string{{relPrefix + ":id", spec.RID}, {"location", spec.Location}, {"tooltip", spec.Tooltip}, {"display", spec.Display}} {
		if a[1] != "" {
			w.Attr(a[0], a[1])
		}
	}
	w.End()
	if wrap {
		w.End()
	}
	return w.String()
}

// RelPrefix returns the prefix the start tags tags (in scope order,
// outermost first; each a whole start tag or "<w"+declarations+">")
// bind to a relationships namespace (sml.IsRel) last, and that
// namespace; "" and sml.NSRel when none does.
func RelPrefix(tags ...string) (prefix, ns string) {
	ns = sml.NSRel
	for _, tag := range tags {
		t, err := xmlscan.Next(tag, 0)
		if err != nil || !t.IsElement() {
			continue
		}
		for a := range xmlscan.Attrs(tag, t) {
			name := a.Name(tag)
			if len(name) > len("xmlns:") && name[:len("xmlns:")] == "xmlns:" && sml.IsRel(a.Value(tag)) {
				prefix, ns = name[len("xmlns:"):], a.Value(tag)
			}
		}
	}
	return prefix, ns
}

// LinksInside returns the indexes of links whose range lies inside rows
// r1..r2, columns c1..c2 of sheet, in order. A link whose range
// intersects the rectangle without lying inside it is a Rejection
// (operation_failed at at, detail its range): Excel keeps one hyperlink
// per cell, and the tool does not cut one. A link whose range does not
// parse is left alone (a defect the input had; contract section 10).
func LinksInside(links []sheet.Hyperlink, sheetName string, r1, c1, r2, c2 int) ([]int, error) {
	var in []int
	for i, h := range links {
		if !h.AreaOK {
			continue
		}
		a, b, c, d := h.Area.Bounds()
		if a > r2 || c < r1 || b > c2 || d < c1 {
			continue
		}
		if a < r1 || c > r2 || b < c1 || d > c2 {
			return nil, &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the range cuts a hyperlink: give a range that holds it whole, or none of it", Detail: model.Area(sheetName, a, b, c, d)}
		}
		in = append(in, i)
	}
	return in, nil
}

// SpliceLinks returns the <hyperlinks> element xml (as
// edit.Sheet.Element gives it, "" for none; list is its
// sheet.ReadHyperlinks) with the links at the indexes remove taken out
// and add (a <hyperlink> element, "" for none) put in: where the first
// removed link was, or after the last link when none is removed. When
// xml is "" or a self-closing <hyperlinks/> (which holds nothing),
// the result is wrapped (add inside a <hyperlinks> element of its own,
// LinkElement with wrap). The result is "" when no link is left; the
// bytes of every other link and of the element's own tags are kept.
func SpliceLinks(xml string, list sheet.HyperlinkList, remove []int, add, wrapped string) (string, error) {
	if xml == "" || list.Empty {
		if add == "" {
			return "", nil
		}
		return wrapped, nil
	}
	if len(remove) == len(list.Links) && add == "" {
		return "", nil
	}
	edits := make([]xmlscan.Edit, 0, len(remove)+1)
	for k, i := range remove {
		text := ""
		if k == 0 {
			text, add = add, ""
		}
		edits = append(edits, xmlscan.Edit{Start: list.Links[i].Start, End: list.Links[i].End, Text: text})
	}
	if add != "" {
		edits = append(edits, xmlscan.Edit{Start: list.ContentEnd, End: list.ContentEnd, Text: add})
	}
	return xmlscan.Apply(xml, edits)
}

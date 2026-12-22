package sheet

import (
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// A sheet's legacy VML drawing (xl/drawings/vmlDrawingN.vml), as Excel
// writes it for notes and form controls (corpus: closedxml
// CommentAndButton.xlsx, a note and a button in one part; apache-poi
// 45544.xlsx): an <xml> root holding o:shapelayout (its o:idmap gives
// the blocks of 1024 shape ids the part uses), v:shapetype definitions
// and one v:shape per object, each with x:ClientData whose ObjectType
// says what it is ("Note" for a comment, with x:Row and x:Column, 0-based,
// naming its cell). VML as Excel writes it is not always well-formed XML
// (an unclosed <br>: apache-poi BrNotClosed.xlsx); ReadVML refuses such a
// part, so the tool edits only VML it can scan as XML.

// VMLShape is one top-level element of a VML drawing other than
// o:shapelayout and v:shapetype.
type VMLShape struct {
	// Start and End are its byte span.
	Start, End int
	// Note is true for a shape whose x:ClientData has ObjectType Note;
	// Row and Col are its x:Row and x:Column plus one (1-based, as a
	// Comment's), CellOK whether both parsed.
	Note     bool
	Row, Col int
	CellOK   bool
	// Type is the shape's type attribute ("#_x0000_t202"), "" when
	// absent.
	Type string
}

// VML is a VML drawing read by ReadVML. Offsets are into its text.
type VML struct {
	// V, O and X are the prefixes the root declares for the VML, Office
	// and Excel namespaces ("" when it declares none).
	V, O, X string
	// ContentEnd is the start of the root's end tag, where a new shape
	// goes.
	ContentEnd int
	// IDMap are the o:idmap data blocks; MaxShapeID is the largest N
	// of the shape ids _x0000_sN (0 for none).
	IDMap      []int
	MaxShapeID int
	// OtherIDs are the N of the other ids of that form: those of shapes
	// inside a group and of o:spid attributes, which name a shape whose
	// id attribute is its name.
	OtherIDs []int
	// NoteType is true when a v:shapetype has id _x0000_t202 (the
	// text-box type Excel's notes use); NoteTypeStart and NoteTypeEnd
	// are the first such element's span.
	NoteType                   bool
	NoteTypeStart, NoteTypeEnd int
	// Shapes are the root's other children, in order.
	Shapes []VMLShape
}

// Note returns the index of the note shape on cell (row, col)
// (1-based), or -1; n counts the note shapes on it.
func (m *VML) Note(row, col int) (i, n int) {
	i = -1
	for k, s := range m.Shapes {
		if s.Note && s.CellOK && s.Row == row && s.Col == col {
			if i < 0 {
				i = k
			}
			n++
		}
	}
	return i, n
}

// ReadVML reads xml, a VML drawing. Errors: xml that is not well-formed
// XML, a root other than an unprefixed xml element (or a self-closing
// one), an o:idmap whose data is not a list of numbers, or a note shape
// whose x:Row or x:Column is not a number.
func ReadVML(xml string) (VML, error) {
	v := &vmlVisitor{}
	if err := tree.ScanString(xml, v); err != nil {
		return VML{}, err
	}
	if v.err != nil {
		return VML{}, v.err
	}
	if !v.root {
		return VML{}, errors.New("sheet: the VML drawing has no xml root")
	}
	return v.m, nil
}

// vmlVisitor is ReadVML's scan.
type vmlVisitor struct {
	ns    tree.NSStack
	depth int
	root  bool
	m     VML
	// cur is the top-level shape being read; client the depth of its
	// note ClientData (0 outside one); field the x:Row or x:Column being
	// read.
	cur    VMLShape
	client int
	field  string
	text   strings.Builder
	row    string
	col    string
	// noteType is set from the note type's start to its end.
	noteType bool
	err      error
}

// Start reads the root's declarations, idmap, shapetypes and shapes.
func (v *vmlVisitor) Start(n *tree.Node) error {
	v.ns.Push(n)
	v.depth++
	space := v.ns.Space(n)
	local := n.Local()
	v.otherIDs(n)
	switch {
	case v.depth == 1:
		if n.Prefix() != "" || local != "xml" {
			v.err = errors.New("sheet: the VML drawing's root is not an xml element")
			return nil
		}
		v.root = true
		n.Declarations(func(prefix, uri string) {
			switch uri {
			case sml.NSVML:
				v.m.V = prefix
			case sml.NSVMLOffice:
				v.m.O = prefix
			case sml.NSVMLExcel:
				v.m.X = prefix
			}
		})
	case space == sml.NSVMLOffice && local == "idmap":
		data, _ := attrIn(&v.ns, n, sml.NSVML, "data")
		for _, f := range strings.FieldsFunc(data, func(r rune) bool { return r == ',' || r == ' ' }) {
			k, err := strconv.Atoi(f)
			if err != nil || k < 0 {
				v.err = fmt.Errorf("sheet: VML idmap data %q", data)
				return nil
			}
			v.m.IDMap = append(v.m.IDMap, k)
		}
	case v.depth == 2 && space == sml.NSVML && local == "shapetype":
		if id, _ := n.Attr("id"); id == "_x0000_t202" && !v.m.NoteType {
			v.m.NoteType, v.noteType = true, true
		}
	case v.depth == 2 && !(space == sml.NSVMLOffice && local == "shapelayout"):
		v.cur = VMLShape{}
		v.cur.Type, _ = n.Attr("type")
		v.row, v.col = "", ""
		if id, ok := n.Attr("id"); ok {
			if k, ok := shapeNumber(id); ok {
				v.m.MaxShapeID = max(v.m.MaxShapeID, k)
			}
		}
	case v.depth > 2 && space == sml.NSVMLExcel && local == "ClientData":
		if t, _ := n.Attr("ObjectType"); t == "Note" {
			v.cur.Note, v.client = true, v.depth
		}
	case v.client > 0 && v.depth == v.client+1 && space == sml.NSVMLExcel && (local == "Row" || local == "Column"):
		v.field = local
		v.text.Reset()
	}
	return nil
}

// otherIDs records the shape numbers of n that Start's shape case does
// not: its o:spid, and its id when it is inside a shape or group.
func (v *vmlVisitor) otherIDs(n *tree.Node) {
	if spid, ok := v.ns.AttrNS(n, sml.NSVMLOffice, "spid"); ok {
		if k, ok := shapeNumber(spid); ok {
			v.m.OtherIDs = append(v.m.OtherIDs, k)
		}
	}
	if v.depth > 2 {
		if id, ok := n.Attr("id"); ok {
			if k, ok := shapeNumber(id); ok {
				v.m.OtherIDs = append(v.m.OtherIDs, k)
			}
		}
	}
}

// shapeNumber returns the N of a shape id _x0000_sN.
func shapeNumber(id string) (int, bool) {
	s, ok := strings.CutPrefix(id, "_x0000_s")
	if !ok {
		return 0, false
	}
	k, err := strconv.Atoi(s)
	return k, err == nil
}

// attrIn returns the attribute local of n in namespace uri, or an
// unprefixed one of that name.
func attrIn(ns *tree.NSStack, n *tree.Node, uri, local string) (string, bool) {
	if s, ok := ns.AttrNS(n, uri, local); ok {
		return s, true
	}
	return n.Attr(local)
}

// End records a shape and a note's row and column.
func (v *vmlVisitor) End(n *tree.Node) error {
	switch {
	case v.field != "" && v.depth == v.client+1:
		if v.field == "Row" {
			v.row = strings.TrimSpace(v.text.String())
		} else {
			v.col = strings.TrimSpace(v.text.String())
		}
		v.field = ""
	case v.depth == v.client:
		v.client = 0
	case v.depth == 2 && v.root:
		local := n.Local()
		space := v.ns.Space(n)
		if space == sml.NSVML && local == "shapetype" {
			if v.noteType {
				v.m.NoteTypeStart, v.m.NoteTypeEnd, _ = n.Span()
				v.noteType = false
			}
			break
		}
		if space == sml.NSVMLOffice && local == "shapelayout" {
			break
		}
		v.cur.Start, v.cur.End, _ = n.Span()
		if v.cur.Note {
			r, errR := strconv.Atoi(v.row)
			c, errC := strconv.Atoi(v.col)
			if errR != nil || errC != nil || r < 0 || c < 0 {
				v.err = fmt.Errorf("sheet: a VML note's row %q or column %q is not a number", v.row, v.col)
			} else {
				v.cur.Row, v.cur.Col, v.cur.CellOK = r+1, c+1, true
			}
		}
		v.m.Shapes = append(v.m.Shapes, v.cur)
	case v.depth == 1:
		_, end, _ := n.Span()
		et := n.EndTag()
		if et == nil {
			v.err = errors.New("sheet: the VML drawing's root is self-closing")
		}
		v.m.ContentEnd = end - len(et)
	}
	v.depth--
	v.ns.Pop()
	return nil
}

// Leaf collects x:Row and x:Column text.
func (v *vmlVisitor) Leaf(n *tree.Node) error {
	if v.field != "" && isText(n) {
		v.text.WriteString(n.Data())
	}
	return nil
}

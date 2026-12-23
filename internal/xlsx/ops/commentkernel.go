package ops

import (
	"errors"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The comment kernel: pure over a comments part's and a VML drawing's
// bytes and their sheet.ReadComments and sheet.ReadVML reads. What it
// writes is modelled on what Excel writes (corpus: apache-poi
// 45544.xlsx, comments and VML of Excel 2007; closedxml
// CommentAndButton.xlsx, a note beside a form button in one VML part).

// CommentElement returns a <comment> in prefix p ("" or "x:") on cell
// ref by author authorID, its text one <t> (xml:space preserve; the
// _xHHHH_ escape for characters XML cannot carry, sml.EscapeX).
func CommentElement(p, ref string, authorID int, text string) (string, error) {
	var w splice.Writer
	w.Start(p + "comment")
	w.Attr("ref", ref)
	w.Attr("authorId", strconv.Itoa(authorID))
	textElement(&w, p, text)
	w.End()
	return w.String()
}

// textElement writes a comment's <text> holding text.
func textElement(w *splice.Writer, p, text string) {
	w.Start(p + "text")
	w.Start(p + "t")
	w.Attr("xml:space", "preserve")
	w.Text(sml.EscapeX(text))
	w.End()
	w.End()
}

// NewComments returns a comments part in namespace ns with one author
// and one comment (CommentElement), as Excel lays one out.
func NewComments(ns, author, ref, text string) (string, error) {
	c, err := CommentElement("", ref, 0, text)
	if err != nil {
		return "", err
	}
	var w splice.Writer
	w.Start("author")
	w.Text(sml.EscapeX(author))
	w.End()
	a, err := w.String()
	if err != nil {
		return "", err
	}
	return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
		`<comments xmlns="` + xmlscan.EscapeAttr(ns, '"') + `"><authors>` + a + `</authors><commentList>` + c + `</commentList></comments>`, nil
}

// AuthorElement returns an <author> in prefix p holding name.
func AuthorElement(p, name string) (string, error) {
	var w splice.Writer
	w.Start(p + "author")
	w.Text(sml.EscapeX(name))
	w.End()
	return w.String()
}

// CommentsAdd returns the comments part xml (read as part) with comment
// (a CommentElement) put into the commentList in row-major order:
// before the first comment on a later cell (row, col), or last. When
// author is not "", that <author> is appended to the authors list.
// Self-closing lists are replaced by lists with content.
func CommentsAdd(xml string, part sheet.CommentsPart, row, col int, comment, author string) (string, error) {
	var edits []xmlscan.Edit
	if author != "" {
		if part.AuthorsEmpty {
			open, closing, err := tagPair(part.Prefix + "authors")
			if err != nil {
				return "", err
			}
			edits = append(edits, xmlscan.Edit{Start: part.AuthorsAt, End: part.AuthorsEnd, Text: open + author + closing})
		} else {
			edits = append(edits, xmlscan.Edit{Start: part.AuthorsAt, End: part.AuthorsAt, Text: author})
		}
	}
	if part.ListEmpty {
		open, closing, err := tagPair(part.Prefix + "commentList")
		if err != nil {
			return "", err
		}
		edits = append(edits, xmlscan.Edit{Start: part.ListAt, End: part.ListEnd, Text: open + comment + closing})
		return xmlscan.Apply(xml, edits)
	}
	at := part.ListAt
	for _, c := range part.Comments {
		if c.CellOK && (c.Row > row || c.Row == row && c.Col > col) {
			at = c.Start
			break
		}
	}
	edits = append(edits, xmlscan.Edit{Start: at, End: at, Text: comment})
	return xmlscan.Apply(xml, edits)
}

// CommentsSetText returns the comments part xml with comment i's <text>
// element (its first text child) replaced by one holding text, in that
// element's prefix; the comment's attributes and its other children
// (commentPr) are kept. A comment without a text child gets one, in the
// comment's prefix, as its first child.
func CommentsSetText(xml string, part sheet.CommentsPart, i int, text string) (string, error) {
	c := part.Comments[i]
	src := xml[c.Start:c.End]
	t, err := xmlscan.Next(src, 0)
	if err != nil || !t.IsElement() {
		return "", errors.New("ops: the comment's start tag does not lex")
	}
	name := t.Name(src)
	p := name[:len(name)-len(t.Local(src))]
	if t.Kind == xmlscan.EmptyTag {
		repl, err := textString(p, text)
		if err != nil {
			return "", err
		}
		_, closing, err := tagPair(name)
		if err != nil {
			return "", err
		}
		open := strings.TrimRight(src[:t.End-2], " \t\r\n") + ">"
		return xml[:c.Start] + open + repl + closing + xml[c.End:], nil
	}
	contentEnd, _, err := xmlscan.ElementEnd(src, t)
	if err != nil {
		return "", err
	}
	for k := t.End; k < contentEnd; {
		child, err := xmlscan.Next(src, k)
		if err != nil {
			return "", err
		}
		if !child.IsElement() {
			k = child.End
			continue
		}
		_, end, err := xmlscan.ElementEnd(src, child)
		if err != nil {
			return "", err
		}
		if child.Local(src) == "text" {
			q := child.Name(src)
			repl, err := textString(q[:len(q)-len("text")], text)
			if err != nil {
				return "", err
			}
			return xml[:c.Start+child.Start] + repl + xml[c.Start+end:], nil
		}
		k = end
	}
	repl, err := textString(p, text)
	if err != nil {
		return "", err
	}
	return xml[:c.Start+t.End] + repl + xml[c.Start+t.End:], nil
}

// tagPair returns the start and end tags of an element named name
// with no attributes, written by splice.Writer, for wrapping content
// that is already XML.
func tagPair(name string) (start, end string, err error) {
	var w splice.Writer
	w.Start(name)
	w.Text("x")
	w.End()
	s, err := w.String()
	if err != nil {
		return "", "", err
	}
	n := len(name) + 2
	return s[:n], s[n+1:], nil
}

// textString returns textElement's <text> in prefix p as a string.
func textString(p, text string) (string, error) {
	var w splice.Writer
	textElement(&w, p, text)
	return w.String()
}

// CommentsDelete returns the comments part xml with comment i taken
// out; with dropAuthor, the last <author> too (the deleted comment's,
// which no other comment names: no authorId shifts).
func CommentsDelete(xml string, part sheet.CommentsPart, i int, dropAuthor bool) (string, error) {
	c := part.Comments[i]
	edits := []xmlscan.Edit{}
	if dropAuthor {
		a := part.AuthorSpans[len(part.AuthorSpans)-1]
		edits = append(edits, xmlscan.Edit{Start: a[0], End: a[1]})
	}
	edits = append(edits, xmlscan.Edit{Start: c.Start, End: c.End})
	return xmlscan.Apply(xml, edits)
}

// AuthorUnused reports whether comment i's author is the last of the
// authors list and no other comment names it, so that deleting the
// comment may drop it.
func AuthorUnused(part sheet.CommentsPart, i int) bool {
	c := part.Comments[i]
	if !c.AuthorOK || c.AuthorID != len(part.Authors)-1 {
		return false
	}
	for j, o := range part.Comments {
		if j != i && (!o.AuthorOK || o.AuthorID == c.AuthorID) {
			return false
		}
	}
	return true
}

// The note shape's geometry. Excel anchors a new note one column to the
// right of its cell and one row up (x:Anchor: left column, offset, top
// row, offset, right column, offset, bottom row, offset; 0-based
// columns and rows, offsets in pixels), two columns wide and four rows
// high: apache-poi 45544.xlsx and 64759.xlsx, and closedxml
// CommentAndButton.xlsx ("1, 15, 0, 2, 3, 15, 4, 5" for a note on A1).
// Its size is Excel 2007's (45544.xlsx: width:96pt;height:55.5pt).
const (
	noteWidth, noteHeight = "96pt", "55.5pt"
	maxRow0, maxCol0      = 1048575, 16383
)

// NoteAnchor returns the x:Anchor text of a new note on cell (row, col)
// (1-based): Excel's placement, moved left or up where the grid ends.
func NoteAnchor(row, col int) string {
	c0, r0 := col-1, row-1
	left, right := c0+1, c0+3
	if right > maxCol0 {
		left, right = c0-3, c0-1
	}
	top := max(r0-1, 0)
	bottom := top + 4
	if bottom > maxRow0 {
		top, bottom = r0-4, r0
	}
	topOff, bottomOff := "10", "4"
	if r0 == 0 {
		topOff, bottomOff = "2", "5"
	}
	return strconv.Itoa(left) + ", 15, " + strconv.Itoa(top) + ", " + topOff + ", " + strconv.Itoa(right) + ", 15, " + strconv.Itoa(bottom) + ", " + bottomOff
}

// vmlPrefixes are the prefixes a note is written in: of the VML, Office
// and Excel namespaces, and whether the new elements declare them.
type vmlPrefixes struct {
	v, o, x string
	declare bool
}

// decls adds the three namespace declarations to the element w just
// opened, when p.declare.
func (p vmlPrefixes) decls(w *splice.Writer) {
	if p.declare {
		w.Attr("xmlns:"+p.v, sml.NSVML)
		w.Attr("xmlns:"+p.o, sml.NSVMLOffice)
		w.Attr("xmlns:"+p.x, sml.NSVMLExcel)
	}
}

// leaf writes the empty element name with attrs (name, value pairs).
func leaf(w *splice.Writer, name string, attrs ...string) {
	w.Start(name)
	for k := 0; k+1 < len(attrs); k += 2 {
		w.Attr(attrs[k], attrs[k+1])
	}
	w.End()
}

// textLeaf writes element name holding text.
func textLeaf(w *splice.Writer, name, text string) {
	w.Start(name)
	w.Text(text)
	w.End()
}

// noteShapeType writes the v:shapetype Excel's notes use (_x0000_t202,
// a text box), laid out as Excel writes it (45544.xlsx).
func noteShapeType(w *splice.Writer, p vmlPrefixes) {
	w.Start(p.v + ":shapetype")
	p.decls(w)
	w.Attr("id", "_x0000_t202")
	w.Attr("coordsize", "21600,21600")
	w.Attr(p.o+":spt", "202")
	w.Attr("path", "m,l,21600r21600,l21600,xe")
	w.Text("\n  ")
	leaf(w, p.v+":stroke", "joinstyle", "miter")
	w.Text("\n  ")
	leaf(w, p.v+":path", "gradientshapeok", "t", p.o+":connecttype", "rect")
	w.Text("\n ")
	w.End()
}

// noteShape writes the v:shape of a hidden note on cell (row, col)
// (1-based) with shape id _x0000_s<id> and z-index z, as Excel 2007
// writes one (45544.xlsx) without the margins of its style, which Excel
// derives from column widths the tool does not compute (x:Anchor
// places the note). The empty text box div is written self-closed (as
// openpyxl's vba-comments-saved.xlsm has it).
func noteShape(w *splice.Writer, p vmlPrefixes, id, z, row, col int) {
	w.Start(p.v + ":shape")
	p.decls(w)
	w.Attr("id", "_x0000_s"+strconv.Itoa(id))
	w.Attr("type", "#_x0000_t202")
	w.Attr("style", "position:absolute;width:"+noteWidth+";height:"+noteHeight+";z-index:"+strconv.Itoa(z)+";visibility:hidden")
	w.Attr("fillcolor", "#ffffe1")
	w.Attr(p.o+":insetmode", "auto")
	w.Text("\n  ")
	leaf(w, p.v+":fill", "color2", "#ffffe1")
	w.Text("\n  ")
	leaf(w, p.v+":shadow", "on", "t", "color", "black", "obscured", "t")
	w.Text("\n  ")
	leaf(w, p.v+":path", p.o+":connecttype", "none")
	w.Text("\n  ")
	w.Start(p.v + ":textbox")
	w.Attr("style", "mso-direction-alt:auto")
	w.Text("\n   ")
	leaf(w, "div", "style", "text-align:left")
	w.Text("\n  ")
	w.End()
	w.Text("\n  ")
	w.Start(p.x + ":ClientData")
	w.Attr("ObjectType", "Note")
	w.Text("\n   ")
	leaf(w, p.x+":MoveWithCells")
	w.Text("\n   ")
	leaf(w, p.x+":SizeWithCells")
	w.Text("\n   ")
	textLeaf(w, p.x+":Anchor", "\n    "+NoteAnchor(row, col))
	w.Text("\n   ")
	textLeaf(w, p.x+":AutoFill", "False")
	w.Text("\n   ")
	textLeaf(w, p.x+":Row", strconv.Itoa(row-1))
	w.Text("\n   ")
	textLeaf(w, p.x+":Column", strconv.Itoa(col-1))
	w.Text("\n  ")
	w.End()
	w.Text("\n ")
	w.End()
}

// NewVML returns a VML drawing with id block idmap holding the note
// shape of cell (row, col), as Excel lays one out (45544.xlsx).
func NewVML(idmap, row, col int) (string, error) {
	p := vmlPrefixes{v: "v", o: "o", x: "x", declare: true}
	var w splice.Writer
	w.Start("xml")
	p.decls(&w)
	w.Text("\n ")
	w.Start("o:shapelayout")
	w.Attr("v:ext", "edit")
	w.Text("\n  ")
	leaf(&w, "o:idmap", "v:ext", "edit", "data", strconv.Itoa(idmap))
	w.Text("\n ")
	w.End()
	p.declare = false
	noteShapeType(&w, p)
	noteShape(&w, p, idmap*1024+1, 1, row, col)
	w.End()
	return w.String()
}

// VMLAddNote returns the VML drawing xml (read as m) with a note shape
// for cell (row, col) appended (and the note shape type before it when
// the drawing has none). The shape id is one past the largest the
// drawing uses, or the first of its first id block (1025 without one),
// moved past the ids its grouped and named shapes have (VML.OtherIDs);
// an id outside the drawing's id blocks is an error (the caller
// refuses). A drawing whose root does not declare the VML, Office and
// Excel namespaces (ClosedXML declares them on each shape: corpus
// closedxml AddingComments.xlsx) gets them declared on the new
// elements, as that drawing does.
func VMLAddNote(xml string, m sheet.VML, row, col, fresh int) (string, error) {
	p := vmlPrefixes{v: m.V, o: m.O, x: m.X}
	if p.v == "" || p.o == "" || p.x == "" {
		p = vmlPrefixes{v: "v", o: "o", x: "x", declare: true}
	}
	id := m.MaxShapeID + 1
	switch {
	case len(m.IDMap) == 0:
		id = max(id, fresh)
	case m.MaxShapeID == 0:
		id = m.IDMap[0]*1024 + 1
	}
	taken := map[int]bool{}
	for _, k := range m.OtherIDs {
		taken[k] = true
	}
	for taken[id] {
		id++
	}
	in := len(m.IDMap) == 0
	for _, b := range m.IDMap {
		in = in || id >= b*1024 && id < (b+1)*1024
	}
	if !in {
		return "", errors.New("the VML drawing has no free shape id in its id blocks")
	}
	var w splice.Writer
	if !m.NoteType {
		noteShapeType(&w, p)
	}
	noteShape(&w, p, id, len(m.Shapes)+1, row, col)
	add, err := w.String()
	if err != nil {
		return "", err
	}
	return xml[:m.ContentEnd] + add + xml[m.ContentEnd:], nil
}

// VMLDeleteNotes returns the VML drawing xml (read as m) with every
// note shape on cell (row, col) taken out, and how many went. When no
// shape left is of the note type (#_x0000_t202), its v:shapetype goes
// too, so that a note added and deleted leaves the drawing as it was.
func VMLDeleteNotes(xml string, m sheet.VML, row, col int) (string, int, error) {
	var edits []xmlscan.Edit
	typed := 0
	for _, s := range m.Shapes {
		switch {
		case s.Note && s.CellOK && s.Row == row && s.Col == col:
			edits = append(edits, xmlscan.Edit{Start: s.Start, End: s.End})
		case s.Type == "#_x0000_t202":
			typed++
		}
	}
	if len(edits) == 0 {
		return xml, 0, nil
	}
	n := len(edits)
	if m.NoteType && typed == 0 {
		edits = append(edits, xmlscan.Edit{Start: m.NoteTypeStart, End: m.NoteTypeEnd})
	}
	out, err := xmlscan.Apply(xml, edits)
	return out, n, err
}

// VMLIDBlocks returns the o:idmap data blocks of a VML drawing, read as
// tokens (xmlscan) so that a drawing that is not well-formed XML (an
// unclosed <br>) still gives its blocks. A data value that is not a
// list of numbers, or a token that does not lex, is an error.
func VMLIDBlocks(xml string) ([]int, error) {
	var out []int
	for i := 0; i < len(xml); {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return nil, err
		}
		if t.IsElement() && t.Local(xml) == "idmap" {
			if a, ok := xmlscan.FindAttr(xml, t, "data"); ok {
				data := a.Value(xml)
				for _, f := range strings.FieldsFunc(data, func(r rune) bool { return r == ',' || r == ' ' }) {
					k, err := strconv.Atoi(f)
					if err != nil || k < 0 {
						return nil, errors.New("ops: VML idmap data " + strconv.Quote(data))
					}
					out = append(out, k)
				}
			}
		}
		i = t.End
	}
	return out, nil
}

// CommentRef is the ref a comment on cell (row, col) stores ("B2").
func CommentRef(row, col int) string {
	return formula.Cell{Row: row, Col: col}.String()
}

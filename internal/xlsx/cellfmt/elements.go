// Package cellfmt derives a cell's format, as range.format writes it and
// read --detail styles shows it, from the styles part's lists as stored
// (the bytes of each numFmt, font, fill, border and cellXfs xf). It is
// pure: strings in, values out, no tree and no I/O. The edit layer's
// style kernel and the read side both use it, so what read shows is
// what range.format takes.
package cellfmt

import (
	"errors"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// ErrSyntax is returned when a style element's bytes are not a run of
// whole elements.
var ErrSyntax = errors.New("cellfmt: the style element does not lex")

// Children splits s, an element's inner bytes, into its direct child
// nodes (elements whole, text and comments as they are), without
// interpreting them.
func Children(s string) ([]string, error) {
	var out []string
	for i := 0; i < len(s); {
		t, err := xmlscan.Next(s, i)
		if err != nil {
			return nil, ErrSyntax
		}
		end := t.End
		switch {
		case t.IsElement():
			_, end, err = xmlscan.ElementEnd(s, t)
			if err != nil {
				return nil, ErrSyntax
			}
		case t.Kind == xmlscan.EndTag:
			return nil, ErrSyntax
		}
		out = append(out, s[i:end])
		i = end
	}
	return out, nil
}

// ChildName returns the local name of the element that begins s ("" when
// it does not).
func ChildName(s string) string {
	t, err := xmlscan.Next(s, 0)
	if err != nil || !t.IsElement() {
		return ""
	}
	return t.Local(s)
}

// element is one whole style element: its local name, its start tag and
// its inner bytes.
type element struct {
	src   string
	tok   xmlscan.Token
	local string
	inner string
}

// parse reads s as one whole element.
func parse(s string) (element, error) {
	tok, err := xmlscan.Next(s, 0)
	if err != nil || !tok.IsElement() {
		return element{}, ErrSyntax
	}
	contentEnd, end, err := xmlscan.ElementEnd(s, tok)
	if err != nil || end != len(s) {
		return element{}, ErrSyntax
	}
	e := element{src: s, tok: tok, local: tok.Local(s)}
	if tok.Kind == xmlscan.StartTag {
		e.inner = s[tok.End:contentEnd]
	}
	return e, nil
}

// attr returns the decoded value of the element's attribute name.
func (e element) attr(name string) (string, bool) {
	a, ok := xmlscan.FindAttr(e.src, e.tok, name)
	if !ok {
		return "", false
	}
	return a.Value(e.src), true
}

// children returns the element's direct child elements, parsed; text
// and comments between them are skipped.
func (e element) children() ([]element, error) {
	nodes, err := Children(e.inner)
	if err != nil {
		return nil, err
	}
	var out []element
	for _, n := range nodes {
		if ChildName(n) == "" {
			continue
		}
		c, err := parse(n)
		if err != nil {
			return nil, err
		}
		out = append(out, c)
	}
	return out, nil
}

// ReadLists returns the lists of a parsed styles part's root
// (<styleSheet>): numFmts/numFmt by numFmtId (one that does not parse as
// an unsigned 32-bit id is left out; a later one with the same id wins,
// as Excel reads it) and the stored bytes of each fonts/font,
// fills/fill, borders/border, cellXfs/xf (each entry of sml.Entries,
// an mc:AlternateContent its Fallback's members; Ambiguous names a list
// whose entries cannot be indexed) and dxfs/dxf, in order. Elements in
// other namespaces are ignored (but a dxfs list holding any sets
// DxfsOther and lists no dxf); both main namespaces are read, and
// Strict says which.
func ReadLists(root *tree.Node) Lists {
	l := Lists{NumFmts: map[int]string{}, Strict: root.Space() == sml.NSStrict}
	if c := sml.MainChild(root, "numFmts"); c != nil {
		for n := range c.ElementsSeq() {
			if !sml.IsMain(n.Space()) || n.Local() != "numFmt" {
				continue
			}
			text, _ := n.Attr("numFmtId")
			id, err := strconv.ParseUint(text, 10, 32)
			if err != nil {
				continue
			}
			l.NumFmts[int(id)], _ = n.Attr("formatCode")
		}
	}
	l.Fonts = l.memberBytes(root, "fonts", "font")
	l.Fills = l.memberBytes(root, "fills", "fill")
	l.Borders = l.memberBytes(root, "borders", "border")
	l.XFs = l.memberBytes(root, "cellXfs", "xf")
	l.Dxfs = memberDxfs(root)
	if c := sml.MainChild(root, "dxfs"); c != nil {
		for n := range c.ElementsSeq() {
			if !sml.IsMain(n.Space()) || n.Local() != "dxf" {
				l.Dxfs, l.DxfsOther = nil, true
				break
			}
		}
	}
	return l
}

// memberBytes returns the stored bytes of each entry of root's
// container child, in index order (sml.Entries: an mc:AlternateContent
// is its Fallback's members). When the entries cannot be indexed it
// names the container in l.Ambiguous (the first such) and returns the
// entries before the AlternateContent.
func (l *Lists) memberBytes(root *tree.Node, container, member string) []string {
	c := sml.MainChild(root, container)
	if c == nil {
		return nil
	}
	nodes, ok := sml.Entries(c, member)
	if !ok && l.Ambiguous == "" {
		l.Ambiguous = container
	}
	out := make([]string, 0, len(nodes))
	for _, n := range nodes {
		out = append(out, string(n.Bytes()))
	}
	return out
}

// memberDxfs returns the stored bytes of each main-namespace dxf child
// of root's dxfs, in order (ReadLists clears them when the list holds
// anything else: DxfsOther).
func memberDxfs(root *tree.Node) []string {
	c := sml.MainChild(root, "dxfs")
	if c == nil {
		return nil
	}
	var out []string
	for n := range c.ElementsSeq() {
		if sml.IsMain(n.Space()) && n.Local() == "dxf" {
			out = append(out, string(n.Bytes()))
		}
	}
	return out
}

// Package htmlx is the shared HTML front end of the pptx and docx tools: a
// tokenizer and tree builder for the HTML their text inputs accept. It
// knows nothing about either format; each keeps its own lowering.
//
// ParseHTML parses HTML5 syntax (see html5.go). Its strict mode is the
// agent contract's input policy (docs/contract.md, section 7): only the
// repairs that cannot change meaning are applied, and what the lenient
// builder would ignore or invent is refused. pptx text uses strict mode;
// docx input runs the lenient mode that mirrors docxdriver 0.5.2 until
// its recorded differences are listed.
package htmlx

import (
	"strings"
)

// Attr is an attribute.
type Attr struct {
	Name, Value string
}

// Node is an element (Tag set) or a text node (Tag empty).
//
// Offsets are bytes of the input as the parser reads it, with CR and
// CRLF read as LF (NormalizeNewlines; the input itself when it has no
// CR).
type Node struct {
	Tag   string
	Attrs []Attr
	Kids  []*Node
	Text  string
	// Off is the parser's position when the node was added: for an
	// element its start tag made, the offset just after that tag; for
	// one the parser implied (a tbody, or a p an unmatched </p> makes),
	// the offset just after the token that implied it; for a text node,
	// the offset just after the token that ended the text. It places
	// errors; it is not where the node starts.
	Off int
	// Start is the offset of the '<' of the start tag that made the
	// element, -1 for an element the parser implied. End is the offset
	// just after the end tag that closed it (for a void or self-closing
	// element, just after its start tag, Off), and -1 when no end tag of
	// its own closed it: another tag or the end of the input did. So
	// input[Start:End] is the element as written when both are set. A
	// text node has neither (0).
	Start, End int
}

// Attr returns the value of the first attribute named name.
func (n *Node) Attr(name string) (string, bool) {
	for _, a := range n.Attrs {
		if a.Name == name {
			return a.Value, true
		}
	}
	return "", false
}

// TextContent concatenates the text of n and its descendants. Trees from
// this package are at most MaxDepth deep, which bounds the recursion.
func (n *Node) TextContent() string {
	var b strings.Builder
	n.textContent(&b)
	return b.String()
}

// textContent appends the text of n and its descendants to b.
func (n *Node) textContent(b *strings.Builder) {
	if n.Tag == "" {
		b.WriteString(n.Text)
		return
	}
	for _, k := range n.Kids {
		k.textContent(b)
	}
}

// appendText adds text to n, merging it into a trailing text node.
func (n *Node) appendText(s string, off int) {
	if k := len(n.Kids); k > 0 && n.Kids[k-1].Tag == "" {
		n.Kids[k-1].Text += s
		return
	}
	n.Kids = append(n.Kids, &Node{Text: s, Off: off})
}

// MaxDepth is the deepest element nesting the parser accepts.
const MaxDepth = 128

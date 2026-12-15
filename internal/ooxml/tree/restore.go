package tree

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// A parsed element keeps its start tag as parsed for as long as it
// lives, whatever is done to its attributes since: the attribute reads
// below scan those bytes, so a caller can tell what the input held and
// put it back exactly (docs/design.md R2(b): a write of the value the
// input held restores the input's own bytes, not a canonical form).

// OriginalAttr returns the decoded value of attribute qname as element
// n's start tag held it when n was parsed, and false when n was built in
// code or its parsed start tag had no such attribute. Later changes to
// n's attributes do not affect it.
func (n *Node) OriginalAttr(qname string) (string, bool) {
	a, _, ok := n.originalAttr(qname)
	if !ok {
		return "", false
	}
	return xmlscan.DecodeAttr(a.raw), true
}

// originalAttr returns attribute qname of parsed element n's start tag as
// parsed, and the names of the attributes before it there; ok is false
// when n was built in code or the tag had no such attribute.
func (n *Node) originalAttr(qname string) (found attr, before []string, ok bool) {
	if n.kind != ElementNode || n.src == nil {
		return attr{}, nil, false
	}
	pos := n.nameEnd()
	for {
		a, next, more := n.scanAttr(pos)
		if !more {
			return attr{}, nil, false
		}
		if a.name == qname {
			return a, before, true
		}
		before = append(before, a.name)
		pos = next
	}
}

// RestoreAttr puts attribute qname of parsed element n back as its start
// tag held it when parsed: the raw value with its references, the quote,
// the whitespace before the name and around "=", and its place after the
// attributes that preceded it then and are still there. It removes the
// attribute when the parsed tag had none. Once every attribute is back,
// the start tag is written byte for byte as parsed. It reports false,
// changing nothing, for an element built in code, which has no parsed
// tag to restore from.
func (n *Node) RestoreAttr(qname string) bool {
	if n.kind != ElementNode || n.src == nil {
		return false
	}
	orig, before, had := n.originalAttr(qname)
	cur, i := n.findAttr(qname)
	switch {
	case !had:
		n.RemoveAttr(qname)
		return true
	case i >= 0 && cur == orig:
		return true
	}
	as := n.ownAttrList()
	if i >= 0 {
		as[i] = orig
	} else {
		at := 0
		for j, a := range as {
			if slices.Contains(before, a.name) {
				at = j + 1
			}
		}
		as = slices.Insert(as, at, orig)
	}
	n.x.attrs = as
	n.attrsChanged()
	return true
}

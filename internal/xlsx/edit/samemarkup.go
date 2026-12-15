package edit

import "github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"

// sameMarkup reports whether the XML fragments a and b read the same to
// an XML processor: the same tokens in the same order, tags with the
// same names and the same attributes in the same order with the same
// decoded values, and character data that decodes the same (so &gt; and
// >, or a CRLF and an LF, are the same; whitespace between tags is
// compared as text). Comments, CDATA sections, processing instructions
// and doctypes must match byte for byte. Text a fragment that does not
// lex is never the same as anything. A sheet whose plan moved content
// and moved it back reads the same as its input by this test, and gets
// the input's bytes back (rulings R2(b)). Cost: one pass over each,
// allocating only for a tag or a text whose bytes differ.
func sameMarkup(a, b string) bool {
	i, j := 0, 0
	for i < len(a) && j < len(b) {
		ta, err := xmlscan.Next(a, i)
		if err != nil {
			return false
		}
		tb, err := xmlscan.Next(b, j)
		if err != nil {
			return false
		}
		if !sameToken(a, ta, b, tb) {
			return false
		}
		i, j = ta.End, tb.End
	}
	return i == len(a) && j == len(b)
}

// sameToken reports whether token ta of a and token tb of b read the
// same (sameMarkup's rule for one token).
func sameToken(a string, ta xmlscan.Token, b string, tb xmlscan.Token) bool {
	if ta.Kind != tb.Kind {
		return false
	}
	ra, rb := a[ta.Start:ta.End], b[tb.Start:tb.End]
	if ra == rb {
		return true
	}
	switch ta.Kind {
	case xmlscan.Text:
		return xmlscan.DecodeText(ra) == xmlscan.DecodeText(rb)
	case xmlscan.EndTag:
		return ta.Name(a) == tb.Name(b)
	case xmlscan.StartTag, xmlscan.EmptyTag:
		return ta.Name(a) == tb.Name(b) && sameAttrs(a, ta, b, tb)
	}
	return false
}

// sameAttrs reports whether the tags ta of a and tb of b have the same
// attributes in the same order with the same decoded values.
func sameAttrs(a string, ta xmlscan.Token, b string, tb xmlscan.Token) bool {
	var as []xmlscan.Attr
	for at := range xmlscan.Attrs(a, ta) {
		as = append(as, at)
	}
	k := 0
	for bt := range xmlscan.Attrs(b, tb) {
		if k == len(as) || as[k].Name(a) != bt.Name(b) || as[k].Value(a) != bt.Value(b) {
			return false
		}
		k++
	}
	return k == len(as)
}

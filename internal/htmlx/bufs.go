package htmlx

import "unicode/utf8"

// knownNames are the tag and attribute names the callers' markup uses
// most, each the one string every token naming it shares: a name found
// here costs no allocation. Any other name is a string of its own.
var knownNames = func() map[string]string {
	m := map[string]string{}
	for _, s := range []string{
		// Elements.
		"html", "head", "body", "title", "style", "meta", "link", "base",
		"p", "div", "span", "br", "img", "a", "b", "i", "u", "s", "em", "strong", "code",
		"sub", "sup", "small", "big", "mark", "del", "ins", "strike", "font", "q", "cite",
		"h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "dl", "dt", "dd", "blockquote", "pre",
		"table", "caption", "colgroup", "col", "thead", "tbody", "tfoot", "tr", "td", "th",
		"section", "header", "footer", "main", "article", "aside", "nav", "hr", "figure",
		"opaque", "equation", "image", "comment-start", "comment-end", "footnote", "endnote",
		"page-number", "page-count", "ruby", "rt", "rp", "tab",
		// Attributes.
		"id", "class", "href", "src", "alt", "width", "height", "colspan", "rowspan", "lang",
		"dir", "hidden", "name", "type", "value", "start", "display", "align", "valign",
		"data-style", "data-ref", "data-kind", "data-field", "data-table", "data-section",
		"data-comment-start", "data-comment-end", "data-notes", "data-list", "data-level",
		"data-num", "data-author", "data-date", "data-id",
	} {
		m[s] = s
	}
	return m
}()

// byteBuf collects bytes: a tag or attribute name, or the characters of
// a character reference. Its storage is reused from one to the next, and
// String returns the shared string of a known name, so a name costs an
// allocation only when it is not known.
type byteBuf struct{ b []byte }

// appendByte appends the byte c.
func (n *byteBuf) appendByte(c byte) { n.b = append(n.b, c) }

// appendRune appends the UTF-8 encoding of r.
func (n *byteBuf) appendRune(r rune) { n.b = utf8.AppendRune(n.b, r) }

// appendString appends s.
func (n *byteBuf) appendString(s string) { n.b = append(n.b, s...) }

// Reset empties the buffer, keeping its storage.
func (n *byteBuf) Reset() { n.b = n.b[:0] }

// Len returns the length of the name in bytes.
func (n *byteBuf) Len() int { return len(n.b) }

// Equal reports whether the name is s.
func (n *byteBuf) Equal(s string) bool { return string(n.b) == s }

// String returns the name: the shared string of a known name, else a
// new one.
func (n *byteBuf) String() string {
	if s, ok := knownNames[string(n.b)]; ok {
		return s
	}
	return string(n.b)
}

// textBuf collects text, typically one slice of the input: while it
// holds only the first string written to it, String returns that
// string itself, and only a second write copies (into storage reused
// from one text to the next).
type textBuf struct {
	s      string // the text while it is one written string
	b      []byte // the text once copied
	copied bool
}

// spill copies the text into b, where further writes append.
func (t *textBuf) spill() {
	if !t.copied {
		t.b = append(t.b[:0], t.s...)
		t.s = ""
		t.copied = true
	}
}

// appendString appends s.
func (t *textBuf) appendString(s string) {
	if !t.copied && t.s == "" {
		t.s = s
		return
	}
	t.spill()
	t.b = append(t.b, s...)
}

// appendRune appends the UTF-8 encoding of r.
func (t *textBuf) appendRune(r rune) {
	t.spill()
	t.b = utf8.AppendRune(t.b, r)
}

// appendBytes appends a copy of p.
func (t *textBuf) appendBytes(p []byte) {
	t.spill()
	t.b = append(t.b, p...)
}

// Len returns the length of the text in bytes.
func (t *textBuf) Len() int {
	if t.copied {
		return len(t.b)
	}
	return len(t.s)
}

// String returns the text.
func (t *textBuf) String() string {
	if t.copied {
		return string(t.b)
	}
	return t.s
}

// Reset empties the buffer, keeping its storage.
func (t *textBuf) Reset() {
	t.s, t.b, t.copied = "", t.b[:0], false
}

package html

// Run CSS on an empty paragraph (ruling B12). A paragraph's run
// declarations (font-size, font-weight, ...) are formatting of its text:
// the lowering wraps its content in a span that carries them. A
// paragraph with no content has no text to carry them, and writing them
// to the paragraph mark would store what read does not show, so they
// are refused at the style attribute. "unset", which read wrote on empty
// paragraphs before projection version 5, is no declaration at all
// (Declarations drops it), so it is accepted and writes nothing.

// emptyWrappers are the lowered inline elements that hold content but
// are none themselves: formatting and link wrappers.
var emptyWrappers = set("span", "b", "i", "u", "s", "sup", "sub", "a")

// checkEmptyRunCSS refuses a run declaration in decls, a paragraph's
// style, when body, its lowered content, has no content.
func checkEmptyRunCSS(decls []Decl, body []ev) error {
	if hasContent(body) {
		return nil
	}
	for _, d := range decls {
		if oneOf(d.Name, runCSSProperties...) {
			return &AttrError{Attr: "style", Msg: d.Name + " is run formatting, and an empty paragraph has no text to carry it: put it on the paragraph's text, or leave it out"}
		}
	}
	return nil
}

// hasContent reports whether body, lowered inline events, holds content:
// text, or any element other than an empty formatting or link wrapper.
func hasContent(body []ev) bool {
	for _, e := range body {
		switch {
		case e.kind == evText && e.text != "":
			return true
		case e.kind != evText && !emptyWrappers[e.name]:
			return true
		}
	}
	return false
}

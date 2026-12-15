package ops

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// readStyles returns the working tree of the styles part beside the main
// document part (stylesPart), nil when the document has none; fault is
// "" unless the document has one that cannot be read, when it says why
// (not well formed, as the parser reports it, or without a w:styles
// root). Only an operation that must look a style up refuses on the
// fault (styleUnreadable); the others go on without the styles.
func (env *Env) readStyles() (styles *model.XML, fault string) {
	name := env.stylesPart()
	if !env.WS.Package().Has(name) {
		return nil, ""
	}
	doc, err := env.WS.Tree(name)
	if err != nil {
		return nil, rootFault(name, err, "w:styles")
	}
	if root := doc.Root(); root == nil || !model.IsW(root, "styles") {
		return nil, rootFault(name, nil, "w:styles")
	}
	return &model.XML{Doc: doc}, ""
}

// styleUnreadable is the refusal of an operation that names style id at
// field when the document's styles cannot be read (fault, readStyles):
// the style cannot be looked up, so the operation's target is
// unreadable (rulings R6).
func styleUnreadable(field, id, fault string) *Rejection {
	return Unreadable(field, "style "+strconv.Quote(id)+" cannot be looked up: the document's styles cannot be read", fault)
}

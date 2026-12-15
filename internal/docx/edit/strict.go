package edit

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
)

// A Strict document (ISO/IEC 29500 Strict: its main part's root in the
// Strict WordprocessingML namespace) keeps that conformance class when
// it is edited: a part added to it is written in the Strict namespaces
// and related by the Strict relationship type, as Word saves one (every
// part and officeDocument relationship of the Strict files of the docx
// corpus, strict.docx among them). Content types are the same in both
// classes.

// Strict reports whether the main document part is in the Strict
// WordprocessingML namespace. A main part that cannot be parsed is not.
func (w *Workspace) Strict() bool {
	doc, err := w.core.Tree(w.doc)
	return err == nil && model.IsStrict(doc.Root())
}

// RelType returns relationship type rel (a ctypes Rel constant) as the
// main document's conformance class names it: in a Strict document a
// type of the Transitional officeDocument vocabulary takes the prefix
// of the package's own officeDocument relationship (ctypes.Rebase), so
// a new header is related by the Strict header type; any other type
// (the package's core properties, Microsoft's extension parts) and
// every type of a Transitional document is rel itself.
func (w *Workspace) RelType(rel string) string {
	transitional := strings.TrimSuffix(ctypes.RelOfficeDocument, ctypes.Last(ctypes.RelOfficeDocument))
	if !strings.HasPrefix(rel, transitional) || !w.Strict() {
		return rel
	}
	roots, err := w.pkg.Rels("/")
	if err != nil {
		return rel
	}
	for _, r := range roots.All() {
		if ctypes.Is(r.Type, ctypes.RelOfficeDocument) && !r.External() {
			if s, ok := ctypes.Rebase(r.Type, rel); ok {
				return s
			}
			break
		}
	}
	return rel
}

// PartXML returns empty, a new part's XML whose WordprocessingML and
// relationships namespaces are declared in their Transitional URIs, as
// the main document's conformance class writes it: in a Strict document
// those declarations name the Strict URIs (model.WordML, core.REL).
func (w *Workspace) PartXML(empty string) string {
	if !w.Strict() {
		return empty
	}
	for _, ns := range []core.NS{model.WordML, core.REL} {
		empty = strings.ReplaceAll(empty, `="`+ns.URIs[0]+`"`, `="`+ns.URIs[1]+`"`)
	}
	return empty
}

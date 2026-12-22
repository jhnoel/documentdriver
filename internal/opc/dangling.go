package opc

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// The namespaces of the attributes that name a relationship (r:id,
// r:embed and the like), Transitional and Strict.
const (
	nsRel       = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
	nsRelStrict = "http://purl.oclc.org/ooxml/officeDocument/relationships"
)

// relNames is a tree.Visitor that collects the ids of the form rIdN the
// attributes of the relationships namespaces name.
type relNames struct {
	tree.NSStack
	ids map[string]bool
}

// Start records the ids element n names.
func (v *relNames) Start(n *tree.Node) error {
	v.Push(n)
	for name, value := range n.AttrsSeq() {
		prefix, _, ok := strings.Cut(name, ":")
		if !ok || !strings.HasPrefix(value, "rId") || v.ids[value] {
			continue
		}
		if uri, ok := v.Lookup(prefix); ok && (uri == nsRel || uri == nsRelStrict) {
			v.ids[value] = true
		}
	}
	return nil
}

// End leaves element n's scope.
func (v *relNames) End(*tree.Node) error {
	v.Pop()
	return nil
}

// Leaf passes over n, which names no relationship.
func (v *relNames) Leaf(*tree.Node) error { return nil }

// dangling returns the ids of the form rIdN that the source part names in
// its content and its relationships do not have, leaving out those Remove
// took out; none for a part that cannot be read. The part is scanned, not
// parsed into a tree, so a large one costs little memory.
func (r *Rels) dangling() map[string]bool {
	if r.source == "/" || !r.pkg.Has(r.source) || !r.pkg.IsXML(r.source) {
		return nil
	}
	text, err := r.pkg.currentText(r.source)
	if err != nil || !strings.Contains(text, "rId") {
		return nil
	}
	v := relNames{ids: map[string]bool{}}
	if tree.ScanString(text, &v) != nil {
		return nil
	}
	for _, rel := range r.All() {
		delete(v.ids, rel.ID)
	}
	for id := range r.removed {
		delete(v.ids, id)
	}
	return v.ids
}

// currentText returns the current bytes of part name as text, without a
// copy when they are the original ones.
func (p *Package) currentText(name string) (string, error) {
	pt, err := p.Part(name)
	if err != nil {
		return "", err
	}
	if modified, err := pt.Modified(); err == nil && !modified {
		if s, ok, err := pt.OriginalString(); ok && err == nil {
			return s, nil
		}
	}
	b, err := pt.Bytes()
	return string(b), err
}

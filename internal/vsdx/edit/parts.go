package edit

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// AddPart adds a part of the given content type (a ctypes constant),
// declared as a whole with the content types stream, as the xlsx edit
// layer's AddPart does. A new page and docProps/custom.xml are added
// through it.
func (w *Workspace) AddPart(name string, data []byte, contentType string) error {
	w.core.DeclarePart(name)
	w.core.DeclarePart(opc.ContentTypesName)
	if _, err := w.pkg.AddPart(name, data, contentType); err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	return nil
}

// AddRel adds a relationship of relType (a ctypes constant) from source
// ("/" for the package) to target, relative to the source as stored,
// declaring the relationships part, and returns its id.
func (w *Workspace) AddRel(source, relType, target string) (string, error) {
	rels, err := w.pkg.Rels(source)
	if err != nil {
		return "", fmt.Errorf("vsdx edit: %w", err)
	}
	w.core.DeclarePart(rels.Name())
	id, err := rels.Add(relType, target, false)
	if err != nil {
		return "", fmt.Errorf("vsdx edit: %w", err)
	}
	return id, nil
}

// RemoveRel removes relationship id from source's relationships,
// declaring the relationships part. A missing id is not an error.
func (w *Workspace) RemoveRel(source, id string) error {
	rels, err := w.pkg.Rels(source)
	if err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	w.core.DeclarePart(rels.Name())
	rels.Remove(id)
	return nil
}

// DeletePart removes a part, its Override and its relationships part,
// declaring them.
func (w *Workspace) DeletePart(name string) error {
	w.core.DeclarePart(name)
	w.core.DeclarePart(opc.ContentTypesName)
	if rels := opc.RelsName(name); w.pkg.Has(rels) {
		w.core.DeclarePart(rels)
		if err := w.pkg.DeletePart(rels); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
	}
	if err := w.pkg.DeletePart(name); err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	return nil
}

// releaseParts deletes those of the parts names, and of the parts they
// refer to, that nothing else in the package refers to any more
// (opc.OnlyFrom).
func (w *Workspace) releaseParts(names []string) error {
	if len(names) == 0 {
		return nil
	}
	for _, name := range w.pkg.OnlyFrom(names) {
		if err := w.DeletePart(name); err != nil {
			return err
		}
	}
	return nil
}

// ReleaseRels removes the relationships of part among ids that no
// element under root, the part's root, uses any more, and releases the
// parts they name (a picture, an embedded document). Relationships that
// cannot be read, a defect the drawing already has, stay as they are.
func (w *Workspace) ReleaseRels(part string, root *tree.Node, ids []string) error {
	if len(ids) == 0 {
		return nil
	}
	rels, err := w.pkg.Rels(part)
	if err != nil {
		return nil //nolint:nilerr // contract section 10: only the operation's own target blocks it
	}
	used := usedRels(root)
	var targets []string
	for _, id := range ids {
		rel, ok := rels.Get(id)
		if !ok || used[id] {
			continue
		}
		if !rel.External() {
			if t, err := rels.TargetPart(rel); err == nil {
				targets = append(targets, t)
			}
		}
		if err := w.RemoveRel(part, id); err != nil {
			return err
		}
	}
	return w.releaseParts(targets)
}

// usedRels returns what the elements under n may use as a relationship
// id: the value of every prefixed attribute, namespace
// declarations aside (r:id is the one Visio writes).
func usedRels(n *tree.Node) map[string]bool {
	ids := map[string]bool{}
	n.Walk(func(e *tree.Node) bool {
		for _, a := range e.Attrs() {
			if prefix, _, ok := strings.Cut(a.Name, ":"); ok && prefix != "xmlns" {
				ids[a.Value] = true
			}
		}
		return true
	})
	return ids
}

package edit

import (
	"path"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
)

// Parts and relationships a plan made and no longer uses.
//
// A plan whose operations make something and remove it again writes
// nothing (docs/contract.md §4). Operations remove the content they
// delete (a comment's records, a header's reference, a hyperlink) but
// leave the parts and relationships they added for it, which a later
// operation of the plan may still use. DropUnused, run once after the
// last operation, removes those this plan added that nothing uses any
// more; what the input had is never touched, used or not.

// idTypes are the relationship types a source part names by id (r:id,
// r:embed): a relationship of one of them that no attribute of its
// source holds is unused.
var idTypes = []string{ctypes.RelHeader, ctypes.RelFooter, ctypes.RelHyperlink, ctypes.RelImage}

// emptyTypes are the relationship types a source relates by type alone:
// a part this plan made through one is unused when its root holds no
// element (a comment part whose comments were deleted, a settings part
// whose setting was turned off again).
var emptyTypes = []string{
	ctypes.RelComments, ctypes.RelCommentsExtended, ctypes.RelCommentsIds, ctypes.RelCommentsExtensible,
	ctypes.RelSettings,
}

// notesTypes are the notes relationship types: a notes part this plan
// made is unused when its root holds only the separator notes it was
// made with (DropUnreferencedNotes removed its notes), and the
// settings' note properties made with it go too.
var notesTypes = []string{ctypes.RelFootnotes, ctypes.RelEndnotes}

// isType reports whether relationship type t is one of types.
func isType(t string, types []string) bool {
	return slices.ContainsFunc(types, func(want string) bool { return ctypes.Is(t, want) })
}

// noteMade records part name as one this plan added.
func (w *Workspace) noteMade(name string) {
	if w.made == nil {
		w.made = map[string]bool{}
	}
	w.made[plan.PartKey(name)] = true
}

// DropUnused removes the relationships this plan added that are unused
// (see idTypes and emptyTypes), and each part this plan added that is
// then no relationship's target, with the relationships part it has
// (and, the same way, the parts only it related). It runs after the
// last operation, before the changed parts are compared: a plan that
// made a comment, a header or a hyperlink and deleted it again then
// changes nothing. It declares what it changes.
func (w *Workspace) DropUnused() error {
	for {
		dropped, err := w.dropUnusedOnce()
		if err != nil {
			return err
		}
		if !dropped {
			return w.dropEmptyNewRels()
		}
	}
}

// dropEmptyNewRels deletes each relationships part this plan added
// that no relationship is left in (the main document had none until a
// comment was added and deleted again).
func (w *Workspace) dropEmptyNewRels() error {
	for _, key := range w.core.Declared().Parts() {
		if !strings.HasSuffix(key, ".rels") || !w.pkg.Has(key) {
			continue
		}
		pt, err := w.pkg.Part(key)
		if err != nil {
			return err
		}
		source := relsSource(pt.Name())
		if source == "" || !w.pkg.Has(source) {
			continue
		}
		rels, err := w.pkg.Rels(source)
		if err != nil {
			return err
		}
		if len(rels.All()) > 0 {
			continue
		}
		if _, isInput, err := pt.OriginalString(); err != nil {
			return err
		} else if isInput {
			continue // the input's, though empty: it stays
		}
		w.core.DeclarePart(opc.ContentTypesName)
		if err := w.pkg.DeletePart(pt.Name()); err != nil {
			return err
		}
	}
	return nil
}

// dropUnusedOnce is one pass of DropUnused over the relationships parts
// the plan declared; it reports whether it removed anything.
func (w *Workspace) dropUnusedOnce() (bool, error) {
	dropped := false
	for _, key := range w.core.Declared().Parts() {
		if !strings.HasSuffix(key, ".rels") || !w.pkg.Has(key) {
			continue
		}
		pt, err := w.pkg.Part(key)
		if err != nil {
			return false, err
		}
		source := relsSource(pt.Name())
		if source == "" || !w.pkg.Has(source) {
			continue
		}
		rels, err := w.pkg.Rels(source)
		if err != nil {
			return false, err
		}
		unused, err := w.unusedRels(source, rels, pt)
		if err != nil {
			return false, err
		}
		for _, rel := range unused {
			rels.Remove(rel.ID)
			dropped = true
			if isType(rel.Type, notesTypes) {
				if err := w.dropImpliedNoteProps(rel.Type); err != nil {
					return false, err
				}
			}
			if rel.External() {
				continue
			}
			target, err := rels.TargetPart(rel)
			if err != nil || !w.made[plan.PartKey(target)] || !w.pkg.Has(target) {
				continue
			}
			used, err := w.targeted(target)
			if err != nil {
				return false, err
			}
			if !used {
				if err := w.dropPart(target); err != nil {
					return false, err
				}
			}
		}
	}
	return dropped, nil
}

// unusedRels returns the relationships of source that this plan added
// (their elements are not in the relationships part's input bytes) and
// that are unused. A part of source's that cannot be read keeps them.
func (w *Workspace) unusedRels(source string, rels *opc.Rels, pt *opc.Part) ([]opc.Relationship, error) {
	doc, err := pt.Tree()
	if err != nil {
		return nil, err
	}
	var added []opc.Relationship
	ids := map[string]bool{}
	stored := relElements(doc)
	for _, rel := range rels.All() {
		if e := stored[rel.ID]; e != nil {
			if _, _, ok := e.SpanIn(doc); ok {
				continue // the input's
			}
		}
		added = append(added, rel)
		if isType(rel.Type, idTypes) {
			ids[rel.ID] = false
		}
	}
	if len(added) == 0 {
		return nil, nil
	}
	if len(ids) > 0 {
		src, err := w.core.Tree(source)
		if err != nil {
			return nil, err
		}
		markReferenced(src.Node(), ids)
	}
	var out []opc.Relationship
	for _, rel := range added {
		switch {
		case isType(rel.Type, idTypes):
			if !ids[rel.ID] {
				out = append(out, rel)
			}
		case (isType(rel.Type, emptyTypes) || isType(rel.Type, notesTypes)) && !rel.External():
			target, err := rels.TargetPart(rel)
			if err != nil || !w.made[plan.PartKey(target)] || !w.pkg.Has(target) {
				continue
			}
			t, err := w.core.Tree(target)
			if err != nil {
				continue // not well formed: kept, and the gate refuses it
			}
			root := t.Root()
			if root == nil {
				continue
			}
			if !root.HasElements() || isType(rel.Type, notesTypes) && onlySeparators(root) {
				out = append(out, rel)
			}
		}
	}
	return out, nil
}

// relElements returns the elements of the relationships document doc by
// their Id, the first of each.
func relElements(doc *tree.Document) map[string]*tree.Node {
	out := map[string]*tree.Node{}
	root := doc.Root()
	if root == nil {
		return out
	}
	for e := range root.ElementsSeq() {
		if v, _ := e.Attr("Id"); out[v] == nil {
			out[v] = e
		}
	}
	return out
}

// markReferenced sets ids[v] for each attribute value v under n that is
// a key of ids: a relationship id the part names, in any attribute (a
// value that only looks like the id keeps the relationship, which is
// the safe side).
func markReferenced(n *tree.Node, ids map[string]bool) {
	n.Walk(func(e *tree.Node) bool {
		if e.Kind() != tree.ElementNode && e.Kind() != tree.DocumentNode {
			return false
		}
		for _, v := range e.AttrsSeq() {
			if _, ok := ids[v]; ok {
				ids[v] = true
			}
		}
		return true
	})
}

// targeted reports whether any relationship of a part the plan declared
// still targets part name.
func (w *Workspace) targeted(name string) (bool, error) {
	key := plan.PartKey(name)
	for _, k := range w.core.Declared().Parts() {
		if !strings.HasSuffix(k, ".rels") || !w.pkg.Has(k) {
			continue
		}
		pt, err := w.pkg.Part(k)
		if err != nil {
			return false, err
		}
		source := relsSource(pt.Name())
		if source == "" || !w.pkg.Has(source) {
			continue
		}
		rels, err := w.pkg.Rels(source)
		if err != nil {
			return false, err
		}
		for _, rel := range rels.All() {
			if rel.External() {
				continue
			}
			if t, err := rels.TargetPart(rel); err == nil && plan.PartKey(t) == key {
				return true, nil
			}
		}
	}
	return false, nil
}

// dropPart deletes part name, which this plan added, with its
// relationships part, and then each part this plan added that only name
// related (a new header's picture). It declares what it changes.
func (w *Workspace) dropPart(name string) error {
	rels, err := w.pkg.Rels(name)
	if err != nil {
		return err
	}
	var related []string
	for _, rel := range rels.All() {
		if rel.External() {
			continue
		}
		if t, err := rels.TargetPart(rel); err == nil && w.made[plan.PartKey(t)] {
			related = append(related, t)
		}
	}
	w.core.DeclarePart(name)
	w.core.DeclarePart(opc.ContentTypesName)
	if err := w.pkg.DeletePart(name); err != nil {
		return err
	}
	if relsName := opc.RelsName(name); w.pkg.Has(relsName) {
		w.core.DeclarePart(relsName)
		if err := w.pkg.DeletePart(relsName); err != nil {
			return err
		}
	}
	for _, t := range related {
		if !w.pkg.Has(t) {
			continue
		}
		used, err := w.targeted(t)
		if err != nil {
			return err
		}
		if !used {
			if err := w.dropPart(t); err != nil {
				return err
			}
		}
	}
	return nil
}

// relsSource returns the source part of relationships part name
// ("/word/_rels/document.xml.rels" is "/word/document.xml's"), or ""
// for the package's own relationships or a name that is not one.
func relsSource(name string) string {
	dir, file := path.Split(name)
	base, ok := strings.CutSuffix(file, ".rels")
	parent, ok2 := strings.CutSuffix(dir, "_rels/")
	if !ok || !ok2 || base == "" {
		return ""
	}
	return parent + base
}

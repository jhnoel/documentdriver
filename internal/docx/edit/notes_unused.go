package edit

import (
	"errors"
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/plan"
)

// Notes no reference names any more.
//
// A footnote or endnote is its reference's: deleting the reference
// deletes the note, as Word does (docs/contract.md §4). Operations
// delete references with the content that holds them (a paragraph, a
// row, a table, a placeholder a replacement leaves out, a revision
// settled), so the notes are removed once, after the last operation:
// each note that no reference names now and that a reference named
// before the plan, or that this plan made, goes. A tracked deletion
// keeps its reference in the document, inside w:del, so the note stays
// until the deletion is accepted. The input's own unreferenced notes
// (§10) and its separator notes stay.

// noteKind names one kind of note: its notes part's relationship type,
// its element and its reference element.
type noteKind struct{ rel, note, ref string }

// noteKinds are footnotes and endnotes.
var noteKinds = [2]noteKind{
	{ctypes.RelFootnotes, "footnote", "footnoteReference"},
	{ctypes.RelEndnotes, "endnote", "endnoteReference"},
}

// noteRefs are the note ids references name, one set per kind (the
// index of noteKinds).
type noteRefs [2]map[string]bool

// add records reference element n, when it is one, by its kind and id.
func (r *noteRefs) add(n *tree.Node, space string) {
	if space != "" && !slices.Contains(model.WordML.URIs, space) {
		return
	}
	for i, k := range noteKinds {
		if n.Local() != k.ref {
			continue
		}
		if r[i] == nil {
			r[i] = map[string]bool{}
		}
		r[i][model.AttrOr(n, "id")] = true
	}
}

// refsVisitor is a tree.Visitor that collects the note references of a
// scanned part.
type refsVisitor struct {
	ns   tree.NSStack
	refs noteRefs
}

// Start records n when it is a note reference.
func (v *refsVisitor) Start(n *tree.Node) error {
	v.ns.Push(n)
	v.refs.add(n, v.ns.Space(n))
	return nil
}

// End closes n's namespace scope.
func (v *refsVisitor) End(*tree.Node) error {
	v.ns.Pop()
	return nil
}

// Leaf ignores text and the other leaves.
func (v *refsVisitor) Leaf(*tree.Node) error { return nil }

// treeRefs adds the note references in part's working tree to refs.
func (w *Workspace) treeRefs(part string, refs *noteRefs) error {
	doc, err := w.core.Tree(part)
	if err != nil {
		return err
	}
	doc.Node().Walk(func(n *tree.Node) bool {
		if n.Kind() == tree.ElementNode {
			refs.add(n, n.Space())
		}
		return n.Kind() == tree.ElementNode || n.Kind() == tree.DocumentNode
	})
	return nil
}

// isSeparator reports whether note element n is one of the notes Word
// keeps in every notes part (a separator, a continuation separator or
// a continuation notice), which no reference names.
func isSeparator(n *tree.Node) bool {
	t, ok := model.Attr(n, "type")
	return ok && t != "normal"
}

// noteCandidate is a note no reference names now.
type noteCandidate struct {
	part string
	kind int
	n    *tree.Node
	made bool
}

// DropUnreferencedNotes removes each footnote and endnote of the main
// document that no reference names any more and that a reference of
// the input's main document named, or that this plan made. Run after
// the last operation, before DropUnused (which then removes a notes
// part this plan made and left with its separators only). The comments
// anchored in a removed note go with it (dropNoteComments). It does
// nothing when the main document was not changed. It declares what it
// changes.
func (w *Workspace) DropUnreferencedNotes() error {
	d := w.core.Declared()
	if !slices.Contains(d.Parts(), plan.PartKey(w.doc)) && len(d.Targets(w.doc)) == 0 && len(d.Containers(w.doc)) == 0 {
		return nil
	}
	var parts [2]string
	found := false
	for i, k := range noteKinds {
		part, ok, err := w.NotesPart(k.rel)
		if err != nil {
			return err
		}
		if ok {
			parts[i], found = part, true
		}
	}
	if !found {
		return nil
	}
	var now noteRefs
	if err := w.treeRefs(w.doc, &now); err != nil {
		return err
	}
	cands, err := w.unreferencedNotes(parts, now)
	if err != nil || len(cands) == 0 {
		return err
	}
	// A reference elsewhere (a header, a comment, a note) keeps its
	// note too, though Word writes them only in the main document.
	if err := w.otherRefs(parts, &now); err != nil {
		if errors.Is(err, errUnknownRefs) {
			// A part that may hold references cannot be read: which
			// notes it keeps is not known, so every note stays.
			return nil
		}
		return err
	}
	var before *noteRefs
	var comments []string
	for _, c := range cands {
		id := model.AttrOr(c.n, "id")
		if now[c.kind][id] {
			continue
		}
		if !c.made {
			if before == nil {
				if before, err = w.inputRefs(); err != nil {
					return err
				}
			}
			if !before[c.kind][id] {
				continue // the input's own orphan
			}
		}
		h, err := w.core.Part(c.part)
		if err != nil {
			return err
		}
		comments = append(comments, commentRefs(c.n)...)
		if err := h.RemoveNode(c.n); err != nil {
			return err
		}
	}
	return w.dropNoteComments(comments)
}

// commentRefs returns the ids the w:commentReference elements in n name,
// in document order.
func commentRefs(n *tree.Node) []string {
	var ids []string
	n.Walk(func(e *tree.Node) bool {
		if model.IsW(e, "commentReference") {
			ids = append(ids, model.AttrOr(e, "id"))
		}
		return true
	})
	return ids
}

// dropNoteComments removes the comments ids name, which stood in removed
// notes, each with its replies: a comment without a reference is not
// valid. One a story still references stays.
func (w *Workspace) dropNoteComments(ids []string) error {
	if len(ids) == 0 {
		return nil
	}
	parts, err := w.StoryParts()
	if err != nil {
		return err
	}
	kept := map[string]bool{}
	for _, part := range parts {
		doc, err := w.Tree(part)
		if err != nil {
			return err
		}
		for _, id := range commentRefs(doc.Node()) {
			kept[id] = true
		}
	}
	byID, err := w.commentsByID()
	if err != nil {
		return err
	}
	var roots []Comment
	for _, id := range ids {
		// An id without a record is a reference without a comment.
		if c, ok := byID[id]; ok && !kept[id] {
			roots = append(roots, c)
		}
	}
	if len(roots) == 0 {
		return nil
	}
	threads, err := w.commentThreads(roots)
	if err != nil {
		return err
	}
	drop := slices.DeleteFunc(threads, func(c Comment) bool { return kept[c.ID] })
	if len(drop) == 0 {
		return nil
	}
	return w.RemoveComments(drop)
}

// unreferencedNotes returns the notes of the notes parts (parts, by
// kind; "" for a kind the document has none of) whose id no reference
// of now names, separators left out.
func (w *Workspace) unreferencedNotes(parts [2]string, now noteRefs) ([]noteCandidate, error) {
	var out []noteCandidate
	for i, part := range parts {
		if part == "" {
			continue
		}
		doc, err := w.core.Tree(part)
		if err != nil {
			// A notes part that cannot be read is the input's defect
			// (contract section 10): its notes are left as stored.
			continue
		}
		root := doc.Root()
		if root == nil {
			continue
		}
		for e := range root.ElementsSeq() {
			if !model.IsW(e, noteKinds[i].note) || isSeparator(e) || now[i][model.AttrOr(e, "id")] {
				continue
			}
			_, _, in := e.SpanIn(doc)
			out = append(out, noteCandidate{part: part, kind: i, n: e, made: !in})
		}
	}
	return out, nil
}

// otherRefs adds to refs the note references of the main document's
// headers, footers, comments and notes parts (parts).
func (w *Workspace) otherRefs(parts [2]string, refs *noteRefs) error {
	var names []string
	for _, rel := range []string{ctypes.RelHeader, ctypes.RelFooter, ctypes.RelComments} {
		related, err := w.relatedParts(rel)
		if err != nil {
			return err
		}
		names = append(names, related...)
	}
	for _, p := range parts {
		if p != "" {
			names = append(names, p)
		}
	}
	for _, name := range names {
		if err := w.treeRefs(name, refs); err != nil {
			return errUnknownRefs
		}
	}
	return nil
}

// inputRefs returns the note references of the main document as the
// input stored it, read from its original bytes without a tree.
func (w *Workspace) inputRefs() (*noteRefs, error) {
	pt, err := w.pkg.Part(w.doc)
	if err != nil {
		return nil, err
	}
	src, ok, err := pt.OriginalString()
	if err != nil {
		return nil, err
	}
	v := &refsVisitor{}
	if ok {
		if err := tree.ScanString(src, v); err != nil {
			return nil, err
		}
	}
	return &v.refs, nil
}

// onlySeparators reports whether the root of a notes part holds no
// element but separator notes: a part this plan made whose notes were
// all removed again.
func onlySeparators(root *tree.Node) bool {
	for e := range root.ElementsSeq() {
		if !isSeparator(e) {
			return false
		}
	}
	return true
}

// dropImpliedNoteProps removes the settings' w:footnotePr or
// w:endnotePr (for notes relationship type rel) that a note writer
// added with the notes part it made (marked implied), when the part
// goes again. It declares what it changes.
func (w *Workspace) dropImpliedNoteProps(rel string) error {
	settings, err := w.SettingsPart()
	if err != nil || settings == "" {
		return err
	}
	doc, err := w.core.Tree(settings)
	if err != nil {
		return err
	}
	root := doc.Root()
	if root == nil {
		return nil
	}
	for _, k := range noteKinds {
		if !ctypes.Is(rel, k.rel) {
			continue
		}
		pr := model.ChildW(root, k.note+"Pr")
		if pr == nil || !w.Implied(pr) {
			return nil
		}
		h, err := w.core.Part(settings)
		if err != nil {
			return err
		}
		return h.RemoveNode(pr)
	}
	return nil
}

// errUnknownRefs is otherRefs' error for a part that may hold note
// references and cannot be read (contract section 10).
var errUnknownRefs = errors.New("docx edit: a part that may hold note references cannot be read")

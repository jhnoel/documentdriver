package revise

import (
	"bytes"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// Mode is a plan's change mode.
type Mode uint8

const (
	// Track records every change as a revision.
	Track Mode = iota
	// Direct makes the change: the operation is authored as in Track and
	// the Reviser then accepts exactly the revisions it authored.
	Direct
)

// DateLayout is how a revision's w:date is written: UTC, whole seconds,
// as Word writes it.
const DateLayout = "2006-01-02T15:04:05Z"

// Reviser authors the revisions of one operation and keeps a ledger of
// them: the revision elements it created, nothing else. Finish gives them
// ids (Track) or accepts exactly them (Direct). Revisions already in the
// document, of any author, are never in the ledger, so direct mode never
// settles them (docxdriver's accept_new_revisions picked "new" revisions
// by author and node age, and settled split copies of existing ones).
//
// It authors three kinds of revision, the forms Word writes:
//
//   - content wrappers: Insert (w:ins around placed content) and Delete
//     (w:del, its text becoming deleted text);
//   - marks: MarkParagraph (a paragraph mark inserted or deleted, in
//     w:pPr/w:rPr) and MarkRow (a table row, in w:trPr);
//   - property records: Property (w:pPrChange, w:rPrChange, w:tblPrChange,
//     w:trPrChange, w:tcPrChange, w:sectPrChange, w:tblGridChange).
//
// The author's own pending insertion is edited, not revised (Word's
// rule): deleting content inside the author's own w:ins removes it, and
// deleting a row the author inserted removes the row.
type Reviser struct {
	author string
	date   string
	mode   Mode
	ledger []authored
	// mine holds the ledger's elements (Authored).
	mine map[*tree.Node]bool
	// join is called before a join the reviser makes moves content
	// (SetJoin).
	join func(h *edit.Handle, survivor, absorbed *tree.Node) error
	// shells are the property containers the reviser created to hold a
	// mark (w:pPr, its w:rPr, w:trPr), innermost first: direct mode
	// removes those the accepted mark leaves empty. Containers that were
	// already there belong to the source and stay, empty or not.
	shells []shell
	// links are the hyperlinks that held content the reviser deleted
	// or removed (noteLinks): Finish drops those it leaves empty.
	links []shell
	// visited counts the nodes Finish's numbering walks visited: one
	// walk of each part per Finish, which the tests hold it to.
	visited int
	// floor is the document-wide revision id counter (SetFloor), nil
	// for per-part numbering.
	floor Floor
}

// shell is a property container the reviser created, and its editor.
type shell struct {
	h *edit.Handle
	n *tree.Node
}

// authored is one ledger entry: a revision element and the editor of its
// part.
type authored struct {
	h *edit.Handle
	n *tree.Node
}

// New returns a Reviser for author, stamping now, in mode.
func New(author string, now time.Time, mode Mode) *Reviser {
	return &Reviser{author: author, date: now.UTC().Format(DateLayout), mode: mode, mine: map[*tree.Node]bool{}}
}

// Floor is the document-wide revision id counter Finish numbers from:
// the docx edit workspace.
type Floor interface {
	// NextRevisionID returns the lowest revision id no story of the
	// document holds and no earlier call or reservation gave.
	NextRevisionID() (uint64, error)
	// FreeRevisionID returns the lowest revision id no story of the
	// document holds and no earlier call gave.
	FreeRevisionID() (uint64, error)
	// ReserveRevisionIDs marks every id up to last as given.
	ReserveRevisionIDs(last uint64)
}

// SetFloor makes Finish number authored revisions from f as well as from
// the part's own highest id (ruling B39: a new revision's number names it
// alone across every story). Without it Finish numbers per part.
func (r *Reviser) SetFloor(f Floor) { r.floor = f }

// Mode returns the reviser's change mode.
func (r *Reviser) Mode() Mode { return r.mode }

// idName is the qualified name of the w:id attribute of revision element
// n: the one it has, or else the name for a new one.
func idName(n *tree.Node) string {
	for _, a := range n.Attrs() {
		if strings.HasSuffix(a.Name, ":id") && !strings.HasPrefix(a.Name, "xmlns:") {
			return a.Name
		}
	}
	return wName(n, "id")
}

// usedRevisionIDs returns the decimal revision ids under root.
func usedRevisionIDs(root *tree.Node) map[uint64]bool {
	used := map[uint64]bool{}
	root.Walk(func(n *tree.Node) bool {
		if isRevisionIDTag(n) {
			if v, ok := model.ParseRevisionID(model.AttrOr(n, "id")); ok {
				used[v] = true
			}
		}
		return true
	})
	return used
}

// Ledger returns the revision elements authored so far, in order.
func (r *Reviser) Ledger() []*tree.Node {
	out := make([]*tree.Node, len(r.ledger))
	for i, a := range r.ledger {
		out[i] = a.n
	}
	return out
}

// ErrRevise wraps a failed authoring step.
var ErrRevise = errors.New("revise")

// attrs are the revision attributes of a new revision element (w:id
// first, as Word writes them; Finish gives the id), their names as q gives
// them for a local name.
func (r *Reviser) attrs(q func(local string) string) [][2]string {
	return [][2]string{{q("id"), "0"}, {q("author"), r.author}, {q("date"), r.date}}
}

// detachedName is the qualified name of WordprocessingML attribute local
// on a new element that has no place yet: with the prefix w, which a new
// element's name has until it is placed.
func detachedName(local string) string { return "w:" + local }

// note records an authored revision element in the ledger.
func (r *Reviser) note(h *edit.Handle, n *tree.Node) {
	r.ledger = append(r.ledger, authored{h, n})
	r.mine[n] = true
}

// Authored reports whether n is a revision element the operation authored.
func (r *Reviser) Authored(n *tree.Node) bool { return r.mine[n] }

// mark places revision element w:kind under container c where the schema
// puts it, stamps it and records it. c must not have one already.
func (r *Reviser) mark(h *edit.Handle, c *tree.Node, kind string) (*tree.Node, error) {
	if model.ChildW(c, kind) != nil {
		return nil, fmt.Errorf("%w: %s already has a w:%s", ErrRevise, c.Name(), kind)
	}
	m, err := h.EnsureIn(c, docxedit.W(kind))
	if err != nil {
		return nil, fmt.Errorf("%w: %w", ErrRevise, err)
	}
	for _, a := range r.attrs(func(local string) string { return wName(c, local) }) {
		if err := h.SetNodeAttr(m, a[0], a[1]); err != nil {
			return nil, fmt.Errorf("%w: %w", ErrRevise, err)
		}
	}
	r.note(h, m)
	return m, nil
}

// ownInsertion returns the nearest w:ins (or w:moveTo) at or above n,
// below stop, that the author wrote, or nil.
func (r *Reviser) ownInsertion(n, stop *tree.Node) *tree.Node {
	for a := n; a != nil && a != stop; a = a.Parent() {
		if model.IsRevIns(a) && model.AttrOr(a, "author") == r.author {
			return a
		}
		if model.IsRevDel(a) || model.IsW(a, "p") {
			return nil
		}
	}
	return nil
}

// Insert wraps nodes, consecutive siblings already placed in a paragraph
// (runs, hyperlinks, fields), in one w:ins and returns it.
func (r *Reviser) Insert(h *edit.Handle, nodes []*tree.Node) (*tree.Node, error) {
	if err := contiguous(nodes); err != nil {
		return nil, err
	}
	return r.wrap(h, "ins", nodes)
}

// wrap wraps nodes in a new revision element w:kind and records it.
func (r *Reviser) wrap(h *edit.Handle, kind string, nodes []*tree.Node) (*tree.Node, error) {
	w, err := h.Wrap(nodes[0], nodes[len(nodes)-1], docxedit.W(kind), r.attrs(detachedName))
	if err != nil {
		return nil, fmt.Errorf("%w: %w", ErrRevise, err)
	}
	r.note(h, w)
	return w, nil
}

// contiguous checks that nodes are consecutive siblings (whitespace text
// between them allowed).
func contiguous(nodes []*tree.Node) error {
	if len(nodes) == 0 {
		return fmt.Errorf("%w: nothing to wrap", ErrRevise)
	}
	p := nodes[0].Parent()
	if p == nil {
		return fmt.Errorf("%w: content is not placed", ErrRevise)
	}
	for i, n := range nodes[1:] {
		if model.NextElement(nodes[i]) != n {
			return fmt.Errorf("%w: content is not contiguous", ErrRevise)
		}
	}
	return nil
}

// Delete records the deletion of nodes, consecutive siblings in a
// paragraph: they go into one w:del (several when the author's own
// insertions split them), and their text and field code become deleted
// text. Content inside the author's own pending insertion is removed
// instead, and an insertion it empties goes too; a comment's reference in
// it stays. A hyperlink the deleted
// nodes lie in is noted: Finish removes it if the operation leaves it
// without content.
func (r *Reviser) Delete(h *edit.Handle, nodes []*tree.Node) error {
	if err := contiguous(nodes); err != nil {
		return err
	}
	var group []*tree.Node
	flush := func() error {
		if len(group) == 0 {
			return nil
		}
		w, err := r.wrap(h, "del", group)
		if err != nil {
			return err
		}
		group = nil
		return markLeaves(h, w, true)
	}
	for _, n := range nodes {
		r.noteLinks(h, n)
		own := r.ownInsertion(n, nil)
		if own == nil {
			group = append(group, n)
			continue
		}
		if err := flush(); err != nil {
			return err
		}
		if err := keepReferences(h, n); err != nil {
			return err
		}
		if err := h.RemoveNode(n); err != nil {
			return fmt.Errorf("%w: %w", ErrRevise, err)
		}
		if own != n && own.Parent() != nil && len(own.Elements()) == 0 {
			if err := h.RemoveNode(own); err != nil {
				return fmt.Errorf("%w: %w", ErrRevise, err)
			}
		}
	}
	return flush()
}

// container returns e's property container w:local, creating it where
// the schema puts it when e has none and remembering that it did.
func (r *Reviser) container(h *edit.Handle, e *tree.Node, local string) (*tree.Node, error) {
	if c := model.ChildW(e, local); c != nil {
		return c, nil
	}
	c, err := h.EnsureIn(e, docxedit.W(local))
	if err != nil {
		return nil, fmt.Errorf("%w: %w", ErrRevise, err)
	}
	r.shells = append(r.shells, shell{h, c})
	return c, nil
}

// dropEmptyShells removes the containers the reviser created that are
// still in the document with no attributes and nothing but whitespace
// in them, innermost first: a w:rPr is created after its w:pPr.
func (r *Reviser) dropEmptyShells() error {
	for _, s := range slices.Backward(r.shells) {
		if rootOf(s.n) == nil || len(s.n.Attrs()) > 0 || len(s.n.Elements()) > 0 {
			continue
		}
		if err := s.h.RemoveNode(s.n); err != nil {
			return fmt.Errorf("%w: %w", ErrRevise, err)
		}
	}
	return nil
}

// MarkParagraph records that paragraph p's mark was inserted (kind "ins")
// or deleted ("del"), in p's w:pPr/w:rPr, creating them as needed. A
// deleted mark the author inserted is not recorded: the paragraphs join
// at once.
func (r *Reviser) MarkParagraph(h *edit.Handle, p *tree.Node, kind string) (*tree.Node, error) {
	if kind != "ins" && kind != "del" {
		return nil, fmt.Errorf("%w: paragraph mark kind %q", ErrRevise, kind)
	}
	if own := model.ParagraphMarkIns(p); kind == "del" && own != nil && model.AttrOr(own, "author") == r.author {
		if model.IsLocal(own, "ins") {
			// The one mark alone: no walk over the story around it.
			return nil, (&settler{h: h, join: r.join}).resolveMark(p, own)
		}
		_, err := Settle(h, p.Parent(), Options{Select: func(n *tree.Node) bool { return n == own }, Join: r.join})
		return nil, err
	}
	ppr, err := r.container(h, p, "pPr")
	if err != nil {
		return nil, err
	}
	rpr, err := r.container(h, ppr, "rPr")
	if err != nil {
		return nil, err
	}
	return r.mark(h, rpr, kind)
}

// MarkRow records that table row tr was inserted ("ins") or deleted
// ("del"), in its w:trPr. Deleting a row the author inserted removes it
// (and its table with its last row).
func (r *Reviser) MarkRow(h *edit.Handle, tr *tree.Node, kind string) (*tree.Node, error) {
	if kind != "ins" && kind != "del" {
		return nil, fmt.Errorf("%w: row mark kind %q", ErrRevise, kind)
	}
	if m := model.RowRevision(tr); kind == "del" && m != nil && model.IsW(m, "ins") && model.AttrOr(m, "author") == r.author {
		return nil, (&settler{h: h}).resolveRow(tr, m)
	}
	trpr, err := r.container(h, tr, "trPr")
	if err != nil {
		return nil, err
	}
	return r.mark(h, trpr, kind)
}

// recordOf is the property-change record of each property container, and
// the container's children a snapshot leaves out (they have their own
// revisions or are not base properties).
var recordOf = map[string]struct {
	record string
	keep   []string
}{
	"pPr":     {"pPrChange", []string{"rPr", "sectPr", "pPrChange"}},
	"rPr":     {"rPrChange", []string{"rPrChange", "ins", "del", "moveFrom", "moveTo"}},
	"tblPr":   {"tblPrChange", []string{"tblPrChange"}},
	"trPr":    {"trPrChange", []string{"trPrChange", "ins", "del"}},
	"tcPr":    {"tcPrChange", []string{"tcPrChange", "cellIns", "cellDel", "cellMerge"}},
	"sectPr":  {"sectPrChange", []string{"headerReference", "footerReference", "sectPrChange"}},
	"tblGrid": {"tblGridChange", []string{"tblGridChange"}},
}

// base returns the children of property container bag that a snapshot
// holds.
func base(bag *tree.Node, keep []string) []*tree.Node {
	var out []*tree.Node
	for _, c := range bag.Elements() {
		if !slices.ContainsFunc(keep, func(l string) bool { return model.IsW(c, l) }) {
			out = append(out, c)
		}
	}
	return out
}

// numberingMarks returns the revision marks (w:ins, w:numberingChange) in
// property c when it is a w:numPr: they record that the paragraph around it
// was numbered, and are no property.
func numberingMarks(c *tree.Node) []*tree.Node {
	var marks []*tree.Node
	if model.IsW(c, "numPr") {
		for _, m := range c.Elements() {
			if isRevisionIDTag(m) {
				marks = append(marks, m)
			}
		}
	}
	return marks
}

// noteCopies records the numberingMarks of the properties in bag, copies of
// pending ones, in track mode: Finish gives them ids of their own.
func (r *Reviser) noteCopies(h *edit.Handle, bag *tree.Node) {
	if r.mode != Track {
		return
	}
	for _, c := range bag.Elements() {
		for _, m := range numberingMarks(c) {
			r.note(h, m)
		}
	}
}

// CopyBytes returns the bytes of a copy of property c for a new
// paragraph: c's without its numberingMarks.
func CopyBytes(c *tree.Node) []byte {
	b := c.Bytes()
	for _, m := range numberingMarks(c) {
		b = bytes.Replace(b, m.Bytes(), nil, 1)
	}
	return b
}

// unmarked returns the concatenated CopyBytes of nodes.
func unmarked(nodes []*tree.Node) []byte {
	var b bytes.Buffer
	for _, n := range nodes {
		b.Write(CopyBytes(n))
	}
	return b.Bytes()
}

// baseBytes returns the base property nodes' bytes excluding keep.
func baseBytes(bag *tree.Node, keep []string) []byte {
	var b bytes.Buffer
	for _, c := range base(bag, keep) {
		b.Write(c.Bytes())
	}
	return b.Bytes()
}

// Property runs mutate, which changes the properties in container bag (a
// w:pPr, w:rPr, w:tblPr, w:trPr, w:tcPr, w:sectPr or w:tblGrid), and
// records the change: a snapshot of the base properties before it, in the
// container's property-change record. Nothing is recorded when mutate
// leaves the base properties as they were, or when the container already
// has a record (its snapshot already holds the properties before any
// pending change). A record this plan made whose snapshot the change
// brings the properties back to goes: it would record nothing. It
// reports whether the properties changed.
func (r *Reviser) Property(h *edit.Handle, bag *tree.Node, mutate func() error) (bool, error) {
	spec, ok := recordOf[bag.Local()]
	if !ok || !model.IsW(bag, bag.Local()) {
		return false, fmt.Errorf("%w: %s is not a property container", ErrRevise, bag.Name())
	}
	before := baseBytes(bag, spec.keep)
	// The base elements as they stand: the snapshot is their copy (a
	// fault they already had is the source's, never one this change adds).
	originals := base(bag, spec.keep)
	if err := mutate(); err != nil {
		return false, err
	}
	if bytes.Equal(before, baseBytes(bag, spec.keep)) {
		return false, nil
	}
	if rec := model.ChildW(bag, spec.record); rec != nil {
		return true, dropReverted(h, bag, rec, spec.keep)
	}
	// The record is parsed whole, its snapshot the base properties'
	// bytes before the change, and placed last: every container's record
	// ends it, after the extensions the schema does not name too.
	var frag bytes.Buffer
	frag.WriteString("<w:" + spec.record)
	for _, a := range recordAttrs(bag, spec.record, r.author, r.date) {
		frag.WriteString(" " + a[0] + `="` + xmlscan.EscapeAttr(a[1], '"') + `"`)
	}
	frag.WriteString("><w:" + bag.Local() + ">")
	frag.Write(before)
	frag.WriteString("</w:" + bag.Local() + "></w:" + spec.record + ">")
	nodes, err := h.Workspace().Parse(bag, frag.Bytes(), wordNS)
	if err != nil || len(nodes) != 1 {
		return true, fmt.Errorf("%w: the property snapshot does not parse: %w", ErrRevise, err)
	}
	// The snapshot's container is a copy of bag, so a fault bag already
	// had in its own content (a child repeated or out of order) is
	// bag's; its children are copies of the originals.
	snap := model.ChildW(nodes[0], bag.Local())
	h.Workspace().RecordCopy(snap, bag)
	h.Workspace().RecordCopies(snap, originals)
	if err := h.PlaceAt(bag, nodes[0], afterElements(bag)); err != nil {
		return true, fmt.Errorf("%w: %w", ErrRevise, err)
	}
	r.note(h, nodes[0])
	// The snapshot keeps the marks of a pending numbering, whose ids the
	// properties still have.
	r.noteCopies(h, snap)
	return true, nil
}

// afterElements returns the node right after e's last element child, the
// place to put a child that ends e's elements before: nil, the end of e,
// when no text or comment follows that child or e has no element.
func afterElements(e *tree.Node) *tree.Node {
	var last *tree.Node
	for c := range e.ElementsSeq() {
		last = c
	}
	if last == nil {
		return nil
	}
	return last.NextSibling()
}

// dropReverted removes property-change record rec of container bag when
// this plan made it (edit.Workspace.Made) and bag's base
// properties are again those of its snapshot: accepting or rejecting it
// would give the same properties. A record the input had stays.
func dropReverted(h *edit.Handle, bag, rec *tree.Node, keep []string) error {
	snap := model.ChildW(rec, bag.Local())
	if snap == nil {
		return nil
	}
	if !bytes.Equal(unmarked(snap.Elements()), unmarked(base(bag, keep))) {
		return nil
	}
	// Asked of the workspace, not of the part's tree: a private copy has
	// no part (paragraph.replace's unchanged).
	if !h.Workspace().Made(rec) {
		return nil
	}
	return h.RemoveNode(rec)
}

// Finish ends the operation. In Track mode it gives the authored
// revisions still in the document their ids: each part's highest revision
// id plus one, and not below the floor's next id when SetFloor gave one,
// then upwards, in document order, and past model.MaxRevisionID the lowest
// free ids. In Direct mode it accepts
// exactly the authored revisions. In either mode it then removes the
// hyperlinks whose content the operation deleted and that it leaves
// without content (dropLinks: rulings B8, R9, as revision.accept does).
// It returns how many revisions it numbered or accepted.
func (r *Reviser) Finish() (int, error) {
	byPart := map[*tree.Node][]authored{}
	var roots []*tree.Node
	for _, a := range r.ledger {
		root := rootOf(a.n)
		if root == nil {
			continue // removed since
		}
		if _, ok := byPart[root]; !ok {
			roots = append(roots, root)
		}
		byPart[root] = append(byPart[root], a)
	}
	total := 0
	for _, root := range roots {
		entries := byPart[root]
		if r.mode == Direct {
			// Each revision is accepted through the handle it was
			// authored with: an operation may author through several
			// regions, and one region's handle refuses another's
			// content. One handle's revisions settle together, in the
			// order the handles were first used.
			var handles []*edit.Handle
			mine := map[*edit.Handle]map[*tree.Node]bool{}
			for _, a := range entries {
				if mine[a.h] == nil {
					mine[a.h] = map[*tree.Node]bool{}
					handles = append(handles, a.h)
				}
				mine[a.h][a.n] = true
			}
			scope := root
			if b := model.ChildW(root, "body"); b != nil {
				scope = b
			}
			for _, h := range handles {
				sel := mine[h]
				n, err := Settle(h, scope, Options{Accept: true, Select: func(n *tree.Node) bool { return sel[n] }, Join: r.join, DropEmptiedRecordProps: true})
				if err != nil {
					return total, err
				}
				total += n
			}
			continue
		}
		// Each revision is numbered through the handle it was authored
		// with, for the same reason.
		handle := map[*tree.Node]*edit.Handle{}
		mine := map[*tree.Node]bool{}
		for _, a := range entries {
			handle[a.n], mine[a.n] = a.h, true
		}
		top, ordered, seen := revisionIDs(root, mine)
		r.visited += seen
		next := top + 1
		if r.floor != nil && len(ordered) > 0 {
			f, err := r.floor.NextRevisionID()
			if err != nil {
				return total, fmt.Errorf("%w: %w", ErrRevise, err)
			}
			next = max(next, f)
		}
		var used map[uint64]bool // the part's ids, read once next has run out
		var free uint64
		for _, n := range ordered {
			id := next
			if id <= model.MaxRevisionID {
				next++
			} else {
				if used == nil {
					used = usedRevisionIDs(root)
					r.visited += seen
				}
				for {
					free++
					id = free
					if r.floor != nil {
						f, err := r.floor.FreeRevisionID()
						if err != nil {
							return total, fmt.Errorf("%w: %w", ErrRevise, err)
						}
						id = f
					}
					if !used[id] {
						break
					}
				}
			}
			if err := handle[n].SetNodeAttr(n, idName(n), strconv.FormatUint(id, 10)); err != nil {
				return total, fmt.Errorf("%w: %w", ErrRevise, err)
			}
			total++
		}
		if r.floor != nil && len(ordered) > 0 {
			r.floor.ReserveRevisionIDs(next - 1)
		}
	}
	if err := r.dropLinks(); err != nil {
		return total, err
	}
	if r.mode == Direct {
		if err := r.dropEmptyShells(); err != nil {
			return total, err
		}
	}
	r.ledger, r.shells, r.links = nil, nil, nil
	return total, nil
}

// rootOf returns the root element of the document n is attached to, or
// nil when n is detached.
func rootOf(n *tree.Node) *tree.Node {
	for p := n; p != nil; p = p.Parent() {
		if pp := p.Parent(); pp != nil && pp.Kind() == tree.DocumentNode {
			return p
		}
	}
	return nil
}

// revisionIDTags are the revision elements whose w:id the revision ids
// share (revision range markers pair under their own ids and count only
// through the floor, SetFloor; ruling B56), by local name.
var revisionIDTags = map[string]bool{
	"ins": true, "del": true, "cellIns": true, "cellDel": true, "cellMerge": true, "moveFrom": true, "moveTo": true, "rPrChange": true,
	"pPrChange": true, "tblPrChange": true, "trPrChange": true, "tcPrChange": true, "sectPrChange": true, "tblGridChange": true,
	"numberingChange": true, "tblPrExChange": true,
}

// isRevisionIDTag reports whether n is one of the revisionIDTags (as
// model.IsW: by local name, then in no namespace or WordprocessingML).
func isRevisionIDTag(n *tree.Node) bool {
	return model.IsElement(n) && revisionIDTags[n.Local()] && (n.Space() == "" || model.WordML.Has(n))
}

// revisionIDs walks root once: it returns the highest decimal revision id
// up to model.MaxRevisionID under root, leaving out the elements in mine
// (0 when there is none),
// the elements in mine in document order, and the nodes it visited.
func revisionIDs(root *tree.Node, mine map[*tree.Node]bool) (uint64, []*tree.Node, int) {
	var top uint64
	var ordered []*tree.Node
	seen := 0
	root.Walk(func(n *tree.Node) bool {
		seen++
		if mine[n] {
			ordered = append(ordered, n)
			return true
		}
		if !isRevisionIDTag(n) {
			return true
		}
		if v, ok := model.ParseRevisionID(model.AttrOr(n, "id")); ok && v > top {
			top = v
		}
		return true
	})
	return top, ordered, seen
}

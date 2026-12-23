// Package revise is the docx revision core: Settle, the one engine that
// accepts or rejects tracked changes (for the projection's settled views,
// revision_settle and direct mode), and the Reviser, which authors an
// operation's revisions and keeps the ledger direct mode accepts.
package revise

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Options say what Settle settles and how.
type Options struct {
	// Accept accepts the selected revisions; otherwise they are rejected.
	Accept bool
	// Select picks the revision elements to settle; nil selects all. It
	// is asked about content wrappers (w:ins, w:del, w:moveTo,
	// w:moveFrom), paragraph-mark and row markers, cell markers
	// (w:cellIns, w:cellDel) and property-change records.
	Select func(rev *tree.Node) bool
	// Join, when set, is called before a paragraph mark's join moves
	// absorbed's content into survivor: the workspace records the join
	// and moves the identity (docx edit's JoinParagraphs).
	Join func(h *edit.Handle, survivor, absorbed *tree.Node) error
	// Moved, when set, is called when a join moves a paragraph's identity
	// to the next paragraph (docxedit.IdentityMoves): for a private copy,
	// whose views key paragraphs by identity.
	Moved func(from, to *tree.Node)
	// DropEmptiedLinks removes a w:hyperlink that settling a content
	// wrapper inside it leaves without content (its range markers stay,
	// in its place), and the w:rPr of a paragraph mark that settling the
	// mark's revision or its w:rPrChange leaves empty, with its w:pPr
	// when that is left empty too: revision.accept and revision.reject,
	// and the views that show what they leave (docxdriver leaves the
	// empty link and the empty mark properties). A tracked
	// paragraph.insert creates them to hold its mark's w:ins, a tracked
	// paragraph.delete its mark's w:del and w:rPrChange, and direct mode
	// drops them (R9); rejecting restores the input's bytes (R2).
	DropEmptiedLinks bool
	// DropEmptiedRecordProps removes, without DropEmptiedLinks, only the
	// w:rPr of a paragraph mark that settling its w:rPrChange leaves
	// empty, with its w:pPr when that is left empty too: the Reviser's
	// direct mode, where an operation that swaps a mark's formatting
	// (paragraph.delete's adopted mark, ruling B37) can empty properties
	// the input held, which direct mode never writes (R9).
	DropEmptiedRecordProps bool
}

// Scope is what Settle settles in a part: its w:body, or its root element
// (a header, footer or note part).
func Scope(x *model.XML) *tree.Node {
	if b := x.Body(); b != nil {
		return b
	}
	return x.Root()
}

// ErrSettle wraps a tree operation that failed while settling.
var ErrSettle = errors.New("settle")

// wrap wraps err with the settle error, preserving nil.
func wrap(err error) error {
	if err == nil {
		return nil
	}
	return fmt.Errorf("%w: %w", ErrSettle, err)
}

// settler is one Settle run over one part.
type settler struct {
	h *edit.Handle
	unedited
	accept bool
	sel    func(*tree.Node) bool
	moved  func(from, to *tree.Node)
	join   func(h *edit.Handle, survivor, absorbed *tree.Node) error
	count  int
	// moves are the ids of settled move revisions, whose range markers
	// go with them.
	moves map[string]bool
	// short are rows that lost a cell, padded at the end.
	short []*tree.Node
	// dropLinks is Options.DropEmptiedLinks; links are the hyperlinks
	// and simple fields that held a settled content wrapper (noteEmptied).
	dropLinks bool
	links     []*tree.Node
	// markProps are the paragraph mark w:rPr elements that held a
	// settled mark revision (kept when dropLinks) or w:rPrChange (kept
	// when dropRecordProps).
	markProps []*tree.Node
	// paraProps are the paragraph w:pPr elements that held a settled
	// w:pPrChange (kept when dropRecordProps).
	paraProps []*tree.Node
	// dropRecordProps is Options.DropEmptiedLinks or
	// Options.DropEmptiedRecordProps.
	dropRecordProps bool
	// maths are the equations (m:oMath) that held a settled revision
	// whose content went.
	maths []*tree.Node
}

// unedited are the branches of mc:AlternateContent under scope that no
// operation changes (model.TextBoxes.Unedited), found when first asked for.
type unedited struct {
	scope    *tree.Node
	branches map[*tree.Node]bool
}

// left reports whether n lies in one of them.
func (u *unedited) left(n *tree.Node) bool {
	if u.branches == nil {
		u.branches = model.FindTextBoxes(u.scope).Unedited()
	}
	if len(u.branches) == 0 {
		return false
	}
	for a := n; a != nil && a != u.scope; a = a.Parent() {
		if u.branches[a] {
			return true
		}
	}
	return false
}

// picked reports whether this settler selects node n.
func (s *settler) picked(n *tree.Node) bool { return (s.sel == nil || s.sel(n)) && !s.left(n) }

// remove removes element n; whitespace text is left where it is.
func (s *settler) remove(n *tree.Node) error {
	if n.Parent() == nil || n.Kind() != tree.ElementNode {
		return nil
	}
	return wrap(s.h.RemoveNode(n))
}

// Settle accepts or rejects the selected revisions under scope (a part's
// w:body, or its root element for a header, footer or note part), the one
// engine behind the projection's final and original views, revision_settle
// and the direct mode of tracked operations (docxdriver 0.5.2's
// accept_reject_all, accept_reject_one and accept_new_revisions, which
// differ from each other; see docs/design.md). It returns how many
// revisions it settled, as docxdriver counts them.
//
// The order is docxdriver's: table rows (a row that goes takes its
// revisions with it), content wrappers first first (then the equations
// they left empty and, when asked, the hyperlinks they left empty), paragraph marks last
// first (a join consumes the next paragraph), cells, property records, the
// marks of inserted numbering;
// then rows that lost a cell are padded with w:gridAfter and the range
// markers of settled moves go. Every change goes through h, a region (a
// story, a range, or a private copy) whose write set covers the scope.
func Settle(h *edit.Handle, scope *tree.Node, o Options) (int, error) {
	s := &settler{h: h, unedited: unedited{scope: scope}, accept: o.Accept, sel: o.Select, moved: o.Moved, join: o.Join, moves: map[string]bool{}, dropLinks: o.DropEmptiedLinks,
		dropRecordProps: o.DropEmptiedLinks || o.DropEmptiedRecordProps}
	if scope == nil {
		return 0, nil
	}
	for _, step := range []func(*tree.Node) error{s.rows, s.content, s.emptiedMath, s.emptiedLinks, s.marks, s.cells, s.properties, s.merges, s.numbering, s.emptiedMarkProps, s.pad, s.moveMarkers} {
		if err := step(scope); err != nil {
			return s.count, err
		}
	}
	return s.count, nil
}

// noteMove records a settled move revision's id.
func (s *settler) noteMove(rev *tree.Node) {
	if model.IsLocal(rev, "moveFrom") || model.IsLocal(rev, "moveTo") {
		if id, ok := model.Attr(rev, "id"); ok {
			s.moves[id] = true
		}
	}
}

// ancestor returns the nearest ancestor of n (excluding n) that is IsW
// local, or nil.
func ancestor(n *tree.Node, local string) *tree.Node {
	for p := n.Parent(); p != nil; p = p.Parent() {
		if model.IsW(p, local) {
			return p
		}
	}
	return nil
}

// firstDescendant returns scope's first descendant satisfying keep, or nil.
func firstDescendant(scope *tree.Node, keep func(*tree.Node) bool) *tree.Node {
	var found *tree.Node
	scope.Walk(func(n *tree.Node) bool {
		if found != nil {
			return false
		}
		if n != scope && keep(n) {
			found = n
			return false
		}
		return true
	})
	return found
}

// each calls settle for the descendants of scope that keep picks, in
// document order: for those still under scope when their turn comes, as
// settling one can take others with it. Settling never adds one, so one
// walk finds them all.
func each(scope *tree.Node, keep func(*tree.Node) bool, settle func(*tree.Node) error) error {
	for _, n := range model.Descendants(scope, keep) {
		if !model.Within(n, scope) {
			continue
		}
		if err := settle(n); err != nil {
			return err
		}
	}
	return nil
}

// rows settles table row insertions and deletions: the row goes on a
// rejected insertion or an accepted deletion (and its table with its last
// row), otherwise only the marker does; a row can hold both markers.
func (s *settler) rows(scope *tree.Node) error {
	marked := func(n *tree.Node) bool {
		return model.IsW(n, "tr") && slices.ContainsFunc(model.RowRevisions(n), s.picked)
	}
	return each(scope, marked, func(row *tree.Node) error {
		for _, m := range model.RowRevisions(row) {
			if !s.picked(m) {
				continue
			}
			s.count++
			if err := s.resolveRow(row, m); err != nil {
				return err
			}
			if row.Parent() == nil {
				return nil
			}
		}
		return nil
	})
}

// resolveRow settles marker, a revision of row, removing the row or the marker.
func (s *settler) resolveRow(row, marker *tree.Node) error {
	if model.IsW(marker, "del") == s.accept {
		table := ancestor(row, "tbl")
		if err := s.remove(row); err != nil {
			return err
		}
		if table != nil && !hasRow(table) {
			return s.remove(table)
		}
		return nil
	}
	trpr := marker.Parent()
	if err := s.remove(marker); err != nil {
		return err
	}
	if trpr != nil && len(trpr.Elements()) == 0 && len(trpr.Attrs()) == 0 {
		return s.remove(trpr)
	}
	return nil
}

// content settles the content wrappers (not the paragraph-mark markers) of
// the story paragraphs, first first: an accepted insertion or rejected
// deletion is unwrapped, the others go with their content.
func (s *settler) content(scope *tree.Node) error {
	for _, para := range model.ParagraphsIn(scope) {
		p := para.Node
		if err := each(p, func(n *tree.Node) bool {
			return (model.IsRevIns(n) || model.IsRevDel(n)) && !model.InsidePPr(n, p) && s.picked(n)
		}, func(w *tree.Node) error {
			s.count++
			s.noteMove(w)
			return s.resolveContent(w)
		}); err != nil {
			return err
		}
	}
	return nil
}

// resolveContent settles one content wrapper under accept or reject.
func (s *settler) resolveContent(w *tree.Node) error {
	s.noteEmptied(w)
	if model.IsRevIns(w) != s.accept {
		s.noteMath(w)
		if st := mathControl(w); st != nil {
			return s.removeControl(st)
		}
		return s.removeContent(w)
	}
	if !s.accept {
		// A rejected deletion: its deleted text and field code are live
		// again.
		for _, c := range slices.Clone(w.Children()) {
			if err := s.undeleteLeaves(c); err != nil {
				return err
			}
		}
	}
	return wrap(s.h.Unwrap(w))
}

// marks settles the selected paragraph-mark revisions, a text box's
// included, the last
// paragraph's first: a joined mark moves the paragraph's content to the
// front of the next paragraph, whose mark and identity win; a rejected
// inserted paragraph with nothing to join goes.
func (s *settler) marks(scope *tree.Node) error {
	mark := func(p *tree.Node) *tree.Node {
		if m := model.ParagraphMarkDel(p); m != nil && s.picked(m) {
			return m
		}
		if m := model.ParagraphMarkIns(p); m != nil && s.picked(m) {
			return m
		}
		return nil
	}
	for _, p := range slices.Backward(everyParagraph(scope)) {
		for p.Parent() != nil {
			m := mark(p)
			if m == nil {
				break
			}
			s.count++
			s.noteMove(m)
			if err := s.resolveMark(p, m); err != nil {
				return err
			}
		}
	}
	return nil
}

// everyParagraph returns the story paragraphs under scope, then those of
// every text box there, stored copies included.
func everyParagraph(scope *tree.Node) []*tree.Node {
	var out []*tree.Node
	for _, root := range append([]*tree.Node{scope}, model.Descendants(scope, func(n *tree.Node) bool { return model.IsW(n, "txbxContent") })...) {
		for _, p := range model.ParagraphsIn(root) {
			out = append(out, p.Node)
		}
	}
	return out
}

// onlyProperties reports whether paragraph p holds only paragraph properties.
func onlyProperties(p *tree.Node) bool {
	for _, c := range p.Children() {
		if model.IsElement(c) && !model.IsW(c, "pPr") {
			return false
		}
	}
	return true
}

// resolveMark settles one paragraph mark revision, joining paragraphs when needed.
func (s *settler) resolveMark(p, m *tree.Node) error {
	ins := model.IsLocal(m, "ins") || model.IsLocal(m, "moveTo")
	join := s.accept != ins
	vanishes := !s.accept && model.RejectedInsertionVanishes(p) && onlyProperties(p)
	if s.dropLinks && m.Parent() != nil {
		s.markProps = append(s.markProps, m.Parent())
	}
	if err := s.remove(m); err != nil {
		return err
	}
	if vanishes {
		return s.remove(p)
	}
	if !join {
		return nil
	}
	next := model.ParagraphJoinTarget(p)
	if next == nil {
		return nil
	}
	if s.join != nil {
		if err := s.join(s.h, next, p); err != nil {
			return wrap(err)
		}
	}
	if s.moved != nil && docxedit.IdentityMoves(p, next) {
		s.moved(p, next)
	}
	var anchor *tree.Node
	for _, c := range next.Children() {
		if !model.IsW(c, "pPr") && c.Kind() == tree.ElementNode {
			anchor = c
			break
		}
	}
	for _, c := range slices.Clone(p.Children()) {
		if model.IsW(c, "pPr") || c.Kind() != tree.ElementNode {
			continue
		}
		var err error
		if anchor != nil {
			err = s.h.PutBefore(c, anchor)
		} else {
			err = s.h.Append(next, c)
		}
		if err != nil {
			return wrap(err)
		}
	}
	return s.remove(p)
}

// emptiedMarkProps removes each paragraph mark w:rPr that held a settled
// mark revision or w:rPrChange and is still in its document with no
// attributes and no child elements, then its w:pPr when that is left the
// same way, and each paragraph w:pPr that held a settled w:pPrChange
// and is left empty (Options.DropEmptiedLinks, DropEmptiedRecordProps). They
// held the revision before settling, so an empty w:rPr or w:pPr the
// input had is never one of them (R4).
func (s *settler) emptiedMarkProps(*tree.Node) error {
	empty := func(n *tree.Node) bool { return len(n.Attrs()) == 0 && len(n.Elements()) == 0 }
	for _, rpr := range s.markProps {
		if !attached(rpr) || !empty(rpr) {
			continue
		}
		ppr := rpr.Parent()
		if err := s.remove(rpr); err != nil {
			return err
		}
		if ppr != nil && model.IsW(ppr, "pPr") && attached(ppr) && empty(ppr) {
			if err := s.remove(ppr); err != nil {
				return err
			}
		}
	}
	for _, ppr := range s.paraProps {
		if attached(ppr) && empty(ppr) {
			if err := s.remove(ppr); err != nil {
				return err
			}
		}
	}
	return nil
}

// cells settles the selected tracked cell insertions and deletions: the
// marker sits in the cell's w:tcPr, and the cell goes on a rejected
// insertion or an accepted deletion.
func (s *settler) cells(scope *tree.Node) error {
	return each(scope, func(n *tree.Node) bool {
		return isCellMark(n) && !model.IsW(n, "cellMerge") && s.picked(n)
	}, func(m *tree.Node) error {
		s.count++
		cell := m.Parent().Parent()
		if s.accept != model.IsW(m, "cellDel") || cell == nil {
			return s.remove(m)
		}
		return s.removeCell(cell)
	})
}

// mergeStates are the w:vMerge values of a w:cellMerge's states.
var mergeStates = map[string]string{"rest": "restart", "cont": "continue"}

// merges settles the selected tracked vertical merges and splits: a
// w:cellMerge in a cell's w:tcPr gives the cell's state after the change
// (w:vMerge) and before it (w:vMergeOrig), none when the attribute is
// absent; accept writes the first as the cell's own w:vMerge, reject the
// second. A record that gives neither only goes. It runs after the
// property records, whose snapshots replace the cell's properties.
func (s *settler) merges(scope *tree.Node) error {
	return each(scope, func(n *tree.Node) bool { return isCellMark(n) && model.IsW(n, "cellMerge") && s.picked(n) }, func(m *tree.Node) error {
		s.count++
		return s.resolveMerge(m)
	})
}

// resolveMerge settles one w:cellMerge, dropping cell properties it
// leaves empty.
func (s *settler) resolveMerge(m *tree.Node) error {
	tcpr := m.Parent()
	state, other := model.AttrOr(m, "vMerge"), model.AttrOr(m, "vMergeOrig")
	if !s.accept {
		state, other = other, state
	}
	if err := s.remove(m); err != nil {
		return err
	}
	if value, known := mergeStates[state]; known {
		own, err := s.h.EnsureIn(tcpr, docxedit.W("vMerge"))
		if err != nil {
			return wrap(err)
		}
		return wrap(s.h.SetNodeAttr(own, wName(own, "val"), value))
	}
	if own := model.ChildW(tcpr, "vMerge"); own != nil && state == "" && other != "" {
		if err := s.remove(own); err != nil {
			return err
		}
	}
	if len(tcpr.Elements()) == 0 && len(tcpr.Attrs()) == 0 {
		return s.remove(tcpr)
	}
	return nil
}

// rowCells returns row's cells, through content controls, but not those
// of tables nested in them.
func rowCells(row *tree.Node) []*tree.Node {
	return model.Descendants(row, func(n *tree.Node) bool { return model.IsW(n, "tc") && ancestor(n, "tr") == row })
}

// hasRow reports whether table has a row of its own, directly or in a
// content control; the rows of tables nested in it do not count.
func hasRow(table *tree.Node) bool {
	return model.ChildW(table, "tr") != nil ||
		firstDescendant(table, func(n *tree.Node) bool { return model.IsW(n, "tr") && ancestor(n, "tbl") == table }) != nil
}

// removeCell removes a cell (and a content control holding only it); a row
// left without cells goes, and a table left without rows becomes an empty
// paragraph. A row that remains is padded at the end.
func (s *settler) removeCell(cell *tree.Node) error {
	row := ancestor(cell, "tr")
	target := cell
	for p := target.Parent(); p != nil && model.IsW(p, "sdtContent") && len(p.Elements()) == 1; p = target.Parent() {
		if p.Parent() != nil {
			target = p.Parent()
		} else {
			target = p
			break
		}
	}
	if err := s.remove(target); err != nil {
		return err
	}
	if row == nil {
		return nil
	}
	if len(rowCells(row)) > 0 {
		s.short = append(s.short, row)
		return nil
	}
	table := ancestor(row, "tbl")
	if err := s.remove(row); err != nil {
		return err
	}
	if table == nil || table.Parent() == nil {
		return nil
	}
	if hasRow(table) {
		return nil
	}
	// The table becomes an empty paragraph in its place.
	_, err := s.h.ReplaceWithNew(table, docxedit.W("p"))
	return wrap(err)
}

// pad raises the w:gridAfter of each row that lost a cell so that its
// cells and padding cover the table grid, the way Word writes a short row
// (revisions.rs pad_short_row).
func (s *settler) pad(*tree.Node) error {
	for _, row := range s.short {
		if err := s.padRow(row); err != nil {
			return err
		}
	}
	return nil
}

// gridValue returns child name's value, or def when it cannot be read.
func gridValue(parent *tree.Node, name string, def int64) int64 {
	if parent == nil {
		return def
	}
	n := model.ChildW(parent, name)
	if n == nil {
		return def
	}
	v, ok := model.Attr(n, "val")
	if !ok {
		return def
	}
	i, err := strconv.ParseInt(strings.TrimSpace(v), 10, 64)
	if err != nil {
		return def
	}
	return i
}

// attached reports whether node n is attached to a document.
func attached(n *tree.Node) bool {
	for p := n; p != nil; p = p.Parent() {
		if p.Kind() == tree.DocumentNode {
			return true
		}
	}
	return false
}

// padRow pads a short row's grid coverage with w:gridAfter.
func (s *settler) padRow(row *tree.Node) error {
	table := ancestor(row, "tbl")
	if table == nil || !attached(row) {
		return nil
	}
	var columns int64
	if grid := model.ChildW(table, "tblGrid"); grid != nil {
		for _, c := range grid.Children() {
			if model.IsW(c, "gridCol") {
				columns++
			}
		}
	}
	trpr := model.ChildW(row, "trPr")
	after := gridValue(trpr, "gridAfter", 0)
	position := gridValue(trpr, "gridBefore", 0) + after
	for _, cell := range rowCells(row) {
		position += gridValue(model.ChildW(cell, "tcPr"), "gridSpan", 1)
	}
	if columns == 0 || position >= columns {
		return nil
	}
	return wrap(s.setGridAfter(row, trpr, after+columns-position))
}

// setGridAfter gives row the w:gridAfter value v, first in its w:trPr as
// Word writes a short row. CT_TrPrBase is a repeated choice the schema
// cannot place in, so the row's w:trPr is rebuilt (same name, same
// place) with the padding first and its other properties as they were.
func (s *settler) setGridAfter(row, trpr *tree.Node, v int64) error {
	if trpr == nil {
		n, err := s.h.EnsureIn(row, docxedit.W("trPr"))
		if err != nil {
			return err
		}
		trpr = n
	}
	var frag strings.Builder
	frag.WriteString(`<w:trPr><w:gridAfter w:val="` + strconv.FormatInt(v, 10) + `"/>`)
	var kept []*tree.Node
	for _, c := range trpr.Children() {
		if !model.IsW(c, "gridAfter") {
			frag.Write(c.Bytes())
			if c.Kind() == tree.ElementNode {
				kept = append(kept, c)
			}
		}
	}
	frag.WriteString(`</w:trPr>`)
	nodes, err := s.h.Workspace().Parse(row, []byte(frag.String()), wordNS)
	if err != nil {
		return err
	}
	if len(nodes) != 1 {
		return errors.New("revise: the rebuilt row properties did not parse as one element")
	}
	// The kept properties are copies (their faults stay theirs); the
	// padding is new.
	ws := s.h.Workspace()
	ws.RecordCopy(nodes[0], trpr)
	if els := nodes[0].Elements(); len(els) == len(kept)+1 {
		for i, c := range kept {
			ws.RecordCopy(els[i+1], c)
		}
	}
	return s.h.ReplaceWith(trpr, nodes[0])
}

// moveRangeMarkers are the milestones of a move's source and destination.
var moveRangeMarkers = []string{"moveFromRangeStart", "moveFromRangeEnd", "moveToRangeStart", "moveToRangeEnd"}

// moveMarkers removes move range markers: all of them when everything is
// settled, else those of the settled moves.
func (s *settler) moveMarkers(scope *tree.Node) error {
	markers := model.Descendants(scope, func(n *tree.Node) bool {
		if !slices.ContainsFunc(moveRangeMarkers, func(l string) bool { return model.IsW(n, l) }) {
			return false
		}
		if s.sel != nil {
			if id, ok := model.Attr(n, "id"); !ok || !s.moves[id] {
				return false
			}
		}
		return !s.left(n)
	})
	for _, m := range markers {
		if err := s.remove(m); err != nil {
			return err
		}
	}
	return nil
}

// wName is the qualified name of WordprocessingML attribute local on an
// element at n: with the prefix bound to the main namespace there, or
// unqualified when that namespace is the default one.
func wName(n *tree.Node, local string) string {
	for _, uri := range model.WordML.URIs {
		if p, ok := n.LookupNamespace(uri); ok && p != "" {
			return p + ":" + local
		}
	}
	return "w:" + local
}

// wordNS binds the prefix w of a fragment to parse to the main namespace,
// whatever prefix the document has for it.
var wordNS = map[string]string{"w": model.NSW}

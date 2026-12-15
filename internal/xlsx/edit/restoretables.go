package edit

import (
	"bytes"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// A table deleted and made again as read showed it (rulings R2: a plan
// after which read shows what it showed before writes nothing; R2(b):
// a write of the value the input held restores the input's own bytes).
// table.delete removes the table part, the sheet's relationship to it,
// its content-type override and its tablePart; table.add makes a new
// part, relationship, override and tablePart. When a table the plan
// made reads as a table it deleted from the same sheet, Finish takes
// the made one out again and puts the deleted one's input bytes back:
// its part, its Relationship and Override elements (the detached input
// elements themselves, beside the neighbours they had) and the sheet's
// tableParts as the input held it.

// tableKey is what read and table.add say about a table: read's name,
// range, header and totals rows and column names, and the style
// table.add sets (tableStyleInfo@name), plus table@id, which must stay
// unique.
type tableKey struct {
	t     sml.Table
	style string
	id    string
}

// same reports whether a and b read the same and have the same style.
func (a tableKey) same(b tableKey) bool {
	return a.t.Name == b.t.Name && a.t.Ref == b.t.Ref && a.t.HeaderRows == b.t.HeaderRows &&
		a.t.TotalsRows == b.t.TotalsRows && slices.Equal(a.t.Columns, b.t.Columns) && a.style == b.style
}

// tableDrop is a table part a plan removed (Sheet.DropRelPart): the
// sheet's part, the relationship id and table part, the part's input
// bytes and key, and the detached Relationship and Override elements
// with the element neighbours each had when it went.
type tableDrop struct {
	sheet, rid, part string
	text             []byte
	key              tableKey
	rel, relPrev     *tree.Node
	relNext          *tree.Node
	ct, ctPrev       *tree.Node
	ctNext           *tree.Node
	revived          bool
}

// tableMade is a table part a plan added (Sheet.AddTablePart).
type tableMade struct{ sheet, rid, part string }

// tableKeyOf reads part's key from its tree. ok is false when the part
// does not parse or is not a table.
func (w *Workspace) tableKeyOf(part string) (tableKey, bool) {
	doc, err := w.smallTree(part)
	if err != nil || doc.Root() == nil {
		return tableKey{}, false
	}
	root := doc.Root()
	t, err := sml.ParseTable(root)
	if err != nil {
		return tableKey{}, false
	}
	k := tableKey{t: t}
	k.id, _ = root.Attr("id")
	if si := root.Child(root.Space(), "tableStyleInfo"); si != nil {
		k.style, _ = si.Attr("name")
	}
	return k, true
}

// noteTableDrop records relationship rid of the sheet and its part, when
// it is a table part the plan has not changed, before DropRelPart
// removes them. Anything it cannot read is not recorded: such a table
// is never put back.
func (s *Sheet) noteTableDrop(rid, part string) {
	w := s.w
	rels, err := w.pkg.Rels(s.ref.Part)
	if err != nil {
		return
	}
	r, ok := rels.Get(rid)
	if !ok || !ctypes.Is(r.Type, ctypes.RelTable) || !w.pkg.Has(part) {
		return
	}
	pt, err := w.pkg.Part(part)
	if err != nil {
		return
	}
	orig, err := pt.Original()
	if err != nil {
		return
	}
	cur, err := pt.Bytes()
	if err != nil || !bytes.Equal(orig, cur) {
		return
	}
	key, ok := w.tableKeyOf(part)
	if !ok {
		return
	}
	d := tableDrop{sheet: s.ref.Part, rid: rid, part: part, text: orig, key: key}
	d.rel, d.relPrev, d.relNext = w.findChild(rels.Name(), "Relationship", "Id", func(v string) bool { return v == rid })
	d.ct, d.ctPrev, d.ctNext = w.findChild(opc.ContentTypesName, "Override", "PartName", func(v string) bool { return opc.PartKey(v) == opc.PartKey(part) })
	if d.rel == nil {
		return
	}
	w.dropped = append(w.dropped, d)
}

// findChild returns the first child element of part's root named local
// whose attribute attr matches, with its previous and next element
// siblings; nil when there is none.
func (w *Workspace) findChild(part, local, attr string, match func(string) bool) (e, prev, next *tree.Node) {
	doc, err := w.core.Tree(part)
	if err != nil || doc.Root() == nil {
		return nil, nil, nil
	}
	for c := range doc.Root().ElementsSeq() {
		if c.Local() == local {
			if v, ok := c.Attr(attr); ok && match(v) {
				return c, elemPrev(c), elemNext(c)
			}
		}
	}
	return nil, nil, nil
}

// elemNext returns the element after e among its parent's children.
func elemNext(e *tree.Node) *tree.Node { return elemSibling(e, (*tree.Node).NextSibling) }

// elemPrev returns the element before e among its parent's children.
func elemPrev(e *tree.Node) *tree.Node { return elemSibling(e, (*tree.Node).PrevSibling) }

// elemSibling returns the first element step reaches from e, or nil.
func elemSibling(e *tree.Node, step func(*tree.Node) *tree.Node) *tree.Node {
	s := step(e)
	for s != nil && s.Kind() != tree.ElementNode {
		s = step(s)
	}
	return s
}

// tablePair is a made table and the dropped one it reads as.
type tablePair struct {
	made tableMade
	drop int // index into Workspace.dropped
}

// reviveTables puts back each table the plan deleted and made again as
// read shows it, on the same sheet with the same style (Finish, before
// the sheets are flushed). A sheet whose tableParts would not then be
// the input's (another table added or deleted there) keeps the made
// tables, as does a table whose input id another table of the output
// now has.
func (w *Workspace) reviveTables() error {
	if len(w.dropped) == 0 || len(w.made) == 0 {
		return nil
	}
	bySheet := map[string][]tablePair{}
	var order []string
	for _, m := range w.made {
		if !w.pkg.Has(m.part) {
			continue
		}
		mk, ok := w.tableKeyOf(m.part)
		if !ok {
			continue
		}
		for i := range w.dropped {
			d := &w.dropped[i]
			if d.revived || d.sheet != m.sheet || !d.key.same(mk) || slices.ContainsFunc(bySheet[m.sheet], func(p tablePair) bool { return p.drop == i }) {
				continue
			}
			if bySheet[m.sheet] == nil {
				order = append(order, m.sheet)
			}
			bySheet[m.sheet] = append(bySheet[m.sheet], tablePair{made: m, drop: i})
			break
		}
	}
	for _, sp := range order {
		if err := w.reviveOn(sp, bySheet[sp]); err != nil {
			return err
		}
	}
	return nil
}

// reviveOn puts back the dropped tables of pairs, all on the sheet whose
// part is sheetPart, when the sheet's tableParts then lists what the
// input's did and no other table of the output has a revived table's
// id.
func (w *Workspace) reviveOn(sheetPart string, pairs []tablePair) error {
	s, ok := w.open[opc.PartKey(sheetPart)]
	if !ok {
		return nil
	}
	cur, _, err := s.Element("tableParts")
	if err != nil {
		return err
	}
	base, hadBase := s.BaseElement("tableParts")
	if !hadBase {
		return nil
	}
	swap := map[string]string{}
	for _, p := range pairs {
		swap[p.made.rid] = w.dropped[p.drop].rid
	}
	now, ok1 := tablePartIDs(cur)
	was, ok2 := tablePartIDs(base)
	if !ok1 || !ok2 {
		return nil
	}
	for i, id := range now {
		if to, ok := swap[id]; ok {
			now[i] = to
		}
	}
	slices.Sort(now)
	slices.Sort(was)
	if !slices.Equal(now, was) {
		return nil
	}
	if clash, err := w.tableIDClash(pairs); err != nil || clash {
		return err
	}
	for _, p := range pairs {
		if err := s.RemoveRel(p.made.rid); err != nil {
			return err
		}
		if err := w.DeletePart(p.made.part); err != nil {
			return err
		}
	}
	// Each dropped table comes back in the reverse of the order it went,
	// so that every element's neighbours are as they were when it went.
	drops := make([]int, 0, len(pairs))
	for _, p := range pairs {
		drops = append(drops, p.drop)
	}
	slices.Sort(drops)
	slices.Reverse(drops)
	rels, err := w.pkg.Rels(sheetPart)
	if err != nil {
		return err
	}
	for _, i := range drops {
		d := &w.dropped[i]
		if err := w.AddPart(d.part, d.text, ""); err != nil {
			return err
		}
		if err := w.putBack(rels.Name(), d.rel, d.relPrev, d.relNext); err != nil {
			return err
		}
		if d.ct != nil {
			if err := w.putBack(opc.ContentTypesName, d.ct, d.ctPrev, d.ctNext); err != nil {
				return err
			}
		}
		d.revived = true
	}
	if err := w.settleSpace(rels.Name()); err != nil {
		return err
	}
	if err := w.settleSpace(opc.ContentTypesName); err != nil {
		return err
	}
	return s.SetElement("tableParts", base)
}

// putBack inserts the detached input element e into the root of part
// between the neighbours it had (prev, next), when they are still
// neighbours; otherwise after the root's last element. e's bytes are
// the input's, so a part whose other children are as they were is
// written as it was.
func (w *Workspace) putBack(part string, e, prev, next *tree.Node) error {
	doc, err := w.core.Tree(part)
	if err != nil {
		return err
	}
	root := doc.Root()
	w.core.DeclarePart(part)
	var at core.Position
	switch {
	case prev != nil && prev.Parent() == root && elemNext(prev) == next:
		at = core.JustAfter(prev)
	case next != nil && next.Parent() == root && elemPrev(next) == prev:
		at = core.Before(next)
	default:
		at = core.Into(root)
	}
	return w.core.Insert(part, at, e, nil)
}

// tableIDClash reports whether a table part of the output other than the
// made tables of pairs has the id of one of the dropped tables.
func (w *Workspace) tableIDClash(pairs []tablePair) (bool, error) {
	ids := map[string]bool{}
	skip := map[string]bool{}
	for _, p := range pairs {
		ids[w.dropped[p.drop].key.id] = true
		skip[opc.PartKey(p.made.part)] = true
	}
	parts, err := w.PartsOfType(ctypes.CTSpreadsheetmlTable)
	if err != nil {
		return false, err
	}
	for _, p := range parts {
		if skip[opc.PartKey(p)] {
			continue
		}
		if k, ok := w.tableKeyOf(p); ok && ids[k.id] {
			return true, nil
		}
	}
	return false, nil
}

// tablePartIDs returns the relationship ids of the tablePart elements of
// a tableParts element's text, in order; ok is false when the text does
// not lex or a tablePart has no prefixed id.
func tablePartIDs(text string) ([]string, bool) {
	var out []string
	for i := 0; i < len(text); {
		tok, err := xmlscan.Next(text, i)
		if err != nil {
			return nil, false
		}
		i = tok.End
		if !tok.IsElement() || tok.Local(text) != "tablePart" {
			continue
		}
		found := false
		for a := range xmlscan.Attrs(text, tok) {
			if _, local, ok := strings.Cut(a.Name(text), ":"); ok && local == "id" {
				out, found = append(out, a.Value(text)), true
				break
			}
		}
		if !found {
			return nil, false
		}
	}
	return out, true
}

// settleSpace gives part its input bytes back when what the plan left
// differs from them only in the whitespace between elements: a revived
// element is placed beside an element neighbour, and the whitespace an
// indented part keeps around it cannot follow. A part the plan did not
// change, or changed otherwise, is left as it is.
func (w *Workspace) settleSpace(part string) error {
	pt, err := w.pkg.Part(part)
	if err != nil {
		return err
	}
	orig, err := pt.Original()
	if err != nil {
		return err
	}
	cur, err := pt.Bytes()
	if err != nil || bytes.Equal(orig, cur) || !sameButSpace(string(orig), string(cur)) {
		return err
	}
	w.core.DeclarePart(part)
	pt.SetBytes(orig)
	return nil
}

// sameButSpace reports whether a and b are the same tokens once the
// text tokens that are only whitespace are left out.
func sameButSpace(a, b string) bool {
	i, j := 0, 0
	for {
		ta, okA := nextSolid(a, &i)
		tb, okB := nextSolid(b, &j)
		if !okA || !okB {
			return !okA && !okB && i >= len(a) && j >= len(b)
		}
		if ta != tb {
			return false
		}
	}
}

// nextSolid returns the next token of src from *at that is not
// whitespace-only text, and advances *at past it; false at the end or
// when src does not lex.
func nextSolid(src string, at *int) (string, bool) {
	for *at < len(src) {
		tok, err := xmlscan.Next(src, *at)
		if err != nil {
			return "", false
		}
		*at = tok.End
		s := src[tok.Start:tok.End]
		if tok.Kind == xmlscan.Text && strings.TrimSpace(s) == "" {
			continue
		}
		return s, true
	}
	return "", false
}

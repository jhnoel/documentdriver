package edit

import (
	"errors"
	"slices"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Defined names the plan leaves as read showed them (rulings R2, R2(b)).
// name.delete and name.add, name.set, sheet.rename and the structural
// shifts write a name's formula in the tool's own form (an apostrophe
// as ', not &apos;), and name.add appends at the end. Finish compares
// the names the plan leaves with the input's: when they are the same
// names, the definedNames element goes back to the input's bytes (its
// order included); otherwise each name that reads as an input name gets
// that name's input bytes.

// nameKey is what read shows of a definedName: its name, its scope as
// stored (localSheetId), whether it is hidden, and its formula as read
// shows it (formula.Display of the stored text).
func nameKey(e *tree.Node) string {
	name, _ := e.Attr("name")
	local, _ := e.Attr("localSheetId")
	hidden, _ := e.Attr("hidden")
	h := "0"
	if sml.IsTrue(hidden) {
		h = "1"
	}
	return name + "\x00" + local + "\x00" + h + "\x00" + formula.Display(e.Text())
}

// definedNameEls returns the definedName children of c (none for nil).
func definedNameEls(c *tree.Node) []*tree.Node {
	if c == nil {
		return nil
	}
	var out []*tree.Node
	for e := range c.ElementsSeq() {
		if e.Is(c.Space(), "definedName") {
			out = append(out, e)
		}
	}
	return out
}

// restoreNames puts the input's bytes back for the defined names the
// plan leaves as the input had them (Finish, before the flush). Nothing
// is read when the plan did not change the workbook.
func (w *Workspace) restoreNames() error {
	doc, err := w.WorkbookTree()
	if err != nil || !doc.Modified() {
		return err
	}
	root := doc.Root()
	cur := sml.MainChild(root, "definedNames")
	if cur == nil && w.namesIn == nil {
		return nil
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return err
	}
	// The input's definedNames, parsed from its bytes, and its names.
	var in *tree.Node
	if w.namesIn != nil {
		orig, ok := h.Original(w.namesIn)
		if !ok {
			return nil
		}
		nodes, err := w.core.Parse(root, []byte(orig), nil)
		if err != nil || len(nodes) != 1 {
			return err
		}
		in = nodes[0]
	}
	was, now := definedNameEls(in), definedNameEls(cur)
	wasKeys := make([]string, len(was))
	for i, e := range was {
		wasKeys[i] = nameKey(e)
	}
	nowKeys := make([]string, len(now))
	for i, e := range now {
		nowKeys[i] = nameKey(e)
	}
	if cur != nil && in != nil && sameNames(wasKeys, nowKeys) {
		if cur == w.namesIn {
			_, err := h.Restore(cur)
			return err
		}
		return h.ReplaceWith(cur, in)
	}
	return w.restoreEachName(h, cur, was, wasKeys, now)
}

// sameNames reports whether a and b hold the same keys, in any order.
func sameNames(a, b []string) bool {
	if len(a) != len(b) {
		return false
	}
	a, b = slices.Clone(a), slices.Clone(b)
	slices.Sort(a)
	slices.Sort(b)
	return slices.Equal(a, b)
}

// restoreEachName gives each name of now (the children of cur) that
// reads as an input name the input's bytes: a name of the input the
// plan changed and changed back (Restore), and a name the plan made
// that reads as an input name it deleted (replaced by a copy of the
// input's). The names that stand for input names then follow the
// input's order, and the plan's new names follow them in the order the
// plan left them. was are the input's names as parsed, with their
// keys.
func (w *Workspace) restoreEachName(h *core.Handle, cur *tree.Node, was []*tree.Node, wasKeys []string, now []*tree.Node) error {
	free := map[string][]int{}
	for i, k := range wasKeys {
		free[k] = append(free[k], i)
	}
	take := func(k string) (int, bool) {
		l := free[k]
		if len(l) == 0 {
			return 0, false
		}
		free[k] = l[1:]
		return l[0], true
	}
	// stands[i] is the output name that is input name i.
	stands := make([]*tree.Node, len(was))
	var made []*tree.Node
	for _, e := range now {
		orig, ok := h.Original(e)
		if !ok {
			made = append(made, e)
			continue
		}
		k := nameKey(e)
		if e.Modified() {
			nodes, err := w.core.Parse(e.Parent(), []byte(orig), nil)
			if err != nil || len(nodes) != 1 {
				return errors.Join(err, errNotOneName)
			}
			if k = nameKey(nodes[0]); k == nameKey(e) {
				if e, err = h.Restore(e); err != nil {
					return err
				}
			}
		}
		if i, ok := take(k); ok {
			stands[i] = e
		}
	}
	var rest []*tree.Node
	for _, e := range made {
		i, ok := take(nameKey(e))
		if !ok {
			rest = append(rest, e)
			continue
		}
		nodes, err := w.core.Parse(e.Parent(), was[i].Bytes(), nil)
		if err != nil || len(nodes) != 1 {
			return errors.Join(err, errNotOneName)
		}
		if err := h.ReplaceWith(e, nodes[0]); err != nil {
			return err
		}
		stands[i] = nodes[0]
	}
	if cur == nil || len(rest) == len(made) {
		return nil // no name the plan made was an input's: the order is the plan's
	}
	order := slices.DeleteFunc(stands, func(n *tree.Node) bool { return n == nil })
	order = append(order, rest...)
	for j, n := range order {
		switch {
		case j == 0:
			if elemPrev(n) != nil {
				if err := h.PutBefore(n, definedNameEls(cur)[0]); err != nil {
					return err
				}
			}
		case elemNext(order[j-1]) != n:
			if err := h.PutAfter(n, order[j-1]); err != nil {
				return err
			}
		}
	}
	return nil
}

// errNotOneName is a name's input bytes that do not parse as one
// element.
var errNotOneName = errors.New("edit: a defined name's input bytes are not one element")

// bookValuesChanged reports whether the workbook's defined names or its
// sheet entries differ from the input's bytes.
func (w *Workspace) bookValuesChanged() (bool, error) {
	doc, err := w.WorkbookTree()
	if err != nil {
		return false, err
	}
	root := doc.Root()
	for _, el := range []struct {
		in    *tree.Node
		local string
	}{{w.namesIn, "definedNames"}, {w.sheetsIn, "sheets"}} {
		cur := sml.MainChild(root, el.local)
		switch {
		case cur == nil && el.in == nil:
			continue
		case cur == nil || el.in == nil:
			return true, nil
		case cur == el.in && !cur.Modified():
			continue
		}
		s, e, ok := el.in.SpanIn(doc)
		if !ok || string(cur.Bytes()) != doc.OriginalString()[s:e] {
			return true, nil
		}
	}
	return false, nil
}

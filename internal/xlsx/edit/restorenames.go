package edit

import (
	"errors"
	"slices"
	"strings"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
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
// shows it (formula.Display of the stored text). A scope whose place is
// true in other (otherSheets; nil for the input's names) holds another
// sheet than the input's there, so its names are not the input's.
func nameKey(e *tree.Node, other []bool) string {
	name, _ := e.Attr("name")
	local, _ := e.Attr("localSheetId")
	hidden, _ := e.Attr("hidden")
	h := "0"
	if sml.IsTrue(hidden) {
		h = "1"
	}
	if i, ok := sml.ParseIndex(local); ok && i < len(other) && other[i] {
		local += "\x00"
	}
	return name + "\x00" + local + "\x00" + h + "\x00" + formula.Display(e.Text())
}

// otherSheets says of each sheet, in tab order, whether it is another
// than the input's sheet at its place: neither that sheet, renamed or
// not, nor one with its name (ignoring case).
func (w *Workspace) otherSheets() []bool {
	other := make([]bool, len(w.sheets))
	for i, s := range w.sheets {
		other[i] = i >= len(w.refsIn) || s.ID != w.refsIn[i].ID && !strings.EqualFold(s.Name, w.refsIn[i].Name)
	}
	return other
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
	if cur != nil && cur == w.namesIn {
		if done, err := w.restoreKeptNames(h, doc, cur); err != nil || done {
			return err
		}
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
		wasKeys[i] = nameKey(e, nil)
	}
	other := w.otherSheets()
	nowKeys := make([]string, len(now))
	for i, e := range now {
		nowKeys[i] = nameKey(e, other)
	}
	if cur != nil && in != nil && sameNames(wasKeys, nowKeys) {
		if cur == w.namesIn {
			_, err := h.Restore(cur)
			return err
		}
		return h.ReplaceWith(cur, in)
	}
	return w.restoreEachName(h, cur, was, wasKeys, now, nowKeys)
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
// plan left them. was are the input's names as parsed, now the plan's,
// each with their keys.
func (w *Workspace) restoreEachName(h *core.Handle, cur *tree.Node, was []*tree.Node, wasKeys []string, now []*tree.Node, nowKeys []string) error {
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
	var made []int // places in now
	for j, e := range now {
		orig, ok := h.Original(e)
		if !ok {
			made = append(made, j)
			continue
		}
		k := nameKey(e, nil)
		if e.Modified() {
			nodes, err := w.core.Parse(e.Parent(), []byte(orig), nil)
			if err != nil || len(nodes) != 1 {
				return errors.Join(err, errNotOneName)
			}
			if k = nameKey(nodes[0], nil); k == nowKeys[j] {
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
	for _, j := range made {
		e := now[j]
		i, ok := take(nowKeys[j])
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

// restoreKeptNames is restoreNames when no input name left cur, the
// input's own definedNames: no name the plan made can be one it
// deleted, and the input's names keep their order, so each name the
// plan changed that holds its input attributes and text again gets its
// input bytes (Restore), and nothing else is compared or parsed. It
// reports false, having changed nothing, when an input name left cur
// or one of cur's elements took an input element's place.
func (w *Workspace) restoreKeptNames(h *core.Handle, doc *tree.Document, cur *tree.Node) (bool, error) {
	kept := 0
	var back []*tree.Node
	for e := range cur.ElementsSeq() {
		if !e.Is(cur.Space(), "definedName") {
			continue
		}
		if _, _, ok := e.SpanIn(doc); !ok {
			if _, ok := h.Original(e); ok {
				return false, nil // it took an input element's place
			}
			continue // a name the plan made
		}
		kept++
		if e.Modified() && sameAsInput(h, e) {
			back = append(back, e)
		}
	}
	if kept != w.namesInCount {
		return false, nil
	}
	for _, e := range back {
		if _, err := h.Restore(e); err != nil {
			return false, err
		}
	}
	return true, nil
}

// sameAsInput reports whether input element e, a definedName the plan
// changed, holds again what the input held: the same attributes (by
// decoded value) and the same decoded text, its only content. The text
// is compared as stored, so &apos; and ' are the same and a formula
// written differently is not.
func sameAsInput(h *core.Handle, e *tree.Node) bool {
	orig, ok := h.Original(e)
	if !ok {
		return false
	}
	start, err := xmlscan.Next(orig, 0)
	if err != nil || !start.IsElement() {
		return false
	}
	text, ok := onlyText(orig, start)
	if !ok || text != e.Text() {
		return false
	}
	n := 0
	for name, v := range e.AttrsSeq() {
		was, ok := e.OriginalAttr(name)
		if !ok || was != v {
			return false
		}
		n++
	}
	for range xmlscan.Attrs(orig, start) {
		n--
	}
	return n == 0
}

// onlyText returns the decoded text of element src, whose start tag is
// start, and false when it holds anything but text.
func onlyText(src string, start xmlscan.Token) (string, bool) {
	if start.Kind == xmlscan.EmptyTag {
		return "", true
	}
	tok, err := xmlscan.Next(src, start.End)
	if err != nil {
		return "", false
	}
	if tok.Kind == xmlscan.EndTag {
		return "", true
	}
	end, err := xmlscan.Next(src, tok.End)
	if tok.Kind != xmlscan.Text || err != nil || end.Kind != xmlscan.EndTag {
		return "", false
	}
	return xmlscan.DecodeText(src[tok.Start:tok.End]), true
}

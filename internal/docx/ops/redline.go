package ops

import (
	"bytes"
	"errors"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// The exact redline (docs/contract.md, section 3, redline): a tracked
// replacement strikes the whole old text and inserts the whole new text.
// It is made from the auto redline: the operation first marks what
// differs, then exactRedline strikes the text it left unmarked and
// inserts a copy of it, and brings the deletions and the insertions
// together. So accepting gives what accepting the auto redline gives,
// and both refuse the same.

// useRedline sets how the operation marks its replacements: as its own
// redline field says, or as the plan's when it has none.
func (env *Env) useRedline(own *Redline) {
	if own != nil {
		env.Redline = *own
	}
}

// exact reports whether the operation marks its replacements whole:
// direct mode marks none.
func (env *Env) exact() bool {
	return env.Mode == ModeTrack && env.Redline == RedlineExact
}

// exactRedline turns the operation's tracked change of the
// all-view characters in ranges, first to last, of paragraph p (of part,
// through h) into an exact redline. Each stretch of the characters' text, between two
// things a deletion and an insertion would lose (an object, a range
// marker, the edge of a wrapper, the author's own pending insertion),
// becomes one deletion of its old text and one insertion of its new
// text after it. skip holds nodes whose text is not the operation's
// (the runs of a complex field sent back).
func (env *Env) exactRedline(h *core.Handle, part string, p *tree.Node, ranges [][2]int, skip map[*tree.Node]bool) error {
	live, seen := map[*tree.Node]bool{}, map[*tree.Node]bool{}
	var holders []*tree.Node
	segs := span.Read(p).Segs
	// A run that reaches out of a range is not all the operation's: the
	// ranges were cut where their text begins and ends, so there is none
	// but one that could not be cut.
	k := 0
	for _, s := range segs {
		for k < len(ranges) && ranges[k][1] <= s.Start {
			k++
		}
		if s.Run != nil && s.Start < s.End && (k == len(ranges) || s.Start < ranges[k][0] || s.End > ranges[k][1]) {
			seen[s.Run] = true
		}
	}
	for _, s := range segs {
		if s.Run == nil || seen[s.Run] || !env.unmarked(p, s, skip) {
			continue
		}
		seen[s.Run] = true
		runs, err := env.textRuns(h, part, s.Run)
		if err != nil {
			return err
		}
		for _, r := range runs {
			live[r] = true
		}
		if c := s.Run.Parent(); len(runs) > 0 && !seen[c] {
			seen[c] = true
			holders = append(holders, c)
		}
	}
	// Text in another author's insertion is struck inside it, and its copy
	// goes beside it, in the content that holds the insertion. All are
	// split before any content is walked: one may follow text of it.
	var contents []*tree.Node
	for _, c := range holders {
		if model.IsRevIns(c) {
			if err := env.splitInsertion(h, part, c, live); err != nil {
				return err
			}
			if c = c.Parent(); seen[c] {
				continue
			}
			seen[c] = true
		}
		contents = append(contents, c)
	}
	for _, c := range contents {
		if err := env.exactIn(h, part, c, live); err != nil {
			return err
		}
	}
	return nil
}

// unmarked reports whether segment s of paragraph p, in the
// operation's ranges, is text the auto redline left as it was and a
// tracked change can go into: live, outside the author's own insertions and outside skip.
func (env *Env) unmarked(p *tree.Node, s model.Segment, skip map[*tree.Node]bool) bool {
	if s.Start == s.End || s.Wrap == model.WrapDel {
		return false
	}
	for n := s.Run; n != nil && n != p; n = n.Parent() {
		switch {
		case skip[n], model.IsRevIns(n) && model.AttrOr(n, "author") == env.Author:
			return false
		case model.IsW(n, "r"), model.IsRevIns(n), keepsIdentity(n),
			model.IsW(n, "fldSimple"), model.IsW(n, "sdt"), model.IsW(n, "sdtContent"):
		default:
			return false
		}
	}
	return true
}

// inText reports whether c, a child of a run, is text, a character, the
// run's properties or the rendered page break Word caches: what the
// exact redline strikes and inserts again without losing anything.
func inText(c *tree.Node) bool {
	switch model.Classify(c) {
	case model.KindText, model.KindChar, model.KindProps:
		return true
	}
	return model.IsW(c, "lastRenderedPageBreak")
}

// textRuns gives the text of run r runs without anything else in them
// (an object, a field character), splitting r where the one ends and the
// other begins, and returns them; just r when it holds text alone.
func (env *Env) textRuns(h *core.Handle, part string, r *tree.Node) ([]*tree.Node, error) {
	// full: the piece holds more than a rendered page break.
	type piece struct {
		at         int
		text, full bool
	}
	var pieces []piece
	for i, c := range r.Children() {
		if !model.IsElement(c) || model.IsW(c, "rPr") {
			continue
		}
		if t := inText(c); len(pieces) == 0 || pieces[len(pieces)-1].text != t {
			pieces = append(pieces, piece{at: i, text: t})
		}
		if !model.IsW(c, "lastRenderedPageBreak") {
			pieces[len(pieces)-1].full = true
		}
	}
	var out []*tree.Node
	for i, pc := range slices.Backward(pieces) {
		run := r
		if i > 0 {
			var err error
			if run, err = h.SplitAt(r, pc.at, func(n *tree.Node) bool { return model.IsW(n, "rPr") }); err != nil {
				return nil, err
			}
			if err := span.RenumberCopy(h, func() (string, error) { return env.WS.RevisionID(part) }, run); err != nil {
				return nil, err
			}
		}
		if pc.text && pc.full {
			out = append(out, run)
		}
	}
	return out, nil
}

// splitInsertion splits another author's insertion w where the text the
// exact redline marks (live) meets other content of it, so that each
// part is struck whole or left whole.
func (env *Env) splitInsertion(h *core.Handle, part string, w *tree.Node, live map[*tree.Node]bool) error {
	t := &textTarget{part: part, h: h}
	var last *tree.Node // the content before, nil for none
	marked := func(n *tree.Node) bool { return live[n] || model.IsRevDel(n) }
	for n := w.FirstElement(); n != nil; n = model.NextElement(n) {
		if transparentToRedline(n) {
			continue
		}
		if last != nil && marked(last) != marked(n) {
			if err := env.splitRevision(t, n.Parent(), n, false); err != nil {
				return err
			}
		}
		last = n
	}
	return nil
}

// transparentToRedline reports whether n, live inline content, breaks no
// stretch of text: a proofing mark, or a run that holds no content.
func transparentToRedline(n *tree.Node) bool {
	if model.IsW(n, "r") {
		for c := range n.ElementsSeq() {
			if !model.IsW(c, "rPr") && !model.IsW(c, "lastRenderedPageBreak") {
				return false
			}
		}
		return true
	}
	return model.IsW(n, "proofErr")
}

// stretch is the inline content exactIn brings together: a run of
// siblings with nothing between them the exact redline keeps in place.
type stretch struct {
	items []*tree.Node
	// text: one of items is, or holds, text to strike.
	text bool
}

// exactIn makes the exact redline of the live runs that are children of
// c, or of another author's insertion in it, stretch by stretch.
func (env *Env) exactIn(h *core.Handle, part string, c *tree.Node, live map[*tree.Node]bool) error {
	var all []stretch
	var cur stretch
	end := func() {
		if cur.text {
			all = append(all, cur)
		}
		cur = stretch{}
	}
	for n := range c.ElementsSeq() {
		switch {
		case live[n]:
			cur.text = true
		case model.IsRevDel(n), env.Rev.Authored(n), transparentToRedline(n):
		case model.IsRevIns(n) && struckWhole(n, live):
			for r := range n.ElementsSeq() {
				cur.text = cur.text || live[r]
			}
		default:
			end()
			continue
		}
		cur.items = append(cur.items, n)
	}
	end()
	for _, s := range all {
		if err := env.exactStretch(h, part, c, s.items, live); err != nil {
			return err
		}
	}
	return nil
}

// struckWhole reports whether another author's insertion w holds only
// text the exact redline strikes (live) and content already deleted.
func struckWhole(w *tree.Node, live map[*tree.Node]bool) bool {
	for n := range w.ElementsSeq() {
		if !live[n] && !model.IsRevDel(n) && !transparentToRedline(n) {
			return false
		}
	}
	return w.FirstElement() != nil
}

// exactStretch strikes the live runs among items, consecutive children
// of c, and brings their copies and the insertions among items together,
// in order, in one insertion after the last deletion. Deletions of the
// operation's that then stand side by side become one.
func (env *Env) exactStretch(h *core.Handle, part string, c *tree.Node, items []*tree.Node, live map[*tree.Node]bool) error {
	// news are the new content in order: an insertion of the
	// operation's, or a copy of a struck run, not placed yet.
	var news, struck, group []*tree.Node
	var last *tree.Node
	strike := func() error {
		if len(group) == 0 {
			return nil
		}
		runs := group
		group = nil
		if err := env.Rev.Delete(h, runs); err != nil {
			return err
		}
		w := runs[0].Parent()
		struck = append(struck, w)
		if w.Parent() == c {
			last = w
		}
		return nil
	}
	mark := func(r *tree.Node) error {
		cp, err := copyRun(h, r)
		if err != nil {
			return err
		}
		news = append(news, cp)
		if n := len(group); n > 0 && model.NextElement(group[n-1]) != r {
			if err := strike(); err != nil {
				return err
			}
		}
		group = append(group, r)
		return nil
	}
	for _, n := range items {
		if live[n] {
			if err := mark(n); err != nil {
				return err
			}
			continue
		}
		if err := strike(); err != nil {
			return err
		}
		switch {
		case env.Rev.Authored(n) && model.IsRevIns(n):
			news = append(news, n)
		case env.Rev.Authored(n):
			struck, last = append(struck, n), n
		case model.IsRevIns(n):
			for _, r := range n.Elements() {
				if live[r] {
					if err := mark(r); err != nil {
						return err
					}
				}
			}
			if err := strike(); err != nil {
				return err
			}
			last = n
		}
	}
	if err := strike(); err != nil {
		return err
	}
	ins, err := env.gatherInsertions(h, part, c, last, news)
	if err != nil {
		return err
	}
	if err := joinRuns(h, ins); err != nil {
		return err
	}
	var into *tree.Node
	for _, d := range struck {
		if into == nil || model.NextElement(into) != d {
			if into != nil {
				if err := joinRuns(h, into); err != nil {
					return err
				}
			}
			into = d
			continue
		}
		if err := moveInto(h, into, d); err != nil {
			return err
		}
	}
	if into == nil {
		return nil
	}
	return joinRuns(h, into)
}

// gatherInsertions puts news (exactStretch) in one insertion right after
// last, a child of c, and returns it. A copy's pending format change gets
// a revision id of its own once the copy is in part.
func (env *Env) gatherInsertions(h *core.Handle, part string, c, last *tree.Node, news []*tree.Node) (*tree.Node, error) {
	ids := func() (string, error) { return env.WS.RevisionID(part) }
	k := 0
	for k < len(news) && news[k].Parent() == nil {
		k++
	}
	var ins *tree.Node
	if k > 0 {
		before := model.NextElement(last)
		for _, cp := range news[:k] {
			if err := h.PlaceAt(c, cp, before); err != nil {
				return nil, err
			}
			if err := span.RenumberCopy(h, ids, cp); err != nil {
				return nil, err
			}
		}
		var err error
		if ins, err = env.Rev.Insert(h, news[:k]); err != nil {
			return nil, err
		}
	} else {
		ins, k = news[0], 1
		if model.NextElement(last) != ins {
			if err := h.PutAfter(ins, last); err != nil {
				return nil, err
			}
		}
	}
	for _, n := range news[k:] {
		if n.Parent() == nil {
			if err := h.PlaceAt(ins, n, nil); err != nil {
				return nil, err
			}
			if err := span.RenumberCopy(h, ids, n); err != nil {
				return nil, err
			}
			continue
		}
		if err := moveInto(h, ins, n); err != nil {
			return nil, err
		}
	}
	return ins, nil
}

// moveInto moves the content of revision wrapper from to the end of
// into and removes from.
func moveInto(h *core.Handle, into, from *tree.Node) error {
	for _, n := range from.Elements() {
		if err := h.Append(into, n); err != nil {
			return err
		}
	}
	return h.RemoveNode(from)
}

// copyRun returns a detached copy of run r, whose content is text: its
// properties and its text. A pending format change comes along, so that
// it is still its author's to settle where the copy stays.
func copyRun(h *core.Handle, r *tree.Node) (*tree.Node, error) {
	var frag bytes.Buffer
	frag.WriteString("<w:r>")
	rpr := model.ChildW(r, "rPr")
	if rpr != nil {
		frag.Write(rpr.Bytes())
	}
	for c := range r.ElementsSeq() {
		if !model.IsW(c, "rPr") && !model.IsW(c, "lastRenderedPageBreak") {
			frag.Write(c.Bytes())
		}
	}
	frag.WriteString("</w:r>")
	nodes, err := h.Workspace().Parse(r.Parent(), frag.Bytes(), map[string]string{"w": model.NSW})
	if err != nil || len(nodes) != 1 {
		return nil, errors.Join(errors.New("redline: the copy of a run does not parse"), err)
	}
	if rpr != nil {
		h.Workspace().RecordCopies(model.ChildW(nodes[0], "rPr"), rpr.Elements())
	}
	return nodes[0], nil
}

// joinRuns joins the neighbouring runs of revision wrapper w that differ
// in nothing but their text, where the plan made the second: the halves
// the auto redline cut a run into, and the copies and new runs beside
// one another.
func joinRuns(h *core.Handle, w *tree.Node) error {
	for a := w.FirstElement(); a != nil; a = model.NextElement(a) {
		// leaf is a's last text element, and texts what it is to hold
		// when more than its own.
		leaf := lastText(a)
		var texts []string
		set := func() error {
			if len(texts) == 0 {
				return nil
			}
			s := leaf.Text() + strings.Join(texts, "")
			texts = nil
			if err := h.SetText(leaf, s); err != nil {
				return err
			}
			return span.PreserveSpace(h, leaf)
		}
		for b := model.NextElement(a); b != nil && joinable(h, a, b); b = model.NextElement(a) {
			for _, n := range b.Elements() {
				switch {
				case model.IsW(n, "rPr"):
				case leaf != nil && n.Name() == leaf.Name() && model.Classify(n) == model.KindText && h.Workspace().Made(n):
					texts = append(texts, n.Text())
				default:
					if err := set(); err != nil {
						return err
					}
					if err := h.Append(a, n); err != nil {
						return err
					}
					leaf = lastText(a)
				}
			}
			if err := h.RemoveNode(b); err != nil {
				return err
			}
		}
		if err := set(); err != nil {
			return err
		}
	}
	return nil
}

// lastText is the last element of run r when it is text, else nil.
func lastText(r *tree.Node) *tree.Node {
	var last *tree.Node
	for c := r.LastChild(); c != nil && last == nil; c = c.PrevSibling() {
		if model.IsElement(c) {
			last = c
		}
	}
	if last == nil || model.Classify(last) != model.KindText {
		return nil
	}
	return last
}

// joinable reports whether run b, which the plan made, is run a's
// neighbour of the same attributes and properties, both holding text.
func joinable(h *core.Handle, a, b *tree.Node) bool {
	if !model.IsW(a, "r") || !model.IsW(b, "r") || !h.Workspace().Made(b) || !bytes.Equal(a.StartTag(), b.StartTag()) {
		return false
	}
	for _, r := range []*tree.Node{a, b} {
		for c := range r.ElementsSeq() {
			if !inText(c) {
				return false
			}
		}
	}
	pa, pb := model.ChildW(a, "rPr"), model.ChildW(b, "rPr")
	if pa == nil || pb == nil {
		return pa == pb
	}
	return bytes.Equal(pa.Bytes(), pb.Bytes())
}

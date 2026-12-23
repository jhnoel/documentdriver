package ops

import (
	"bytes"
	"errors"
	"slices"
	"sort"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// The text engine of text.replace, text.revise and text.insert: plain
// text replaces ranges of a paragraph's final view (docs/contract.md,
// section 6), word by word, through the span engine (Select, Isolate)
// and the Reviser (DeleteUnits, InsertPlaced). Direct mode is track mode
// with the authored revisions accepted, so both modes run this one path.
//
// What it keeps that docxdriver 0.5.2 does not:
//
//   - the replaced text's run properties, in both modes (W3: docxdriver's
//     direct replacement writes bare runs);
//   - tabs, breaks and objects in a selection (W6, B8): a tab is "\t" and a
//     break "\n" in select and in with, so an unchanged one is kept by the
//     word diff; an object (an equation, a symbol: U+FFFC) the replacement
//     would remove, or a U+FFFC in with where there is none, is refused,
//     never dropped or made up.

// textEdit is one replacement: characters [cs, ce) of the paragraph's
// final view become with. cs == ce is an insertion at that point.
type textEdit struct {
	cs, ce int
	with   string
	// sel and field name the plan fields of the selection and of with,
	// for refusals ("select", "with"; "edits[1].select", ...).
	sel, field string
}

// textTarget is the paragraph a text operation edits, in any story.
type textTarget struct {
	part string
	p    *tree.Node
	id   string
	h    *core.Handle
	// ids allocates the part's revision ids, for split format records.
	ids func() (string, error)
	// beside: what is added next to a complex field's result goes beside
	// the field, not into the result (text.insert).
	beside bool
	// anchorAfter: text.insert's text goes after the text it is placed
	// beside, not before it (anchorDirection).
	anchorAfter bool
}

// textTargetOf resolves at and opens a region over the paragraph.
func (env *Env) textTargetOf(at ParagraphAddress) (*textTarget, error) {
	part, p, id, err := env.textParagraph(at)
	if err != nil {
		return nil, err
	}
	h, err := env.WS.Core().Range(part, "paragraph "+id, p, p)
	if err != nil {
		return nil, err
	}
	return &textTarget{part: part, p: p, id: id, h: h, ids: func() (string, error) { return env.WS.RevisionID(part) }}, nil
}

// hiddenClause is the not_found clause naming hidden deleted text, with
// its leading " — ", when sel matches in paragraph para's all view
// (model.All shows deleted text as well as current) but not in its
// current view: only then does a deletion explain the miss. It is ""
// otherwise, so a miss the deletion cannot explain is not misled. When
// advise is set the clause also carries the advice to accept or reject
// the deletion before editing that content.
func hiddenClause(para *span.Para, sel string, advise bool) string {
	if len(para.Find(model.All, sel)) == 0 {
		return ""
	}
	clause := " — hidden deleted text is not selectable"
	if advise {
		clause += "; accept or reject the deletion before editing that content"
	}
	return clause
}

// selectOne is the one match of sel in paragraph p's final view
// (occurrence picks one of several), in final-view characters, and how
// many matches there are.
func selectOne(p *tree.Node, id, sel string, occurrence *Whole) (cs, ce, n int, err error) {
	para := span.Read(p)
	ms := para.Find(model.Current, sel)
	current := para.Text(model.Current)
	switch n = len(ms); {
	case n == 0:
		clause := hiddenClause(para, sel, true)
		return 0, 0, 0, reject("not_found", "select", "blocked in paragraph %s: select matched nothing (current visible text: %q)%s", id, current, clause)
	case occurrence != nil && *occurrence > Whole(n):
		return 0, 0, 0, reject("not_found", "occurrence", "blocked in paragraph %s: occurrence %d is out of range: select matched %d times in this paragraph", id, *occurrence, n)
	case occurrence != nil:
		m := ms[*occurrence-1]
		return m.Start, m.End, n, nil
	case n > 1:
		return 0, 0, 0, &Rejection{Code: "ambiguous", Field: "select", Matches: n,
			Msg: "blocked in paragraph " + id + ": select matched " + strconv.Itoa(n) + " times in this paragraph — pass occurrence (1-based) or extend select with more context (current visible text: " + strconv.Quote(current) + ")"}
	}
	return ms[0].Start, ms[0].End, 1, nil
}

// checkWith refuses replacement text the document cannot hold, at
// field, naming the first character it cannot: one XML cannot store
// (xmlscan.InvalidCharAt, in cli.CharFault's words), or a carriage
// return, which XML can store but plain text gives no meaning (a line
// break is \n).
func checkWith(field, with string) error {
	bad := xmlscan.InvalidCharAt(with)
	if cr := strings.IndexByte(with, '\r'); cr >= 0 && (bad < 0 || cr < bad) {
		return reject("invalid_operation", field, "%s holds the character %U, which a document cannot store as text (a tab is \\t and a line break \\n)", field, '\r')
	}
	if bad >= 0 {
		return reject("invalid_operation", field, "%s", cli.CharFault(field, with))
	}
	return nil
}

// commentSpans returns the all-view ranges of paragraph para the comment
// ranges in it cover (typed.rs comment_spans, at any depth).
func commentSpans(para *span.Para) [][2]int {
	segs := para.Segs
	var out [][2]int
	open := map[string]int{}
	k := 0
	off := 0
	para.Node.Walk(func(n *tree.Node) bool {
		for k < len(segs) && segs[k].Leaf == n {
			off = segs[k].End
			k++
		}
		switch {
		case model.IsW(n, "commentRangeStart"):
			open[model.AttrOr(n, "id")] = off
		case model.IsW(n, "commentRangeEnd"):
			if s, ok := open[model.AttrOr(n, "id")]; ok {
				out = append(out, [2]int{s, off})
				delete(open, model.AttrOr(n, "id"))
			}
		}
		return true
	})
	return out
}

// directGuard is the direct-mode refusal of a selection of para that
// overlaps a tracked change or a comment range (docxdriver's untracked
// replacement guards; OpDef.DirectGuards). comments are para's
// commentSpans.
func directGuard(para *span.Para, comments [][2]int, id string, s span.Span, field string) error {
	for _, g := range para.Segs {
		if g.Start < s.End && g.End > s.Start && g.Wrap != model.WrapNone {
			return reject("operation_failed", field, "blocked in paragraph %s: the selection overlaps existing tracked changes — untracked replacement requires accepting or rejecting them first", id)
		}
	}
	for _, c := range comments {
		if s.Start < c[1] && s.End > c[0] {
			return reject("operation_failed", field, "blocked in paragraph %s: the selection intersects a comment range — untracked replacement requires removing or resolving the comment first", id)
		}
	}
	return nil
}

// isolate isolates s through t's handle, given para, the reading of the
// paragraph as it stands, and returns the reading after it. A failure is
// an operation's refusal; a
// span with content outside a run between its characters
// (span.HoldsStray) is unreadable_target (ruling B89).
func (t *textTarget) isolate(para *span.Para, s span.Span, field string) (*span.Isolated, *span.Para, error) {
	if span.HoldsStray(para, s) {
		return nil, nil, reject("unreadable_target", field, "blocked in paragraph %s: the selection spans content outside a run, which read does not show and no operation edits; select the text on one side of it", t.id)
	}
	iso, para, err := span.IsolateIn(t.h, para, s, t.ids)
	if err != nil {
		if errors.Is(err, span.ErrRange) {
			return nil, nil, err
		}
		return nil, nil, refuseAt("operation_failed", field, "blocked in paragraph "+t.id+": the selection cannot be isolated", isolationFault(err))
	}
	return iso, para, nil
}

// checkSelection refuses a selection a replacement may not touch: a
// ruby's text, or an insertion point inside a ruby (rubyGuard), a
// blocking structure (a comment, field, drawing, note or content
// control) in it, and in direct mode a tracked change or comment range
// it overlaps. para is the reading of t's paragraph as it stands; the
// result is the reading after the selection was isolated. comments are
// its commentSpans, for direct mode.
func (env *Env) checkSelection(t *textTarget, para *span.Para, comments [][2]int, s span.Span, field string) (*span.Para, error) {
	if err := rubyGuard(para, t.id, s, field); err != nil {
		return nil, err
	}
	if s.Empty() {
		return para, nil
	}
	if env.Mode == ModeDirect {
		if err := directGuard(para, comments, t.id, s, field); err != nil {
			return nil, err
		}
	}
	iso, para, err := t.isolate(para, s, field)
	if err != nil {
		return nil, err
	}
	label, _, bad := iso.Blocker()
	if !bad {
		label, _, bad = iso.Crossed()
	}
	if bad {
		return nil, reject("operation_failed", field, "blocked in paragraph %s: the selection crosses a %s that cannot be safely preserved — update, resolve, or remove it before editing this content", t.id, label)
	}
	return para, nil
}

// editText applies edits (non-overlapping, in final-view offsets of t's
// paragraph as it stands). Edits
// that would leave the text as it is are dropped first, so a plan that
// changes nothing writes nothing; every other one's selection is checked
// (checkSelection) before any is applied, right to left so the offsets
// of those to the left stay valid. An exact redline is then made of all
// of them together (exactRedline).
func (env *Env) editText(t *textTarget, edits []textEdit) error {
	para := span.Read(t.p)
	current := []rune(para.Text(model.Current))
	var live []textEdit
	for _, e := range edits {
		if string(current[e.cs:e.ce]) != e.with {
			live = append(live, e)
		}
	}
	// Isolating a selection splits runs and moves no all-view offset, so
	// the comment ranges are read once.
	var comments [][2]int
	if env.Mode == ModeDirect && len(live) > 0 {
		comments = commentSpans(para)
	}
	for _, e := range live {
		var err error
		if para, err = env.checkSelection(t, para, comments, selectionOf(para, e), e.sel); err != nil {
			return err
		}
	}
	sort.Slice(live, func(i, j int) bool { return live[i].cs > live[j].cs })
	for _, e := range live {
		if err := env.replaceRange(t, para, e); err != nil {
			return err
		}
		para = span.Read(t.p)
	}
	if !env.exact() {
		return nil
	}
	return env.exactRedline(t.h, t.part, t.p, writtenRanges(para, live), nil)
}

// writtenRanges returns the all-view ranges, first to last, of the new
// text of edits, which are applied and in order from the last to the
// first: a selection replaced by nothing has none, nor has an insertion.
// para is the reading of the paragraph as it stands.
func writtenRanges(para *span.Para, edits []textEdit) [][2]int {
	to := para.Offsets(model.Current)
	var out [][2]int
	moved := 0
	for _, e := range slices.Backward(edits) {
		n := utf8.RuneCountInString(e.with)
		at := e.cs + moved
		moved += n - (e.ce - e.cs)
		if n > 0 && e.cs < e.ce {
			out = append(out, [2]int{to[at], to[at+n-1] + 1})
		}
	}
	return out
}

// replaceRange applies one edit: the word diff between the selected text
// and with, each change a tracked deletion and insertion (right to left).
// para is the reading of t's paragraph as it stands.
func (env *Env) replaceRange(t *textTarget, para *span.Para, e textEdit) error {
	field := e.field
	old := []rune(para.Text(model.Current))[e.cs:e.ce]
	repl := []rune(e.with)
	changes, err := span.WordDiff(old, repl)
	if errors.Is(err, span.ErrDiffTooLarge) {
		changes, err = []span.Change{{A: 0, B: len(old), C: 0, D: len(repl)}}, nil
	}
	if err != nil {
		return err
	}
	for _, c := range changes {
		if slices.Contains(old[c.A:c.B], span.Object) {
			return reject("operation_failed", field, "blocked in paragraph %s: the replacement would remove an equation or other object (U+FFFC in the selected text) — keep it as U+FFFC in %s at its place, or remove it with its own operation (equation.delete)", t.id, field)
		}
		if slices.Contains(repl[c.C:c.D], span.Object) {
			return reject("operation_failed", field, "blocked in paragraph %s: %s holds U+FFFC where the selection has no object — %s is plain text and cannot create an equation or other object", t.id, field, field)
		}
	}
	for i, c := range slices.Backward(changes) {
		if i < len(changes)-1 { // the change before this one wrote
			para = span.Read(t.p)
		}
		if err := env.change(t, para, e, e.cs+c.A, e.cs+c.B, string(repl[c.C:c.D])); err != nil {
			return err
		}
	}
	return nil
}

// change replaces final-view characters [a, b) of t's paragraph with
// text: a tracked deletion of the range (if any), then a tracked
// insertion of text wearing the run properties of the text it replaces
// or follows (typed.rs typing_rpr: "<b>bold text</b>", text -> words,
// gives "<b>words</b>"). Replacing, the text goes where the first
// replaced character was: after the replaced characters that share its
// hyperlink or direction wrapper, inside it when it has one
// (firstCharacterRange, rulings B8); text a replacement only adds goes
// into the direction wrapper of the replaced text beside it
// (besideDirection). [a, b) is a part of edit e. para is the reading of
// t's paragraph as it stands.
func (env *Env) change(t *textTarget, para *span.Para, e textEdit, a, b int, text string) error {
	field := e.sel
	like := typingRPr(para, a, a < b)
	var point int
	var link *tree.Node
	join := true
	if a < b {
		s, err := para.Select(model.Current, a, b)
		if err != nil {
			return err
		}
		iso, cut, err := t.isolate(para, s, field)
		if err != nil {
			return err
		}
		if u := iso.Unknown(); len(u) > 0 && textUnder(cut, u) {
			return reject("operation_failed", field, "blocked in paragraph %s: the replaced text is inside content the engine does not know (%s); it is left as it is", t.id, u[0].Name())
		}
		if text != "" && crossesDirection(cut, s) {
			return refuseDirection(field, t.id)
		}
		end, in := firstCharacterRange(cut, s)
		own, ownBefore := ownChars(env, cut, s), ownChars(env, cut, span.Span{Para: s.Para, Start: s.Start, End: end})
		if err := env.Rev.DeleteUnits(t.h, iso.Units); err != nil {
			return err
		}
		point, link = end-ownBefore, in
		join = own == s.End-s.Start
	} else {
		var err error
		if point, err = para.Point(model.Current, a); err != nil {
			return err
		}
		link = besideDirection(para, a, e.cs, e.ce)
		if e.cs == e.ce {
			link = env.anchorDirection(t, para, a)
		}
		if a == e.cs && a < e.ce {
			// Added before the replaced text, text has the direction of
			// that text, not of the text before it.
			if own := typingRPr(para, a, true); setsRTL(own) != setsRTL(like) {
				like = own
			}
		}
	}
	if text == "" {
		return nil
	}
	return env.insertText(t, point, link, text, like, join, field)
}

// textUnder reports whether some segment of para lies under one of nodes.
func textUnder(para *span.Para, nodes []*tree.Node) bool {
	for _, s := range para.Segs {
		if s.Start == s.End {
			continue
		}
		for _, n := range nodes {
			if model.Within(s.Leaf, n) {
				return true
			}
		}
	}
	return false
}

// ownChars counts the all-view characters of s inside the author's own
// pending insertion: deleting them removes them.
func ownChars(env *Env, para *span.Para, s span.Span) int {
	n := 0
	for _, g := range para.Segs {
		if g.Start >= s.Start && g.End <= s.End && g.Start < g.End && g.Wrap != model.WrapDel && env.Rev.OwnInsertion(g.Leaf) != nil {
			n += g.End - g.Start
		}
	}
	return n
}

// typingRPr returns the run properties new text at final-view character
// a takes: the replaced text's (replacing), else those of the text just
// before a, else just after; nil for none. Inserted, it passes over
// breaks to the nearest text before a, else after it (read shows a
// break beside text in that text's formatting, never its own run's);
// only a paragraph of breaks alone gives a break's. Text of a ruby's
// annotation (w:rt) never gives them: its ruby's base text does
// (rubyBaseRPr).
func typingRPr(para *span.Para, a int, replacing bool) *tree.Node {
	to := para.Offsets(model.Current)
	at := -1
	switch {
	case replacing && a < len(to):
		at = to[a]
	case !replacing:
		if i := besideText(para, a); i >= 0 {
			at = to[i]
		}
	}
	if at < 0 {
		return nil
	}
	for _, s := range para.Segs {
		if s.Start <= at && at < s.End {
			if s.Run == nil {
				return nil
			}
			if rt := enclosingW(s.Run, para.Node, "rt"); rt != nil {
				return rubyBaseRPr(para, rt)
			}
			return model.ChildW(s.Run, "rPr")
		}
	}
	return nil
}

// besideText is the final-view character of para whose run properties
// text inserted at a takes: the nearest before a that is not a break,
// else the nearest after it, else the one just before (or after) a;
// -1 for an empty paragraph.
func besideText(para *span.Para, a int) int {
	text := []rune(para.Text(model.Current))
	for i := a - 1; i >= 0; i-- {
		if text[i] != '\n' {
			return i
		}
	}
	for i := a; i < len(text); i++ {
		if text[i] != '\n' {
			return i
		}
	}
	switch {
	case a > 0:
		return a - 1
	case a < len(text):
		return a
	}
	return -1
}

// enclosingW is the w:<local> element that holds n inside paragraph p,
// or nil.
func enclosingW(n, p *tree.Node, local string) *tree.Node {
	for a := n.Parent(); a != nil && a != p; a = a.Parent() {
		if model.IsW(a, local) {
			return a
		}
	}
	return nil
}

// rubyBaseRPr returns the run properties of the first text of the base
// (w:rubyBase) of the ruby whose annotation is rt, else those of the run
// that holds the ruby; nil for none.
func rubyBaseRPr(para *span.Para, rt *tree.Node) *tree.Node {
	ruby := rt.Parent()
	base := model.ChildW(ruby, "rubyBase")
	for _, s := range para.Segs {
		if base != nil && s.Run != nil && s.Start < s.End && model.Within(s.Leaf, base) {
			return model.ChildW(s.Run, "rPr")
		}
	}
	if model.IsW(ruby.Parent(), "r") {
		return model.ChildW(ruby.Parent(), "rPr")
	}
	return nil
}

// textless reports whether n occupies no text: properties and markers.
func textless(n *tree.Node) bool {
	if !model.IsElement(n) {
		return true
	}
	switch model.Classify(n) {
	case model.KindProps, model.KindMarker:
		return true
	}
	return false
}

// edgeIn reports whether n is the last content of its parent (after: only
// properties and markers follow it), or the first (only they precede it).
func edgeIn(n *tree.Node, after bool) bool {
	if after {
		for s := n.NextSibling(); s != nil; s = s.NextSibling() {
			if !textless(s) {
				return false
			}
		}
	} else {
		for s := n.PrevSibling(); s != nil; s = s.PrevSibling() {
			if !textless(s) {
				return false
			}
		}
	}
	return true
}

// isAlternate reports whether n is AlternateContent content or a branch.
func isAlternate(n *tree.Node) bool {
	return model.IsLocal(n, "AlternateContent") || model.IsLocal(n, "Choice") || model.IsLocal(n, "Fallback")
}

// placement returns where new runs go for all-view point off of t's
// paragraph (isolated there): beside the text just before it (after), or
// else just after it, climbing out of every wrapper the point is at the
// edge of, but never out of stay (a hyperlink or direction wrapper the
// text must go into; nil for none). The author's own pending insertion is
// entered (its text is edited in place); another author's revision wrapper the point falls
// inside is split there, the second half taking a fresh id, so the new
// insertion never nests in it; mc:AlternateContent and unknown elements
// are kept whole. For t.beside the point at the edge of a complex
// field's result is climbed out of the field too (besideField). para is
// the reading of the paragraph as it stands.
func (env *Env) placement(t *textTarget, para *span.Para, off int, stay *tree.Node) (parent, before *tree.Node, err error) {
	var left, right *model.Segment
	for i := range para.Segs {
		s := &para.Segs[i]
		if s.Start == s.End {
			continue
		}
		if s.End <= off {
			left = s
		}
		if s.Start >= off && right == nil {
			right = s
		}
	}
	seg, after := left, true
	if seg == nil {
		seg, after = right, false
	}
	if stay != nil && setsDirection(stay) && (seg == nil || !within(seg.Leaf, stay)) {
		// The text before the point is not the wrapper's: beside its
		// text after the point, or alone in the wrapper emptied.
		if right == nil || !within(right.Leaf, stay) {
			return stay, nil, nil
		}
		seg, after = right, false
	}
	if seg == nil {
		return t.p, nil, nil
	}
	n := seg.Leaf
	if seg.Run != nil {
		n = seg.Run
	}
	for n.Parent() != t.p {
		if t.beside {
			n = besideField(t.p, n, after)
		}
		w := n.Parent()
		if w == nil {
			return nil, nil, errors.New("text: the anchor is detached")
		}
		if w == stay {
			break
		}
		if model.IsW(w, "ins") && model.AttrOr(w, "author") == env.Author {
			break
		}
		if isAlternate(w) || model.Classify(w) == model.KindUnknown || model.IsW(w, "r") {
			n = w
			continue
		}
		if model.IsRevIns(w) || model.IsRevDel(w) {
			if !edgeIn(n, after) {
				if err := env.splitRevision(t, w, n, after); err != nil {
					return nil, nil, err
				}
			}
			n = w
			continue
		}
		if edgeIn(n, after) {
			n = w
			continue
		}
		break
	}
	if t.beside {
		n = besideField(t.p, n, after)
	}
	if after {
		return n.Parent(), model.NextElement(n), nil
	}
	return n.Parent(), n, nil
}

// splitRevision splits revision wrapper w beside its child n (after it,
// or before it) and gives the second half a fresh revision id.
func (env *Env) splitRevision(t *textTarget, w, n *tree.Node, after bool) error {
	i := slices.Index(w.Children(), n)
	if after {
		i++
	}
	right, err := t.h.SplitAt(w, i, nil)
	if err != nil {
		return err
	}
	if _, ok := model.Attr(right, "id"); !ok {
		return nil
	}
	id, err := env.WS.RevisionID(t.part)
	if err != nil {
		return err
	}
	for _, a := range right.Attrs() {
		if a.Name == "id" || strings.HasSuffix(a.Name, ":id") && !strings.HasPrefix(a.Name, "xmlns:") {
			return t.h.SetNodeAttr(right, a.Name, id)
		}
	}
	return nil
}

// insertText inserts text at all-view point off of t's paragraph as one
// new run (tabs and breaks as w:tab and w:br) with a copy of like (run
// properties, nil for none; a pending format change is not copied), and
// records it (Reviser.InsertPlaced; join lets it extend the author's own
// insertion beside it). stay is placement's: a wrapper the run goes
// into, or nil.
func (env *Env) insertText(t *textTarget, off int, stay *tree.Node, text string, like *tree.Node, join bool, field string) error {
	return env.insertRuns(t, off, stay, []runPiece{{text: text}}, like, join, field)
}

// runPiece is one new run of an insertion: text, or (note set) the
// reference of a new footnote or endnote.
type runPiece struct {
	text string
	note *build.Note
}

// insertRuns inserts pieces at all-view point off of t's paragraph, one
// new run each, in order: a text run wears a copy of like, a note
// reference run its note's run properties. They are recorded as one
// insertion (Reviser.InsertPlaced; join lets it extend the author's own
// insertion beside it). An insertion point that cannot be isolated is
// refused at field, the field that placed it. stay is placement's.
func (env *Env) insertRuns(t *textTarget, off int, stay *tree.Node, pieces []runPiece, like *tree.Node, join bool, field string) error {
	_, para, err := span.IsolateIn(t.h, span.Read(t.p), span.Span{Para: t.p, Start: off, End: off}, t.ids)
	if err != nil {
		return refuseAt("operation_failed", field, "blocked in paragraph "+t.id+": the insertion point cannot be isolated", isolationFault(err))
	}
	parent, before, err := env.placement(t, para, off, stay)
	if err != nil {
		return err
	}
	runs := make([]*tree.Node, 0, len(pieces))
	for _, pc := range pieces {
		var frag bytes.Buffer
		var kept []*tree.Node
		frag.WriteString("<w:r>")
		switch {
		case pc.note != nil:
			frag.WriteString(pc.note.RunProperties + pc.note.Reference())
		default:
			if like != nil {
				frag.WriteString("<" + like.Name() + ">")
				for _, c := range like.Elements() {
					if model.IsW(c, "rPrChange") {
						continue
					}
					frag.Write(c.Bytes())
					kept = append(kept, c)
				}
				frag.WriteString("</" + like.Name() + ">")
			}
			writeRunText(&frag, pc.text)
		}
		frag.WriteString("</w:r>")
		nodes, err := t.h.Workspace().Parse(parent, frag.Bytes(), map[string]string{"w": model.NSW})
		if err != nil || len(nodes) != 1 {
			return errors.Join(errors.New("text: the new run does not parse"), err)
		}
		run := nodes[0]
		if like != nil && pc.note == nil {
			t.h.Workspace().RecordCopies(model.ChildW(run, "rPr"), kept)
		}
		if err := t.h.PlaceAt(parent, run, before); err != nil {
			return err
		}
		runs = append(runs, run)
	}
	_, err = env.Rev.InsertPlaced(t.h, runs, join)
	return err
}

// writeRunText writes text as a run's content: w:t for characters, w:tab
// for "\t", w:br for "\n", and for U+00AD and U+2011 the hyphen element
// Word stores (build.HyphenElement), as read shows one.
func writeRunText(b *bytes.Buffer, text string) {
	for text != "" {
		i := strings.IndexAny(text, "\t\n"+build.HyphenChars)
		if i < 0 {
			i = len(text)
		}
		if i > 0 {
			s := text[:i]
			if strings.TrimSpace(s) != s {
				b.WriteString(`<w:t xml:space="preserve">`)
			} else {
				b.WriteString("<w:t>")
			}
			b.Write(tree.EscapeText(s))
			b.WriteString("</w:t>")
		}
		if i == len(text) {
			break
		}
		switch text[i] {
		case '\t':
			b.WriteString("<w:tab/>")
		case '\n':
			b.WriteString("<w:br/>")
		}
		r, n := utf8.DecodeRuneInString(text[i:])
		if e, ok := build.HyphenElement(r); ok {
			b.WriteString(e)
		}
		text = text[i+n:]
	}
}

// spanFind is every non-overlapping match of sel in p's final view.
func spanFind(p *tree.Node, sel string) []span.Match {
	return span.Read(p).Find(model.Current, sel)
}

// selectionOf is the all-view span in para of edit e (a point for an
// insertion).
func selectionOf(para *span.Para, e textEdit) span.Span {
	p := para.Node
	if e.cs == e.ce {
		off, err := para.Point(model.Current, e.cs)
		if err != nil {
			return span.Span{Para: p}
		}
		return span.Span{Para: p, Start: off, End: off}
	}
	s, err := para.Select(model.Current, e.cs, e.ce)
	if err != nil {
		return span.Span{Para: p}
	}
	return s
}

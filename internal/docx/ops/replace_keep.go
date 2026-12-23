package ops

import (
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// unitNew is the kind of a unit only new content has (a new equation,
// an image, a note): it never matches existing content.
const unitNew html.AtomKind = 255

// unit is one piece of a paragraph's content as its HTML gives it: a
// character, a tab, a break, or a placeholder or equation by address.
// What the pieces of one run or one atom share is in their context.
type unit struct {
	kind html.AtomKind
	br   html.BrKind
	r    rune
	// off is a new character's byte offset in its atom's text; for
	// existing content, the character's index among those of leaf.
	off int32
	// leaf is the run child that holds existing content (nil for a
	// placeholder, an equation and new content).
	leaf *tree.Node
	ctx  *unitCtx
}

// unitCtx is what the units of one existing run (or one placeholder or
// equation), or of one new atom, share: the address of a placeholder or
// equation, the link and field, and for existing content its run (none
// for a placeholder) and the paragraph child that holds it, for new
// content the atom.
type unitCtx struct {
	ref         string
	link, field html.Opt[string]
	run, top    *tree.Node
	// at is a placeholder's or equation's own element (its first node).
	at   *tree.Node
	atom *html.Atom
}

// reuse is what paragraph.replace keeps of a paragraph's content and
// what it still writes (reuseContent).
type reuse struct {
	// keep are the paragraph's children that stay as they are.
	keep map[*tree.Node]bool
	// atoms is the content still to write, seeded from the runs it
	// replaces.
	atoms []html.Atom
	// before is the first kept child after the content to write (where
	// it goes), nil when none is kept there.
	before *tree.Node
	// same: nothing of the content changes (in either mode).
	same bool
	// cuts are the all-view offsets (model.BuildSegments) inside runs
	// where the kept ends meet the content to write: splitting the runs
	// there (span.Isolate) lets the next comparison keep the ends whole.
	cuts []int
	// in, when in.c is set, is the wrapper that holds the content to
	// write (a change inside a link, smart tag, custom XML or direction
	// wrapper, in either mode): it goes into in.c before before, or at its end.
	in inner
	// noDirection: the content to write would lose the direction
	// (w:bdo, w:dir) of text it replaces; the replacement is refused.
	noDirection bool
}

// reuseContent compares the new content atoms of paragraph p with what
// the paragraph holds, as its HTML shows it, unit by unit: a character,
// a tab or a break is the same when its text, link and field are, and
// each property of its formatting is the run's direct value or the
// value it resolves to (a break's formatting counts only in a
// paragraph of breaks alone, the one place read shows it); a placeholder or an equation when its address
// is. When nothing differs the content stays as it is, in either mode.
// Otherwise, when trim is set (kept pieces in order), the paragraph's children
// whose content lies wholly in the common start or end stay as they
// are, and only the content between is written. Every new
// character, tab or break is seeded with the run at its place (by the
// same alignment), so the run properties the HTML does not show
// (complex-script fonts and sizes, language, proofing) and inherited
// ones stay as they were. Content the comparison cannot follow (a
// revision, an element read does not show as one of these) keeps none
// and seeds none but where the run at its place sets a direction
// (seedDirection): the paragraph is rewritten from the HTML alone. rd
// holds the reads of p's part (styles, link targets) the operation
// shares across its paragraphs.
func reuseContent(rd *partReads, p *tree.Node, atoms []html.Atom, pieces map[string]kept, trim, words bool) reuse {
	old, ok := oldUnits(rd, p, pieces)
	// read shows a break inside the formatting of the content around
	// it, never its own run's: only a paragraph of breaks alone shows
	// their formatting, the part read puts on the paragraph
	// (build.SameOnParagraph), so only there, and only that part, takes
	// part in the comparison.
	breaksShown := !slices.ContainsFunc(old, func(u unit) bool { return u.kind != html.AtomBr })
	seeds := map[*tree.Node]*html.RunSeed{}
	seedOf := func(run *tree.Node) *html.RunSeed {
		if run == nil {
			return nil
		}
		if s, ok := seeds[run]; ok {
			return s
		}
		rpr := model.ChildW(run, "rPr")
		s := &html.RunSeed{RPr: rpr, Direct: build.DirectFormat(rpr), Resolved: resolvedFmt(rd.styles().ResolvedRun(run))}
		seeds[run] = s
		return s
	}
	// changedSeeds are the seeds of changed content (RunSeed.Changed),
	// one per kind of run they make (the kept properties, the direct and
	// the resolved formatting), so new text over several old runs that
	// seed it alike stays one run.
	type seedKey struct {
		kept             string
		direct, resolved html.Fmt
	}
	changedSeeds := map[seedKey]*html.RunSeed{}
	changedSeedOf := func(run *tree.Node) *html.RunSeed {
		s := seedOf(run)
		if s == nil {
			return nil
		}
		k := seedKey{build.KeptForNewText(s.RPr), s.Direct, s.Resolved}
		if c, ok := changedSeeds[k]; ok {
			return c
		}
		c := *s
		c.Changed = true
		changedSeeds[k] = &c
		return &c
	}
	if !ok {
		old = currentUnits(p)
		in := inner{c: sharedDirection(p, old, atoms)}
		return reuse{atoms: seedDirection(old, atoms, changedSeedOf), in: in, noDirection: len(atoms) > 0 && losesDirection(old, in.c)}
	}
	news := newUnits(atoms)
	same := func(n, o unit) bool {
		nc, oc := n.ctx, o.ctx
		if n.kind != o.kind || n.r != o.r || n.br != o.br || nc.ref != oc.ref || nc.link != oc.link ||
			nc.atom.Ins.OK || nc.atom.Del.OK || nc.atom.FmtPending.OK {
			return false
		}
		switch n.kind {
		case html.AtomChar, html.AtomTab, html.AtomBr:
			if nc.field.OK != oc.field.OK || strings.TrimSpace(nc.field.V) != strings.TrimSpace(oc.field.V) {
				return false
			}
			switch {
			case n.kind != html.AtomBr:
				return build.SameAsShown(nc.atom.Fmt, seedOf(oc.run))
			case breaksShown:
				return build.SameOnParagraph(nc.atom.Fmt, seedOf(oc.run))
			}
			return true
		}
		// A placeholder is its address (a field placeholder shows its
		// own instruction).
		return true
	}
	nO, nN := len(old), len(news)

	pre := 0
	for pre < nO && pre < nN && same(news[pre], old[pre]) {
		pre++
	}
	suf := 0
	for suf < nO-pre && suf < nN-pre && same(news[nN-1-suf], old[nO-1-suf]) {
		suf++
	}
	if pre == nO && nO == nN {
		// Nothing changes, in either mode.
		return reuse{same: true}
	}
	out := reuse{}
	keepPre, keepSuf := 0, 0
	if !trim {
		out.noDirection = nN > 0 && losesDirection(old, nil)
	} else {
		kpre, ksuf := pre, suf
		wpre, wsuf := wordEnds(old, news, pre, suf)
		if words {
			kpre, ksuf = wpre, wsuf
			out.cuts = cutsAt(p, old, kpre, nO-ksuf)
		}
		out.keep = map[*tree.Node]bool{}
		// Whether the change goes inside a wrapper is decided on the
		// tracked (whole-word) change in both modes, so a direct plan
		// leaves what track then accept leaves (rulings R9); a direct
		// one then keeps every unchanged character beside it.
		if in, ok := innerContainer(p, old, news, wpre, wsuf); ok {
			out.in = in
			keepPre, keepSuf, out.before = keptEndsInner(p, in.c, old, kpre, ksuf, out.keep)
		} else {
			keepPre, keepSuf = keptEndsDeep(p, old, 0, nO, kpre, ksuf, out.keep)
			if keepSuf > 0 {
				out.before = old[nO-keepSuf].ctx.top
			}
		}
		out.noDirection = wpre < nN-wsuf && losesDirection(old[wpre:nO-wsuf], out.in.c)
	}
	// seedAt is the seed of new unit j: the run at its place, the same
	// unit's in the common start and end, else (changed content, seeded
	// as changed) the old content between at the same offset (the last
	// of it beyond), else the run before or after; nil for none. Beside
	// a run that sets a direction, text the same but for its formatting
	// keeps its place too, so the direction stays with its text.
	seedPre, seedSuf := pre, suf
	if anyDirected(old) {
		seedPre, seedSuf = textEnds(old, news, pre, suf)
	}
	seedAt := func(j int) *html.RunSeed {
		i := alignedUnit(j, seedPre, seedSuf, nO, nN)
		switch {
		case i < 0:
			return nil
		case (j < pre || j >= nN-suf) && build.ChangedDiffers(seedOf(old[i].ctx.run)):
			return seedOf(old[i].ctx.run)
		}
		// A changed seed of a run that has nothing it drops seeds as the
		// run does: unchanged and changed text beside it stay one run.
		return changedSeedOf(old[i].ctx.run)
	}
	out.atoms = seededAtoms(news, keepPre, nN-keepSuf, seedAt)
	return out
}

// wordEnds shrinks the common start pre and end suf of the existing
// units old and the new units news to word boundaries: an end that
// falls between two letters or digits (of either side) moves back to
// the start (or forward to the end) of that word.
func wordEnds(old, news []unit, pre, suf int) (kpre, ksuf int) {
	nO, nN := len(old), len(news)
	word := func(us []unit, i int) bool {
		return i >= 0 && i < len(us) && us[i].kind == html.AtomChar && wordRune(us[i].r)
	}
	kpre, ksuf = pre, suf
	for kpre > 0 && word(old, kpre-1) && (word(old, kpre) || word(news, kpre)) {
		kpre--
	}
	for ksuf > 0 && word(old, nO-ksuf) && (word(old, nO-ksuf-1) || word(news, nN-ksuf-1)) {
		ksuf--
	}
	return kpre, ksuf
}

// wordRune reports whether r is part of a word: a letter, a digit or a
// combining mark.
func wordRune(r rune) bool {
	return unicode.IsLetter(r) || unicode.IsDigit(r) || unicode.IsMark(r)
}

// cutsAt returns the all-view offsets (model.BuildSegments) of paragraph
// p at the unit boundaries ends of its units old, for those inside the
// content (neither 0 nor len(old)) whose units stand in a text or
// character leaf the segments list; a boundary that cannot be placed is
// left out (its run is then rewritten whole).
func cutsAt(p *tree.Node, old []unit, ends ...int) []int {
	var start map[*tree.Node]model.Segment
	var out []int
	for _, b := range ends {
		if b <= 0 || b >= len(old) {
			continue
		}
		if start == nil {
			start = map[*tree.Node]model.Segment{}
			for _, s := range model.BuildSegments(p) {
				start[s.Leaf] = s
			}
		}
		for _, side := range []struct{ i, add int }{{b, 0}, {b - 1, 1}} {
			u := old[side.i]
			s, ok := start[u.leaf]
			if u.leaf == nil || !ok || int(u.off) >= utf8.RuneCountInString(s.Text) {
				continue
			}
			out = append(out, s.Start+int(u.off)+side.add)
			break
		}
	}
	return out
}

// alignedUnit is the existing unit at the place of new unit j, given the
// common start pre and end suf of nO existing and nN new units: -1 when
// the paragraph had none.
func alignedUnit(j, pre, suf, nO, nN int) int {
	switch {
	case j < pre:
		return j
	case j >= nN-suf:
		return j - nN + nO
	case nO-suf > pre:
		return min(j, nO-suf-1)
	case pre > 0:
		return pre - 1
	case nO > 0:
		return 0
	}
	return -1
}

// keptEnds adds to keep the children of p (the paragraph, or a wrapper
// in it) whose units lie wholly in the common start (the first pre
// units) or end (the last suf) and returns how many units each kept end
// covers; tops are the children of p that hold the units, one per unit
// in order. A child holding no unit (a marker, an empty run) is kept
// only when every unit is the same; otherwise it is the rewrite's,
// which keeps markers.
func keptEnds(p *tree.Node, tops []*tree.Node, pre, suf int, keep map[*tree.Node]bool) (keepPre, keepSuf int) {
	nO := len(tops)
	span := map[*tree.Node][2]int{}
	for i, top := range tops {
		s, ok := span[top]
		if !ok {
			s[0] = i
		}
		s[1] = i + 1
		span[top] = s
	}
	kids := p.Elements()
	all := pre == nO && suf == 0
	for _, ch := range kids {
		s, has := span[ch]
		switch {
		case !has:
			if all {
				keep[ch] = true
			}
			continue
		case s[0] != keepPre || s[1] > pre:
		default:
			keep[ch], keepPre = true, s[1]
			continue
		}
		break
	}
	if all {
		return keepPre, 0
	}
	at := nO
	for _, kid := range slices.Backward(kids) {
		s, has := span[kid]
		if !has {
			continue
		}
		if s[1] != at || s[0] < nO-suf || s[0] < keepPre {
			break
		}
		keep[kid], at = true, s[0]
	}
	return keepPre, nO - at
}

// newUnits flattens new content into units: one per character, tab,
// break, placeholder and equation sent back; anything else new is a
// unit of its own kind that matches nothing.
func newUnits(atoms []html.Atom) []unit {
	var out []unit
	for i := range atoms {
		a := &atoms[i]
		ctx := &unitCtx{link: a.Link, field: a.Field, atom: a}
		u := unit{kind: a.Kind, ctx: ctx}
		switch a.Kind {
		case html.AtomChar:
			for off, r := range a.Text {
				c := u
				c.r, c.off = r, int32(off) //nolint:gosec // G115: a paragraph's html is far below 2 GiB
				out = append(out, c)
			}
			continue
		case html.AtomBr:
			u.br = a.Br
		case html.AtomTab:
		case html.AtomOpaque:
			ctx.ref = a.Ref
		case html.AtomEquation:
			if !isKept(*a) {
				u.kind = unitNew
			}
			if a.AtomObject != nil {
				ctx.ref = a.Ref
			}
		default:
			u.kind = unitNew
		}
		out = append(out, u)
	}
	return out
}

// oldUnits lists the content of paragraph p as units, each with the
// child of p that holds it: text, tabs (w:ptab and a tab character in
// w:t too), line breaks and
// non-breaking hyphens of runs, its placeholders and equations by
// address (pieces), inside hyperlinks (with their href as read shows
// it), simple fields (with their instruction), smart tags, custom
// XML and direction wrappers. Run content read does not show (a last rendered page break) is
// no unit; a soft hyphen is the character U+00AD. False when p holds
// content the comparison does not follow: a revision, deleted text, or
// an element read shows some other way. rd gives the hyperlink
// targets of p's part.
func oldUnits(rd *partReads, p *tree.Node, pieces map[string]kept) ([]unit, bool) {
	first, inner, inRun := map[*tree.Node]string{}, map[*tree.Node]bool{}, map[*tree.Node]string{}
	for ref, k := range pieces {
		if k.inRun {
			inRun[k.nodes[0]] = ref
			continue
		}
		first[k.nodes[0]] = ref
		for _, n := range k.nodes[1:] {
			inner[n] = true
		}
	}
	hrefs, err := rd.hrefs()
	if err != nil {
		return nil, false
	}
	var out []unit
	ok := true
	var walk func(c, top *tree.Node, link, field html.Opt[string], depth int)
	walk = func(c, top *tree.Node, link, field html.Opt[string], depth int) {
		if depth > tree.MaxDepth {
			ok = false
			return
		}
		for _, n := range c.Elements() {
			if !ok {
				return
			}
			t := top
			if c == p {
				t = n
			}
			switch {
			case first[n] != "":
				u := unit{kind: html.AtomOpaque, ctx: &unitCtx{ref: first[n], link: link, field: field, top: t, at: n}}
				if model.IsLocal(n, "oMath") || model.IsLocal(n, "oMathPara") {
					u.kind = html.AtomEquation
				}
				out = append(out, u)
			case inner[n], model.Classify(n) == model.KindProps, model.Classify(n) == model.KindMarker,
				model.ShownAs(n, false) == model.ShownStray:
				// Content outside a run is no part of the text read shows
				// (B89): no unit, and it stays where it stands.
			case model.IsW(n, "r"):
				ok = runUnits(n, unitCtx{link: link, field: field, top: t}, inRun, &out)
			case model.IsW(n, "hyperlink"):
				walk(n, t, html.Some(view.HyperlinkHref(n, hrefs)), field, depth+1)
			case model.IsW(n, "fldSimple"):
				walk(n, t, link, html.Some(model.AttrOr(n, "instr")), depth+1)
			case model.IsW(n, "smartTag"), model.IsW(n, "customXml"), setsDirection(n):
				walk(n, t, link, field, depth+1)
			default:
				ok = false
			}
		}
	}
	walk(p, nil, html.Opt[string]{}, html.Opt[string]{}, 0)
	return out, ok
}

// runUnits appends the units of run r (base gives its link, field and
// paragraph child) to out; false when r holds what the comparison does
// not follow.
func runUnits(r *tree.Node, base unitCtx, inRun map[*tree.Node]string, out *[]unit) bool {
	ctx := &base
	ctx.run = r
	for _, ch := range r.Elements() {
		u := unit{ctx: ctx, leaf: ch}
		switch {
		case inRun[ch] != "":
			ph := base
			ph.ref, ph.run, ph.at = inRun[ch], nil, ch
			u.kind, u.ctx, u.leaf = html.AtomOpaque, &ph, nil
		case model.IsW(ch, "t"):
			// A tab character in w:t is a tab: read shows it as one, and
			// the HTML sends it back as one (html: a literal tab is
			// AtomTab), so it compares as a w:tab does and stays in place
			// at its offset.
			i := int32(0)
			for _, c := range model.TextContent(ch) {
				u.kind, u.r, u.off = html.AtomChar, c, i
				if c == '\t' {
					u.kind, u.r = html.AtomTab, 0
				}
				*out = append(*out, u)
				i++
			}
			continue
		case model.IsW(ch, "noBreakHyphen"):
			u.kind, u.r = html.AtomChar, '\u2011'
		case model.IsW(ch, "softHyphen"):
			// read shows a soft hyphen as U+00AD (wt/docx-ruby-shy).
			u.kind, u.r = html.AtomChar, '\u00AD'
		case model.IsW(ch, "tab"), model.IsW(ch, "ptab"):
			u.kind = html.AtomTab
		case model.IsW(ch, "br"), model.IsW(ch, "cr"):
			// read shows a carriage return as a plain line break (B76).
			u.kind = html.AtomBr
			if t, ok := model.Attr(ch, "type"); ok {
				u.br = html.BrKindFromDocx(html.Some(t))
			}
		case model.IsW(ch, "delText"), model.IsW(ch, "fldChar"), model.IsW(ch, "instrText"),
			model.Classify(ch) == model.KindObject, model.Classify(ch) == model.KindUnknown,
			model.Classify(ch) == model.KindWrapper:
			return false
		default:
			continue
		}
		*out = append(*out, u)
	}
	return true
}

// linkHrefs maps the relationship ids of part (the one holding the
// paragraph: the main document, a header or a footer) to their targets,
// as read takes a hyperlink's href from them.
func (env *Env) linkHrefs(part string) (map[string]string, error) {
	rels, err := env.WS.Package().Rels(part)
	if err != nil {
		return nil, err
	}
	out := map[string]string{}
	for _, rel := range rels.All() {
		out[rel.ID] = rel.Target
	}
	return out, nil
}

// splitLinked splits seg, new content beside a piece kept in a hyperlink
// to href, into the part outside the hyperlink and the part that goes
// into it, unlinked (the hyperlink holds it): the atoms linking to href
// at the end of seg when the piece follows it (atEnd), at its start when
// the piece precedes it. A piece's own link is never a second hyperlink
// beside it.
func splitLinked(seg []html.Atom, href string, atEnd bool) (first, second []html.Atom) {
	linked := func(a html.Atom) bool { return linksTo(a, href) }
	if atEnd {
		i := len(seg)
		for i > 0 && linked(seg[i-1]) {
			i--
		}
		return seg[:i], unlinked(seg[i:], href)
	}
	i := 0
	for i < len(seg) && linked(seg[i]) {
		i++
	}
	return unlinked(seg[:i], href), seg[i:]
}

// unlinked returns seg with the link to href taken off the atoms that
// have it, for content placed inside a hyperlink to href.
func unlinked(seg []html.Atom, href string) []html.Atom {
	out := make([]html.Atom, len(seg))
	for i, a := range seg {
		if a.Link.OK && a.Link.V == href {
			a.Link = html.Opt[string]{}
		}
		out[i] = a
	}
	return out
}

// resolvedFmt is a run's resolved formatting (view.Styles.ResolvedRun)
// in the HTML input's terms, a property switched off a reset.
func resolvedFmt(r view.RunFormat) html.Fmt {
	f := html.Fmt{Bold: r.Bold, Italic: r.Italic, Underline: r.Underline, Strike: r.Strike}
	if r.CharacterStyle != "" {
		f.CharacterStyle = html.Some(r.CharacterStyle)
	}
	for _, o := range []struct {
		bit uint8
		off bool
	}{{1, r.BoldOff}, {2, r.ItalicOff}, {4, r.UnderlineOff}, {8, r.StrikeOff}, {16, r.Vert == "baseline"}} {
		if o.off {
			f.Resets |= o.bit
		}
	}
	switch r.Vert {
	case "superscript":
		f.VertAlign = html.Some(html.Superscript)
	case "subscript":
		f.VertAlign = html.Some(html.Subscript)
	}
	if r.Highlight != "" && r.Highlight != "none" {
		if c, err := html.ParseHighlightColor(r.Highlight); err == nil {
			f.Highlight = html.Some(c)
		}
	}
	if r.HasColor {
		f.Color = html.Some(r.Color)
	}
	if r.HasSize {
		f.FontSize = html.Some(r.Size)
	}
	if r.HasFont {
		if ff, err := html.ParseFontFamily(r.Font); err == nil {
			f.FontFamily = html.Some(ff)
		}
	}
	return f
}

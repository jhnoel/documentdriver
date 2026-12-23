package ops

import (
	"bytes"
	"errors"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// ReplaceParagraph is paragraph.replace (docxdriver's replace_paragraph).
type ReplaceParagraph struct {
	At      ParagraphAddress `json:"at"`
	HTML    string           `json:"html" chars:"xml"`
	Delete  []string         "json:\"delete\" default:\"[]\" doc:\"Addresses of the equations and placeholders of the paragraph that `html` leaves out on purpose.\""
	Redline *Redline         `json:"redline" default:"null" doc:"How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one."`
}

// opParagraphReplace is paragraph.replace's entry in the operation table.
var opParagraphReplace = OpDef{
	Name: "paragraph.replace", New: func() Spec { return &ReplaceParagraph{} },
	Rules: replaceParagraphRules, DirectGuards: textGuard,
	TrackGuards: []string{"moving an equation or placeholder to another place in the paragraph",
		"deleting a content control, ruby, alternate content or unknown element"},
	Refuses: []Refusal{refuseSplitField, refuseRevision, refuseComment},
}

// The refusals of a paragraph whose content paragraph.replace cannot
// keep whole, in both modes (replaceBlocker, model.Placeholders): their
// Gist is the words of the message.
var (
	refuseSplitField = Refusal{Code: "operation_failed", Path: "at", Gist: "a field that is not one placeholder",
		Note: "a complex field that begins or ends outside the paragraph's content, or shares a run with other content at its ends"}
	refuseRevision = Refusal{Code: "operation_failed", Path: "at", Gist: "a tracked change that cannot be safely preserved",
		Note: "another author's insertion, deletion or run formatting change in its content (a paragraph mark's revision stays); accept or reject it first"}
	refuseComment = Refusal{Code: "operation_failed", Path: "at", Gist: "a comment that cannot be safely preserved",
		Note: "a comment's range or reference in its content; resolve or remove the comment first"}
)

// kept is one existing piece of the paragraph the html sends back: an
// equation or a placeholder, by address, with the nodes that are it.
type kept struct {
	ref   string
	nodes []*tree.Node
	// inRun: nodes[0] is an object inside a run, isolated into a run of
	// its own before anything else changes.
	inRun bool
}

// Run replaces the current content of a paragraph of the main document
// or of a header or footer (storyParagraph), keeping its properties, its paragraph mark and its id (typed.rs
// replace_paragraph_typed). The html is the paragraph's content as read
// shows it: equations and placeholders it sends back by their data-ref
// stay (byte for byte), what delete lists is deleted, and anything else
// it leaves out is refused (docs/contract.md, section 7). Bare inline
// content takes the direct run formatting every run of the paragraph
// shares, in both modes (docxdriver gives it in track mode only, W4);
// a <p> or heading sets the paragraph's style and CSS. A <footnote> or
// <endnote> is a new note (noteWriter); an existing note's reference is a
// placeholder, kept like the others.
//
// Old content goes as the author's deletions and new content in as the
// author's insertions, each new segment beside the kept piece after it,
// so rejecting gives the input back; direct mode accepts exactly those.
// The unchanged start and end of the content stay in both modes (track
// mode to whole words, splitting the runs they cut).
// Kept pieces moved out of their order can only be made directly.
// Paragraphs holding others' tracked changes or comment ranges are
// refused, as docxdriver refuses them.
//
// In track mode a replacement that changes nothing (read's own markup
// sent back) writes nothing, as in direct mode: unchanged makes it
// directly on a private copy first.
func (o *ReplaceParagraph) Run(env *Env) error {
	env.useRedline(o.Redline)
	part, p, id, err := env.storyParagraph(o.At, storyChrome, "paragraph.replace")
	if err != nil {
		return err
	}
	if env.Mode == ModeTrack && o.unchanged(env, part, p, id) {
		return nil
	}
	return o.replace(env, replaceTarget{part: part, p: p, id: id})
}

// replaceTarget is where replace works: paragraph p (address id) of
// part, through h, or a new region over p when h is nil. link and note
// stand for the part's link and note writers when set (a private copy
// writes neither).
type replaceTarget struct {
	part, id string
	p        *tree.Node
	h        *core.Handle
	link     func(string) (string, error)
	note     func(build.NoteKind, []html.Atom) (build.Note, error)
	readNote func(build.NoteKind, string) (build.Note, error)
	// read are the notes of the html's <aside data-notes> its references
	// write (planNotes), nil for none.
	read *build.ReadNotes
	// reads are the reads of part shared by the operation's paragraphs;
	// nil: the paragraph's own.
	reads *partReads
}

// unchanged reports whether paragraph.replace leaves paragraph p of part
// as it is: made directly on a private copy of p (inside a copy of its
// part's root start tag, never saved), with links only to relationships
// the part has and no new note, it gives p's own bytes back. Any refusal
// or failure there is "changed": the real run then refuses or writes as
// before.
func (o *ReplaceParagraph) unchanged(env *Env, part string, p *tree.Node, id string) bool {
	doc, err := env.WS.Tree(part)
	if err != nil || doc.Root() == nil {
		return false
	}
	root := doc.Root()
	orig := p.Bytes()
	src := append(append(append([]byte{}, root.StartTag()...), orig...), "</"+root.Name()+">"...)
	cp, err := tree.Parse(src)
	if err != nil || cp.Root() == nil || cp.Root().FirstElement() == nil {
		return false
	}
	cpP := cp.Root().FirstElement()
	priv := *env
	priv.Mode = ModeDirect
	priv.Rev = revise.New(env.Author, env.Now, revise.Direct)
	priv.Deleted, priv.Created = nil, nil
	t := replaceTarget{part: part, p: cpP, id: id, h: core.Private(docxedit.Format, cp.Root()),
		link: env.existingLink(part),
		note: refuseNote("a new note is never unchanged"), readNote: readNoteWriter(nil, "a new note is never unchanged", nil)}
	if err := o.replace(&priv, t); err != nil {
		return false
	}
	if _, err := priv.Rev.Finish(); err != nil {
		return false
	}
	return bytes.Equal(cpP.Bytes(), orig)
}

// replace replaces the content of the target paragraph (Run).
func (o *ReplaceParagraph) replace(env *Env, t replaceTarget) error {
	part, p, id := t.part, t.p, t.id
	if t.reads == nil {
		t.reads = env.partReads(part)
	}
	if r := replaceBlocker(p, env.Author); r != nil {
		return reject(r.Code, r.Path, "the paragraph contains %s — paragraph.replace requires unambiguous content; accept, resolve, or remove it first", r.Gist)
	}
	list, blocked := model.Placeholders(p)
	if blocked != "" {
		r := refuseSplitField
		return reject(r.Code, r.Path, "the paragraph contains %s (it does not begin and end within the paragraph's content) — paragraph.replace cannot keep it whole", r.Gist)
	}
	// The target is checked first: read's markup of a paragraph this
	// op refuses (revision tags, comment markers) is refused for the
	// paragraph, not for the markup.
	c, err := parseReplacementHTML(o.HTML)
	if err != nil {
		return parseRejection(err, "html")
	}

	// What the paragraph holds, by address, and what the html sends back.
	var have []string
	pieces := map[string]kept{}
	equations := model.CurrentEquations(p)
	for i, eq := range equations {
		ref := id + "/equation:" + strconv.Itoa(i+1)
		have = append(have, ref)
		pieces[ref] = kept{ref: ref, nodes: []*tree.Node{eq}}
	}
	phs := map[string]model.Placeholder{}
	for i, ph := range list {
		ref := id + "/opaque:" + strconv.Itoa(i+1)
		have = append(have, ref)
		phs[ref] = ph
		pieces[ref] = kept{ref: ref, nodes: ph.Nodes, inRun: ph.InRun}
	}
	imgs := env.keptImagesIn(part)
	var sent []string
	seen := map[string]bool{}
	for _, a := range c.Atoms {
		if !isKept(a) {
			continue
		}
		if _, ok := pieces[a.Ref]; !ok {
			return reject("not_found", "html", "data-ref %s names nothing in paragraph %s", a.Ref, id)
		}
		if seen[a.Ref] {
			return reject("invalid_operation", "html", "%s appears twice in html: existing content is moved, never copied", a.Ref)
		}
		seen[a.Ref] = true
		switch a.Kind {
		case html.AtomEquation:
			latex, _, _ := math.OMMLToLaTeX(pieces[a.Ref].nodes[0])
			if !build.SameLaTeX(latex, a.Text, a.Display) {
				return reject("invalid_operation", "html", "equation %s: its LaTeX differs from the document's; change an equation with equation.replace, or leave out data-ref to write a new one", a.Ref)
			}
		case html.AtomOpaque:
			ph := phs[a.Ref]
			if want := model.PlaceholderText(ph); a.Text != want && !build.Textless(ph.Kind) {
				return reject("invalid_operation", "html", "placeholder %s: its text differs from the document's; the content of a %s is not editable through html", a.Ref, ph.Kind)
			}
			if err := imgs.check(a, ph); err != nil {
				return err
			}
		}
		sent = append(sent, a.Ref)
	}
	if err := accountFor(have, sent, o.Delete, "html"); err != nil {
		return err
	}
	var kept []keptNote
	for _, ref := range sent {
		if k, ok := keptNoteOf(phs[ref], ref); ok {
			kept = append(kept, k)
		}
	}
	if t.read, err = env.planNotes(c, "html", kept); err != nil {
		return err
	}
	ordered := inDocumentOrder(p, sent, pieces)
	// A piece inside a wrapper cannot move out of it, in either mode
	// (contract 7), so this is decided before the mode's refusals.
	for _, ref := range sent {
		if k := pieces[ref]; !ordered && k.nodes[0].Parent() != p && !k.inRun || !ordered && k.inRun && k.nodes[0].Parent().Parent() != p {
			return reject("operation_failed", "html", "%s sits inside a hyperlink or another wrapper and cannot be moved out of its place", ref)
		}
	}
	if !ordered && env.Mode == ModeTrack {
		return reject("refused_in_mode", "html", "the html moves an equation or placeholder to another place in the paragraph; a move cannot be tracked here: keep their order, or use direct mode")
	}
	if env.Mode == ModeTrack {
		// A hyperlink's extent has no revision form: taking a piece out
		// of its link or putting it into one is direct only (rulings
		// B47).
		hrefs, err := t.reads.hrefs()
		if err != nil {
			return err
		}
		if movesLink(p, sent, pieces, keptLinks(c.Atoms), hrefs) {
			return reject("refused_in_mode", "html", "a placeholder cannot be moved out of or into a link as a tracked change; use change_mode direct")
		}
	}
	if env.Mode == ModeTrack {
		for _, d := range o.Delete {
			if ph, ok := phs[canonicalContentRef(d)]; ok && !trackDeletable(ph) {
				return reject("operation_failed", "delete", "%s is a %s, which cannot be deleted as a tracked change; deleting a content control, ruby, alternate content or unknown element is direct only", d, ph.Kind)
			}
		}
	}

	// New paragraph properties, checked before anything changes.
	styles, fault := env.readStyles()
	style := ""
	if c.Attrs != nil {
		style = build.StyleOf(*c.Attrs)
		// The style the paragraph holds is kept as it is, declared or
		// not (read shows a reference styles.xml lacks; contract 10):
		// only a change to an undeclared style is refused.
		if style != "" && style != heldStyle(p) && fault != "" {
			return styleUnreadable("html", style, fault)
		}
		if style != "" && style != heldStyle(p) && !paragraphStyleDeclared(styles, style) {
			return reject("not_found", "html", "style %q (from <%s>) is not a declared paragraph style of the document", style, c.Attrs.Tag)
		}
		if c.Attrs.CSS.OK {
			if _, err := html.ParagraphProperties(c.Attrs.CSS.V); err != nil {
				return reject("invalid_operation", "html", "%s", err.Error())
			}
		}
	}
	atoms := c.Atoms
	if c.Attrs == nil {
		atoms = build.WithBase(atoms, build.SharedFormat(p))
	}
	eqTemplate := ""
	if len(equations) > 0 {
		eqTemplate = math.RunProperties(equations[0])
	}
	// What read shows unchanged stays: the children holding only
	// unchanged content keep their bytes (all of them for read's own
	// markup sent back); new runs start from the runs they replace.
	// Tracked, the unchanged words of a run that changes are split off
	// it and kept, so the revision records only the words that change.
	track := env.Mode == ModeTrack
	ru := reuseContent(t.reads, p, atoms, pieces, ordered, track)
	if ru.noDirection {
		return refuseDirection("html", id)
	}

	h := t.h
	if h == nil {
		if h, err = env.WS.Core().Range(part, "paragraph.replace at "+id, p, p); err != nil {
			return err
		}
	}
	if len(ru.cuts) > 0 {
		if err := cutRuns(h, p, ru.cuts); err != nil {
			return err
		}
		ru = reuseContent(t.reads, p, atoms, pieces, ordered, track)
	}
	atoms = ru.atoms
	if !ru.same {
		if err := o.replaceWhole(env, h, t, atoms, sent, pieces, ordered, eqTemplate, ru); err != nil {
			return err
		}
	}
	if t.read != nil {
		if err := t.read.Unreferenced(); err != nil {
			return noteRejection(err, "html")
		}
	}
	if c.Attrs != nil {
		if err := replaceParagraphProperties(env, h, p, *c.Attrs, style, t.reads.styles()); err != nil {
			return err
		}
	}
	for _, d := range o.Delete {
		env.Deleted = append(env.Deleted, canonicalContentRef(d))
	}
	return nil
}

// replaceWhole is replaceContent, marked as the operation's redline says
// (exactRedline) in track mode.
func (o *ReplaceParagraph) replaceWhole(env *Env, h *core.Handle, t replaceTarget, atoms []html.Atom, sent []string, pieces map[string]kept, ordered bool, eqTemplate string, ru reuse) error {
	if err := o.replaceContent(env, h, t, atoms, sent, pieces, ordered, eqTemplate, ru); err != nil || !env.exact() {
		return err
	}
	skip := map[*tree.Node]bool{}
	list, _ := model.Placeholders(t.p)
	for _, ph := range list {
		if !ph.InRun {
			for _, n := range ph.Nodes {
				skip[n] = true
			}
		}
	}
	return env.exactRedline(h, t.part, t.p, [][2]int{{0, span.Read(t.p).Len()}}, skip)
}

// replaceContent replaces the content of the target paragraph (through
// h) but what ru keeps with atoms: the pieces sent
// (equations and placeholders, by address) stay or move, the rest goes
// (as the author's deletion when tracking), and the new content goes in
// beside the kept pieces (ordered) or after the old content in the
// html's order.
func (o *ReplaceParagraph) replaceContent(env *Env, h *core.Handle, t replaceTarget, atoms []html.Atom, sent []string, pieces map[string]kept, ordered bool, eqTemplate string, ru reuse) error {
	part, p, id := t.part, t.p, t.id
	keepNodes := map[*tree.Node]bool{}
	for n := range ru.keep {
		keepNodes[n] = true
	}
	var moved []string
	for _, ref := range sent {
		if !keptWithin(p, pieces[ref].nodes[0], ru.keep) {
			moved = append(moved, ref)
			continue
		}
		// A piece kept in place stays whole: a complex field's runs
		// after its begin (instruction, result, end) hold no unit of
		// their own for reuseContent to keep.
		for _, n := range pieces[ref].nodes {
			keepNodes[n] = true
		}
	}
	sent = moved
	var keepList []kept
	for _, ref := range sent {
		k := pieces[ref]
		if k.inRun {
			r, err := isolateObject(h, k.nodes[0])
			if err != nil {
				return err
			}
			k.nodes = []*tree.Node{r}
			pieces[ref] = k
		}
		for _, n := range k.nodes {
			keepNodes[n] = true
		}
		keepList = append(keepList, k)
	}
	tail := contentEnd(p)
	if ru.before != nil {
		tail = ru.before
	}
	// A private copy (t.link set) names only the part's existing links
	// and declares nothing.
	next, declare := t.link, false
	if next == nil {
		next, declare = env.storyLink(part), true
	}
	links, ownLink, err := env.reusingLinks(part, p, next, declare)
	if err != nil {
		return err
	}
	if err := deleteLive(env, h, p, keepNodes, ru.in.c); err != nil {
		return err
	}

	opt := build.Options{CharacterStyle: env.characterStyle, Link: links, LinkAnchor: build.LinkSplitter(env.WS, part), OwnLink: ownLink, EquationRunProperties: eqTemplate, ComplexFields: env.Mode == ModeTrack,
		Note: t.note, ReadNote: t.readNote}
	if opt.Note == nil {
		notes, noNote := env.notesIn(part, p, id)
		opt.Note, opt.ReadNote = refuseNote(noNote), readNoteWriter(notes, noNote, t.read)
		if notes != nil {
			opt.Note = notes.Add
		}
	}
	place := func(container, before *tree.Node, seg []html.Atom) error {
		if len(seg) == 0 {
			return nil
		}
		content, err := build.Inline(h, container, before, seg, opt)
		if err != nil {
			return noteRejection(err, "html")
		}
		for _, g := range content.Groups {
			if _, err := env.Rev.Insert(h, g); err != nil {
				return err
			}
		}
		return nil
	}
	segs := splitAtKept(atoms)
	want := keptLinks(atoms)
	if ordered {
		hrefs, err := t.reads.hrefs()
		if err != nil {
			return err
		}
		// Splitting a hyperlink can leave ru.before in, or make it, the
		// first half: after is content the place comes before, and
		// follow finds the half that holds it.
		var after, outer *tree.Node
		if n := len(keepList); n > 0 && ru.before != nil {
			nodes := keepList[n-1].nodes
			if end := nodes[len(nodes)-1]; ru.before != end && within(end, ru.before) {
				after, outer = nextKept(ru.before, end, keepNodes), ru.before.Parent()
			}
		}
		follow := func() {
			if after != nil {
				ru.before = topChild(outer, after)
				tail = ru.before
			}
			if ru.in.c != nil && ru.before != nil {
				ru.in.c = ru.before.Parent()
			}
		}
		// A kept piece is in a link only where the html has it in one.
		for i, k := range keepList {
			if err := relinkKept(h, env.Rev, p, k, want[k.ref], segs[i], segs[i+1], hrefs, opt); err != nil {
				return err
			}
		}
		// Each new segment goes just before the kept piece after it, the
		// last after the paragraph's old content; the part of a segment
		// next to a piece kept in a hyperlink that links where it does
		// goes into that hyperlink. Where the wrapper that holds the
		// piece holds kept content on the segment's other side too, the
		// segment goes into the wrapper, right beside the piece.
		// firsts holds the first kept node of each wrapper asked about.
		firsts := map[*tree.Node]*tree.Node{}
		keptBefore := func(w, n *tree.Node) bool {
			first, ok := firsts[w]
			if !ok {
				first = firstKept(w, keepNodes)
				firsts[w] = first
			}
			return first != n
		}
		for i, k := range keepList {
			container, before := p, topChild(p, k.nodes[0])
			if before != k.nodes[0] && (i > 0 && topChild(p, keepList[i-1].nodes[0]) == before || keptBefore(before, k.nodes[0])) {
				container, before = k.nodes[0].Parent(), k.nodes[0]
			}
			seg := segs[i]
			if hl := k.nodes[0].Parent(); container == p && model.IsW(hl, "hyperlink") && hl.Parent() == p {
				out, in := splitLinked(seg, view.HyperlinkHref(hl, hrefs), true)
				if err := place(p, before, out); err != nil {
					return err
				}
				container, before, seg = hl, k.nodes[0], in
			} else if hl := enclosingLink(p, k.nodes[0]); container != p && hl != nil {
				// Inside a link, however deep, the segment is in it as
				// it is: a hyperlink never goes into another. Before the
				// first kept content of the link, only the part that
				// links there goes in; between two, the link is cut
				// around the part that does not.
				href := view.HyperlinkHref(hl, hrefs)
				if !keptBefore(hl, k.nodes[0]) {
					out, in := splitLinked(seg, href, true)
					if err := placeBesideLinks(place, hl.Parent(), hl, out, hrefs); err != nil {
						return err
					}
					seg = in
				} else if at := topChild(hl, k.nodes[0]); linksOnly(seg, href) {
					seg = unlinked(seg, href)
				} else if at != k.nodes[0] && keptBefore(at, k.nodes[0]) {
					return errInLink()
				} else {
					var in, out []html.Atom
					in, out = splitLinked(seg, href, false)
					out, seg = splitLinked(out, href, true)
					if err := place(hl, at, in); err != nil {
						return err
					}
					right, err := cutLink(env, h, place, hl, at, out, hrefs)
					if err != nil {
						return err
					}
					container = before.Parent()
					if ru.in.c == hl {
						ru.in.c = right
					}
				}
			} else if container == p {
				// Text linked where a hyperlink right before links (the
				// piece taken out of it, say) goes into it.
				if err := placeBesideLinks(place, p, before, seg, hrefs); err != nil {
					return err
				}
				continue
			}
			if err := place(container, before, seg); err != nil {
				return err
			}
		}
		follow()
		last := segs[len(keepList)]
		if n := len(keepList); n > 0 {
			k := keepList[n-1]
			end := k.nodes[len(k.nodes)-1]
			if ru.before != nil && ru.before != end && within(end, ru.before) {
				if hl := enclosingLink(p, end); hl != nil {
					next := nextKept(ru.before, end, keepNodes)
					if next == nil || !within(next, hl) {
						// The link ends before the content after.
						var tail *tree.Node
						if next != nil && within(next, hl.Parent()) {
							tail = topChild(hl.Parent(), next)
						}
						in, out := splitLinked(last, view.HyperlinkHref(hl, hrefs), false)
						if err := place(end.Parent(), model.NextElement(end), in); err != nil {
							return err
						}
						return placeBesideLinks(place, hl.Parent(), tail, out, hrefs)
					}
					href := view.HyperlinkHref(hl, hrefs)
					if !linksOnly(last, href) {
						at := topChild(hl, next)
						if within(end, at) {
							return errInLink()
						}
						in, out := splitLinked(last, href, false)
						if err := place(end.Parent(), model.NextElement(end), in); err != nil {
							return err
						}
						out, in = splitLinked(out, href, true)
						right, err := cutLink(env, h, place, hl, at, out, hrefs)
						if err != nil {
							return err
						}
						return place(right, at, in)
					}
					last = unlinked(last, href)
				}
				return place(end.Parent(), model.NextElement(end), last)
			}
			if hl := end.Parent(); model.IsW(hl, "hyperlink") && hl.Parent() == p {
				in, out := splitLinked(last, view.HyperlinkHref(hl, hrefs), false)
				if err := place(hl, model.NextElement(end), in); err != nil {
					return err
				}
				last = out
			}
		}
		switch {
		case ru.in.c != nil && ru.in.link.OK:
			// A change inside a link goes into it as it is, unlinked.
			if err := place(ru.in.c, ru.before, unlinked(last, ru.in.link.V)); err != nil {
				return err
			}
		case ru.in.c != nil:
			if err := placeBesideLinks(place, ru.in.c, ru.before, last, hrefs); err != nil {
				return err
			}
		default:
			// Text linked where a hyperlink beside the place links goes
			// into it, never into a second hyperlink beside it.
			if err := placeBesideLinks(place, p, tail, last, hrefs); err != nil {
				return err
			}
		}
	} else {
		// Direct mode only: the kept pieces move after the old content in
		// the html's order, with the new segments between them.
		for i, ref := range sent {
			if err := place(p, tail, segs[i]); err != nil {
				return err
			}
			for _, n := range pieces[ref].nodes {
				var err error
				if tail != nil {
					err = h.PutBefore(n, tail)
				} else {
					err = h.Append(p, n)
				}
				if err != nil {
					return err
				}
			}
			if l := want[ref]; l.OK {
				hrefs, err := t.reads.hrefs()
				if err != nil {
					return err
				}
				if err := relinkKept(h, env.Rev, p, pieces[ref], l, segs[i], segs[i+1], hrefs, opt); err != nil {
					return err
				}
			}
		}
		if err := place(p, tail, segs[len(sent)]); err != nil {
			return err
		}
	}
	return nil
}

// cutRuns splits the runs of paragraph p (through h) at the all-view
// offsets cuts (reuse.cuts), each into two runs with its properties: the
// text, views and formatting stay. A cut span.Isolate refuses (inside an
// alternate content, an unknown element, nested text) is left out, and
// that run is rewritten whole.
func cutRuns(h *core.Handle, p *tree.Node, cuts []int) error {
	for _, c := range cuts {
		_, err := span.Isolate(h, span.Span{Para: p, Start: c, End: c})
		switch {
		case err == nil, errors.Is(err, span.ErrAlternateContent),
			errors.Is(err, span.ErrNestedLeaf), errors.Is(err, span.ErrUnknown), errors.Is(err, span.ErrRunOrder):
		default:
			return err
		}
	}
	return nil
}

// isKept reports whether atom a sends back existing content.
func isKept(a html.Atom) bool {
	return a.Kind == html.AtomOpaque || a.Kind == html.AtomEquation && a.AtomObject != nil && a.Ref != ""
}

// trackDeletable reports whether a placeholder can be deleted as a
// tracked change: its runs go into w:del (an object of a run, a complex
// field) or are deleted inside it (a simple field).
func trackDeletable(ph model.Placeholder) bool {
	return ph.InRun || ph.Kind == "field"
}

// replaceBlocker is docxdriver's paragraph_blocker, less what the
// placeholders now keep and the author's own pending insertions: a
// comment range or reference, or another author's tracked change in the
// content (paragraph-mark revisions concern the break and
// stay): the refusal it makes, nil for none.
func replaceBlocker(p *tree.Node, author string) *Refusal {
	var label *Refusal
	var walk func(c *tree.Node, depth int)
	walk = func(c *tree.Node, depth int) {
		if depth > tree.MaxDepth || label != nil {
			return
		}
		for _, n := range c.Elements() {
			switch {
			case model.IsW(n, "pPr"), model.IsW(n, "p"):
			case model.IsW(n, "commentRangeStart"), model.IsW(n, "commentRangeEnd"), model.IsW(n, "commentReference"):
				label = &refuseComment
			case model.IsW(n, "ins") && model.AttrOr(n, "author") == author:
				// The author's own pending insertion is edited, not
				// revised (Word's rule; the Reviser removes what it
				// deletes there).
				walk(n, depth+1)
			case model.IsRevIns(n), model.IsRevDel(n), model.IsW(n, "rPrChange"):
				label = &refuseRevision
			default:
				walk(n, depth+1)
			}
			if label != nil {
				return
			}
		}
	}
	walk(p, 0)
	return label
}

// inDocumentOrder reports whether sent lists its addresses in the order
// their content has in the paragraph. Equations and placeholders are
// numbered separately, so the order is the nodes'.
func inDocumentOrder(p *tree.Node, sent []string, pieces map[string]kept) bool {
	pos := map[*tree.Node]int{}
	i := 0
	p.Walk(func(n *tree.Node) bool {
		pos[n] = i
		i++
		return true
	})
	last := -1
	for _, ref := range sent {
		at := pos[pieces[ref].nodes[0]]
		if at < last {
			return false
		}
		last = at
	}
	return true
}

// splitAtKept splits atoms at the kept pieces: n kept pieces give n+1
// segments of new content.
func splitAtKept(atoms []html.Atom) [][]html.Atom {
	out := [][]html.Atom{nil}
	for _, a := range atoms {
		if isKept(a) {
			out = append(out, nil)
			continue
		}
		out[len(out)-1] = append(out[len(out)-1], a)
	}
	return out
}

// keptWithin reports whether n, inside paragraph p, is kept or lies in
// a kept element (keep: what reuseContent keeps).
func keptWithin(p, n *tree.Node, keep map[*tree.Node]bool) bool {
	for ; n != nil && n != p; n = n.Parent() {
		if keep[n] {
			return true
		}
	}
	return false
}

// topChild is the child of p that holds n.
func topChild(p, n *tree.Node) *tree.Node {
	for n != nil && n.Parent() != p {
		n = n.Parent()
	}
	return n
}

// firstKept returns the first kept node (keep) in wrapper w, w itself
// left out, or nil.
func firstKept(w *tree.Node, keep map[*tree.Node]bool) *tree.Node {
	var first *tree.Node
	w.Walk(func(c *tree.Node) bool {
		if first == nil && c != w && keep[c] {
			first = c
		}
		return first == nil
	})
	return first
}

// nextKept returns the first kept node (keep) of w after its kept node
// n, or nil.
func nextKept(w, n *tree.Node, keep map[*tree.Node]bool) *tree.Node {
	var next *tree.Node
	past := false
	w.Walk(func(c *tree.Node) bool {
		if c == n {
			past = true
			return false
		}
		if past && next == nil && keep[c] {
			next = c
		}
		return next == nil
	})
	return next
}

// contentEnd is where content added after a paragraph's old content goes:
// the element after its last content child (a run, a wrapper, an
// equation: not properties or a marker), nil for its end; for a
// paragraph without content, its first child after w:pPr (typed.rs
// content_insert_point).
func contentEnd(p *tree.Node) *tree.Node {
	var last *tree.Node
	for _, ch := range p.Elements() {
		switch model.Classify(ch) {
		case model.KindProps, model.KindMarker:
		default:
			if !model.IsW(ch, "p") {
				last = ch
			}
		}
	}
	if last == nil {
		for _, ch := range p.Elements() {
			if !model.IsW(ch, "pPr") {
				return ch
			}
		}
		return nil
	}
	return model.NextElement(last)
}

// isolateObject splits the run around obj, an object inside it, so that
// obj stands in a run of its own (the run's properties copied to each
// half), and returns that run.
func isolateObject(h *core.Handle, obj *tree.Node) (*tree.Node, error) {
	r := obj.Parent()
	isProps := func(n *tree.Node) bool { return model.IsW(n, "rPr") }
	idx := func(r *tree.Node) int {
		for i, ch := range r.Children() {
			if ch == obj {
				return i
			}
		}
		return -1
	}
	before := false
	for _, ch := range r.Children() {
		if ch == obj {
			break
		}
		if model.IsElement(ch) && !isProps(ch) {
			before = true
		}
	}
	if before {
		right, err := h.SplitAt(r, idx(r), isProps)
		if err != nil {
			return nil, err
		}
		r = right
	}
	after := false
	seen := false
	for _, ch := range r.Children() {
		if ch == obj {
			seen = true
			continue
		}
		if seen && model.IsElement(ch) {
			after = true
		}
	}
	if after {
		if _, err := h.SplitAt(r, idx(r)+1, isProps); err != nil {
			return nil, err
		}
	}
	return r, nil
}

// deleteLive records the deletion of the live content of container c
// (the paragraph, or a wrapper in it) but the kept nodes: runs and
// equations go into the author's w:del, a complex field's character
// and code runs with its result (a field not kept goes whole, and
// model.Placeholders refuses a paragraph holding part of one);
// hyperlinks, fields, smart tags, custom XML, bidi wrappers and the
// author's own pending insertions (replaceBlocker refuses another's) are
// descended into, and what an insertion holds is removed, not marked
// (revise.Reviser.Delete); a content control,
// ruby, alternate content or unknown element (a placeholder delete
// lists) is removed outright, which track mode refused beforehand.
// Markers and properties stay. Directly, a wrapper holding no kept node
// goes with its content, unless it is or holds into, the wrapper the new
// content goes into (reuse.in; nil for none).
func deleteLive(env *Env, h *core.Handle, c *tree.Node, keep map[*tree.Node]bool, into *tree.Node) error {
	for _, n := range c.Elements() {
		switch {
		case keep[n], model.IsW(n, "pPr"), model.IsW(n, "p"):
		case model.IsW(n, "r") || model.IsLocal(n, "oMath") || model.IsLocal(n, "oMathPara"):
			if onlyProps(n) && !fieldCode(n) {
				continue
			}
			if err := env.Rev.Delete(h, []*tree.Node{n}); err != nil {
				return err
			}
		case descended(n):
			if env.Mode == ModeDirect && !holdsAny(n, keep) && (into == nil || !within(into, n)) {
				// Directly, the wrapper goes with its content; its markers
				// (a bookmark inside a link, or inside a wrapper in it)
				// and content outside a run (B89) stay, in its place.
				for _, m := range strayIn(n) {
					if err := h.PutBefore(m, n); err != nil {
						return err
					}
				}
				if err := h.RemoveNode(n); err != nil {
					return err
				}
				continue
			}
			if model.IsW(n, "fldSimple") {
				// Tracked, a deleted simple field is its complex field
				// runs (a w:del holds runs).
				if err := expandSimpleField(h, n); err != nil {
					return err
				}
				return deleteLive(env, h, c, keep, into)
			}
			if err := deleteLive(env, h, n, keep, into); err != nil {
				return err
			}
		case model.IsW(n, "sdt"), model.IsW(n, "ruby"), model.IsLocal(n, "AlternateContent"), model.Classify(n) == model.KindUnknown:
			if err := h.RemoveNode(n); err != nil {
				return err
			}
		}
	}
	return nil
}

// descended reports whether n is a wrapper deleteLive goes into: a
// hyperlink, a simple field, a smart tag, custom XML, a bidi wrapper or
// an insertion.
func descended(n *tree.Node) bool {
	return model.IsW(n, "hyperlink") || model.IsW(n, "fldSimple") || model.IsW(n, "smartTag") || model.IsW(n, "customXml") ||
		model.IsW(n, "dir") || model.IsW(n, "bdo") || model.IsW(n, "ins")
}

// strayIn returns the markers and the content outside a run in wrapper n
// and in the wrappers in it (descended), in document order.
func strayIn(n *tree.Node) []*tree.Node {
	var out []*tree.Node
	n.Walk(func(m *tree.Node) bool {
		if m == n {
			return true
		}
		if model.Classify(m) == model.KindMarker || model.ShownAs(m, false) == model.ShownStray {
			out = append(out, m)
			return false
		}
		return descended(m)
	})
	return out
}

// holdsAny reports whether n holds one of the kept nodes.
func holdsAny(n *tree.Node, keep map[*tree.Node]bool) bool {
	found := false
	n.Walk(func(c *tree.Node) bool {
		if keep[c] {
			found = true
		}
		return !found
	})
	return found
}

// fieldCode reports whether run r holds a complex field's character
// (w:fldChar) or code (w:instrText): it is part of a field, and goes
// when the field does.
func fieldCode(r *tree.Node) bool {
	return model.ChildW(r, "fldChar") != nil || model.ChildW(r, "instrText") != nil
}

// onlyProps reports whether run r holds nothing but properties and
// markers (a bookmark's run, a field's code): it is not content.
func onlyProps(r *tree.Node) bool {
	if !model.IsW(r, "r") {
		return false
	}
	for _, ch := range r.Elements() {
		switch model.Classify(ch) {
		case model.KindProps, model.KindMarker:
		default:
			return false
		}
	}
	return true
}

// replaceParagraphProperties gives p the style and paragraph CSS of the
// html's block element where they differ from what it has, as one
// tracked property change. A property p does not set directly whose
// value is the one it inherits under that style is not written
// (withoutInherited); one read shows on p that the block element leaves
// out is removed, so p inherits it (omittedProperties, rulings B10). styles
// are the document's, loaded once for the operation.
func replaceParagraphProperties(env *Env, h *core.Handle, p *tree.Node, a html.ParaAttrs, style string, styles *view.Styles) error {
	current := heldStyle(p)
	if style == "" && current != "" {
		// read does not name the default paragraph style: html naming
		// no style leaves a w:pStyle naming it as it is.
		if def, ok := styles.DefaultParagraphStyle(); ok && def == current {
			style = current
		}
	}
	css := ""
	if a.CSS.OK || a.IndentChars.OK {
		own := withoutInherited(a.CSS.V, p, styles.InheritedParagraph(style, style != ""))
		own = withoutShownIndent(own, styles.ResolvedParagraph(style, style != "", model.ChildW(p, "pPr")))
		chars := withoutShownChars(a.IndentChars.V, styles.ResolvedIndentChars(style, style != "", model.ChildW(p, "pPr")))
		css, _ = html.ParagraphPropertiesWith(own, chars, func(n string) string { return model.Side(p, n) }) //nolint:errcheck // checked before any change
	}
	omitted := omittedProperties(a, p, styles, style, style != "")
	if style == current && css == "" && len(omitted) == 0 {
		return nil
	}
	ppr, err := h.EnsureIn(p, docxedit.W("pPr"))
	if err != nil {
		return err
	}
	_, err = env.Rev.Property(h, ppr, func() error {
		if err := removeProperties(h, ppr, omitted); err != nil {
			return err
		}
		if style != current {
			if style == "" {
				if ps := model.ChildW(ppr, "pStyle"); ps != nil {
					if err := h.RemoveNode(ps); err != nil {
						return err
					}
				}
			} else if err := setStyle(h, p, style); err != nil {
				return err
			}
		}
		if css == "" {
			return nil
		}
		nodes, err := h.Workspace().Parse(ppr, []byte(css), map[string]string{"w": model.NSW})
		if err != nil {
			return err
		}
		chars := styles.InheritedIndentChars(style, style != "")
		for _, n := range nodes {
			if old := model.ChildW(ppr, n.Local()); old != nil {
				if err := mergeAttrs(h, old, n, chars); err != nil {
					return err
				}
				continue
			}
			if err := h.PlaceNew(ppr, n); err != nil {
				return err
			}
			if err := build.ClassLengths(h, n); err != nil {
				return err
			}
			if model.IsW(n, "ind") {
				for _, local := range []string{"left", "right", "start", "end", "firstLine", "hanging"} {
					if _, ok := model.Attr(n, local); !ok {
						continue
					}
					if err := writtenIndentForm(h, n, local, chars); err != nil {
						return err
					}
				}
			}
		}
		return nil
	})
	if err != nil {
		return err
	}
	return env.syncAdoption(h.Part(), p)
}

// heldStyle returns the style id paragraph p's own w:pStyle names, or
// "" when it names none.
func heldStyle(p *tree.Node) string {
	s, _ := model.ParagraphStyle(p)
	return s
}

// mergeAttrs gives the existing property element old the attribute
// values of n that differ from its own, keeping its other attributes: an
// echo of read's CSS changes nothing. An exact line height read shows
// in points is the same as an at-least one of the same height (read
// writes both as points). An indent n holds is one whose shown value
// changes (withoutShownIndent), so it is written even where old's twips
// attribute already holds it (a character unit overrode them); it
// replaces the attributes that state it another way and cancels a
// character unit the paragraph inherits (writtenIndentForm, chars from
// view.InheritedIndentChars). A length (build.ParagraphLength) is compared
// by value, not text: one held as "18pt" is the 360 twips the html
// gives, and stays as stored; a changed one is written in the form old
// holds it in (model.FormatTwips). An alignment of start is left's other
// name, as read shows it, and end right's (model.SideOf), so either
// stays. A multiple (a w:line with no rule) drops
// a rule other than auto, so the element never says two things about
// one property.
func mergeAttrs(h *core.Handle, old, n *tree.Node, chars []string) error {
	ind := model.IsW(old, "ind")
	for _, a := range n.Attrs() {
		local := a.Name
		if i := strings.IndexByte(local, ':'); i >= 0 {
			local = local[i+1:]
		}
		value := a.Value
		v, ok := model.Attr(old, local)
		if build.ParagraphLength(old.Local(), local) {
			if t, isLength := model.TwipsMeasure(a.Value); isLength {
				value = model.FormatTwips(v, ok, model.IsStrict(old), t)
			}
		}
		same := ok && v == value
		if ok && !ind && (same || local == "lineRule" && v != "auto" ||
			model.IsW(old, "jc") && model.SideOf(v) == model.SideOf(value)) {
			continue
		}
		if !same {
			if err := h.SetNodeAttr(old, qname(old, local), value); err != nil {
				return err
			}
		}
		if ind {
			if err := writtenIndentForm(h, old, local, chars); err != nil {
				return err
			}
		}
	}
	if !model.IsW(old, "spacing") {
		return nil
	}
	if _, line := model.Attr(n, "line"); !line {
		return nil
	}
	if _, rule := model.Attr(n, "lineRule"); rule {
		return nil
	}
	if v, ok := model.Attr(old, "lineRule"); ok && v != "auto" {
		return h.RemoveNodeAttr(old, qname(old, "lineRule"))
	}
	return nil
}

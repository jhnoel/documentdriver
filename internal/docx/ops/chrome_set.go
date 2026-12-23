package ops

import (
	"bytes"
	"errors"
	"fmt"
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// setStory is header.set and footer.set (headers.rs set_chrome_typed):
// the section's story of kind gets html's paragraphs as its whole
// content, in an existing story or a new one. The html accounts for the
// story's equations and placeholders (contract section 7, addresses
// counted across the story); kept ones move into the new paragraphs
// (equations are copied in track mode, the old one deleted with its
// paragraph). kind first turns the section's title page on (a tracked
// section property change); kind even turns the document's even and odd
// headers on, direct only (Word records no revision for a setting).
//
// Direct mode replaces the story's content. Track mode lays the change
// out so that accept-all leaves exactly the new content and reject-all
// the old (docxdriver's tracked_story): old paragraphs' content deleted
// and every old mark but the last; new paragraphs inserted before the
// last old one, the last new one's content joined into it with its
// properties recorded in a w:pPrChange. A new story's reference cannot
// be tracked, so rejecting leaves it empty (KeepsAdditions).
func (env *Env) setStory(c chrome, at *SectionAddress, k *ChromeKind, src string, del []string) error {
	kind := kindOf(k)
	sect, n, err := env.storySection(at)
	if err != nil {
		return err
	}
	// read's own markup of the story sent back as it is writes nothing
	// (rulings R2, R4), whatever it holds that the html input does not
	// build in a story (a table and its style attribute): it is compared
	// with what read shows before it is parsed.
	read, readPart, same := env.sentBackAsRead(sect, c, kind, src, del)
	if same {
		return nil
	}
	// A table read shows of the story is sent back as read shows it and
	// kept whole; the html around it is the story's paragraphs (ruling
	// B40).
	paras, tables, err := splitStoryTables(c.word+".set", read.HTML, src)
	if err != nil {
		return err
	}
	if len(paras) == 0 && len(tables.gaps) == 0 {
		paras = []build.Para{{Attrs: html.ParaAttrs{Tag: "p"}}}
	}
	track := env.Mode == ModeTrack
	if track && kind == "even" && !env.settingsOn("evenAndOddHeaders") {
		return reject("refused_in_mode", "kind", "%s kind even cannot be tracked while even and odd headers are off: turning them on changes a document setting (w:evenAndOddHeaders) that Word records no revision for; run document.set_even_odd_headers in a direct plan first", c.word+".set")
	}
	ref := storyRef(sect, c, kind)
	part := ""
	if ref != nil {
		if part, err = env.storyPart(ref); err != nil {
			return err
		}
		if part == "" {
			return reject("unreadable_target", "at", "section %d's %s %s reference does not resolve to a part of the package", n, kind, c.word)
		}
	}

	// What the old story holds, and what the html sends back.
	id := &build.Existing{Equations: build.Equations{}, Placeholders: map[string]model.Placeholder{}}
	var have []string
	// shown are the addresses read shows for the story's equations and
	// placeholders (readStory); a new story has none.
	shown := map[string]string{}
	// untracked names the first story child the tracked layout cannot
	// hold (a table, a content control).
	untracked := ""
	// keptRefs are the equations and placeholders of the tables the html
	// sent back, kept with them.
	var keptRefs []string
	if part != "" {
		root, err := env.storyRoot(part)
		if err != nil {
			return Unreadable("at", fmt.Sprintf("section %d's %s %s cannot be read", n, kind, c.word), FaultText(err))
		}
		if part != readPart {
			if read, err = env.readStory(part); err != nil {
				return Unreadable("at", fmt.Sprintf("section %d's %s %s cannot be read", n, kind, c.word), FaultText(err))
			}
		}
		shown = read.Refs
		eqs, phs, order := storyContentRefs(root, shown)
		have = order
		for ref, e := range eqs {
			latex, _, _ := math.OMMLToLaTeX(e)
			id.Equations[ref] = build.Equation{Node: e, LaTeX: latex}
		}
		id.Placeholders = phs
		if len(tables.gaps) > 0 {
			keptRefs = keptTableRefs(eqs, phs, order)
		}
		for _, ch := range root.Elements() {
			// A table sent back is kept, not tracked (ruling B40).
			if !isParagraphOrMarker(ch) && untracked == "" && !(model.IsW(ch, "tbl") && len(tables.gaps) > 0) {
				untracked = ch.Local()
			}
		}
	}
	sent, given := keptRefs, del
	for _, p := range paras {
		for _, a := range p.Atoms {
			if !isKept(a) {
				continue
			}
			sent = append(sent, a.Ref)
		}
	}
	// delete names content by the address read shows (ruling B42).
	if del, err = storyDeletes(c.word+".set", del, shown, keptRefs); err != nil {
		return err
	}
	if err := accountFor(have, sent, del, "html"); err != nil {
		return err
	}
	// An image sent back is named by the src read gave it (ruling B41).
	imgs := env.keptImagesIn(part)
	for _, p := range paras {
		for _, a := range p.Atoms {
			if isKept(a) {
				if err := imgs.check(a, id.Placeholders[a.Ref]); err != nil {
					return err
				}
			}
		}
	}
	lists, err := env.storyLists(paras, nil)
	if err != nil {
		return err
	}
	// A new equation takes the formatting of the story's first.
	eqTemplate := ""
	for _, ref := range have {
		if e, ok := id.Equations[ref]; ok {
			eqTemplate = math.RunProperties(e.Node)
			break
		}
	}
	opt := build.Options{CharacterStyle: env.characterStyle, Identity: id, EquationRunProperties: eqTemplate, ComplexFields: track}
	// Tracked, a story that the html leaves as it is records nothing, as
	// directly (rulings B21, R2): read's own markup sent back is a no-op,
	// its kept placeholders and content controls included.
	if track && part != "" && len(del) == 0 && (kind != "first" || titlePageOn(sect)) && env.storyUnchanged(part, paras, opt, shown, tables) {
		return nil
	}
	if track && untracked != "" {
		return reject("refused_in_mode", "html", "%s cannot be tracked here: the current story holds a %s, and only paragraphs are tracked in a header or footer; use a direct plan", c.word+".set", untracked)
	}
	// The op names this section's story: a part another reference names
	// too is copied for it before anything in it changes.
	if part != "" {
		shared, err := env.sharedStory(ref, part)
		if err != nil {
			return err
		}
		if shared && (len(del) > 0 || !env.storyUnchanged(part, paras, opt, shown, tables)) {
			return env.onOwnStory(c, sect, ref, part, func() error { return env.setStory(c, at, k, src, given) })
		}
	}

	sh, err := env.sectionHandle(sect)
	if err != nil {
		return err
	}
	if kind == "first" {
		if err := env.titlePage(sh, sect); err != nil {
			return err
		}
	}
	if kind == "even" && !track {
		if err := env.evenAndOdd(); err != nil {
			return err
		}
	}
	if part == "" {
		if part, err = env.newStory(sh, sect, c, kind); err != nil {
			return err
		}
	}
	root, err := env.storyRoot(part)
	if err != nil {
		return err
	}
	opt.Link, opt.LinkAnchor = env.storyLink(part), build.LinkSplitter(env.WS, part)
	if err := env.fillStory(env.Story(part, root), part, root, paras, opt, lists, track, nil, shown, tables); err != nil {
		return err
	}
	env.Deleted = append(env.Deleted, del...)
	return nil
}

// fillStory gives story root of part (held by h) paras as its whole
// content (setStory): paragraph by paragraph where the story pairs with
// the html (keepStory, which link serves), else through the tracked
// layout, or, directly, outright when the layout cannot hold the story.
// shown are the addresses read shows for the story's equations and
// placeholders (readStory).
// tables are the story's tables the html sent back (splitStoryTables),
// which keepStory keeps whole or refuses. A story written anew that had
// a text direction reports it lost (lostDirection).
func (env *Env) fillStory(h *core.Handle, part string, root *tree.Node, paras []build.Para, opt build.Options, lists *build.Lists, track bool, link func(string) (string, error), shown map[string]string, tables *storyTables) error {
	if kept, err := env.keepStory(h, part, root, paras, lists, link, shown, tables); kept || err != nil {
		return err
	}
	// A story that pairs keeps its placeholders where they are, in either
	// mode (keepStory); the tracked layout below would move them into new
	// paragraphs, which cannot be tracked (rulings R9, B40).
	if ref := keptPlaceholderIn(paras); track && ref != "" {
		return reject("refused_in_mode", "html", "%s keeps placeholder %s in a story it cannot edit paragraph by paragraph: moving existing content into a new paragraph cannot be tracked; use a direct plan, or list it in delete", tables.name(), ref)
	}
	if lost, ok := lostDirection(tables.name(), part, root); ok {
		env.Hazards = append(env.Hazards, lost)
	}
	olds := root.Elements()
	fill := func(p *tree.Node, para build.Para) ([][]*tree.Node, error) {
		if err := build.Properties(h, p, para.Attrs); err != nil {
			return nil, buildRejection(err, "html")
		}
		if err := lists.Apply(h, p, para.Attrs); err != nil {
			return nil, buildRejection(err, "html")
		}
		content, err := build.Inline(h, p, nil, para.Atoms, opt)
		if err != nil {
			return nil, buildRejection(err, "html")
		}
		return content.Groups, nil
	}
	newParagraph := func(before *tree.Node) (*tree.Node, error) {
		nodes, err := h.Workspace().Parse(root, []byte(`<w:p/>`), map[string]string{"w": model.NSW})
		if err != nil || len(nodes) != 1 {
			return nil, errors.Join(errors.New("ops: a new paragraph did not parse"), err)
		}
		return nodes[0], h.PlaceAt(root, nodes[0], before)
	}
	// The tracked layout serves direct mode too (the Reviser accepts what
	// it authored), so others' pending revisions in the story stay as
	// they are; only a story the layout cannot hold (a table, a content
	// control, a kept placeholder) is replaced outright, direct only.
	if !track && !trackable(olds, paras) {
		for _, para := range paras {
			p, err := newParagraph(nil)
			if err != nil {
				return err
			}
			if _, err := fill(p, para); err != nil {
				return err
			}
		}
		for _, o := range olds {
			if err := h.RemoveNode(o); err != nil {
				return err
			}
		}
		return nil
	}
	return env.trackStory(h, olds, paras, newParagraph, fill)
}

// storyUnchanged reports whether setting story part's content to paras
// directly leaves the story's bytes as they are: it makes the
// replacement on a private copy of the part's root (core.Private, a
// direct revise.Reviser, links only to relationships the part has, no
// new list definition), as paragraph.replace's unchanged does. A
// refusal or failure there is false: the real run decides. shown
// are the addresses read shows (readStory); tables the tables the html
// sent back (splitStoryTables).
func (env *Env) storyUnchanged(part string, paras []build.Para, opt build.Options, shown map[string]string, tables *storyTables) bool {
	root, err := env.storyRoot(part)
	if err != nil {
		return false
	}
	orig := root.Bytes()
	cp, err := tree.Parse(orig)
	if err != nil || cp.Root() == nil {
		return false
	}
	lists, err := env.storyLists(paras, func(string, []build.ListLevel) (string, error) {
		return "", errors.New("ops: a new list is never unchanged")
	})
	if err != nil {
		return false
	}
	priv := *env
	priv.Mode = ModeDirect
	priv.Rev = revise.New(env.Author, env.Now, revise.Direct)
	priv.Deleted, priv.Created, priv.Hazards = nil, nil, nil
	opt.ComplexFields = false
	opt.Link, opt.LinkAnchor = env.existingLink(part), build.LinkSplitter(env.WS, part)
	if err := priv.fillStory(core.Private(docxedit.Format, cp.Root()), part, cp.Root(), paras, opt, lists, false, opt.Link, shown, tables); err != nil {
		return false
	}
	if _, err := priv.Rev.Finish(); err != nil {
		return false
	}
	return bytes.Equal(cp.Root().Bytes(), orig)
}

// trackStory lays a tracked story replacement out (see setStory).
func (env *Env) trackStory(h *core.Handle, olds []*tree.Node, paras []build.Para,
	newParagraph func(before *tree.Node) (*tree.Node, error), fill func(*tree.Node, build.Para) ([][]*tree.Node, error)) error {
	var oldPs []*tree.Node
	for _, o := range olds {
		if model.IsW(o, "p") {
			oldPs = append(oldPs, o)
		}
	}
	for i, o := range oldPs {
		if err := expandSimpleFields(h, o); err != nil {
			return err
		}
		if err := env.Rev.DeleteContent(h, o); err != nil {
			if errors.Is(err, revise.ErrStructuredTag) {
				return reject("refused_in_mode", "html", "a paragraph of the current story holds a content control, which a tracked deletion cannot hold; use a direct plan")
			}
			return err
		}
		if i+1 < len(oldPs) && model.ParagraphMarkDel(o) == nil {
			if _, err := env.Rev.MarkParagraph(h, o, "del"); err != nil {
				return err
			}
		}
	}
	var last *tree.Node
	if len(oldPs) > 0 {
		last = oldPs[len(oldPs)-1]
	}
	for i, para := range paras {
		p, err := newParagraph(last)
		if err != nil {
			return err
		}
		groups, err := fill(p, para)
		if err != nil {
			return err
		}
		for _, g := range groups {
			if _, err := env.Rev.Insert(h, g); err != nil {
				return err
			}
		}
		final := i+1 == len(paras)
		switch {
		case !final:
			if _, err := env.Rev.MarkParagraph(h, p, "ins"); err != nil {
				return err
			}
		case last != nil:
			// The last new paragraph's content joins the last old one,
			// which takes its properties (its own in a w:pPrChange).
			for _, ch := range p.Elements() {
				if model.IsW(ch, "pPr") {
					continue
				}
				if err := h.Append(last, ch); err != nil {
					return err
				}
			}
			adopted, err := env.Rev.AdoptProperties(h, last, p)
			if err != nil {
				return err
			}
			if !adopted {
				return reject("operation_failed", "html", "the last paragraph of the current story has another author's pending property change (w:pPrChange); accept or reject it first")
			}
			if err := h.RemoveNode(p); err != nil {
				return err
			}
		}
	}
	return nil
}

// titlePage turns section sect's title page on (w:titlePg), a tracked
// section property change in track mode; nothing when it is on. A
// w:titlePg it makes is marked implied (dropTitlePage).
func (env *Env) titlePage(h *core.Handle, sect *tree.Node) error {
	if titlePageOn(sect) {
		return nil
	}
	t := model.ChildW(sect, "titlePg")
	made := t == nil
	_, err := env.Rev.Property(h, sect, func() error {
		t, err := h.EnsureIn(sect, docxedit.W("titlePg"))
		if err != nil {
			return err
		}
		if made {
			env.WS.MarkImplied(t)
		}
		if _, ok := model.Attr(t, "val"); ok {
			return h.SetNodeAttr(t, qname(t, "val"), "1")
		}
		return nil
	})
	return err
}

// dropTitlePage takes away section sect's w:titlePg when a header or
// footer op made it (titlePage) and the section has no first-page
// header or footer left, through h (a tracked section property change
// in track mode, which goes again with the one that made it).
func (env *Env) dropTitlePage(h *core.Handle, sect *tree.Node) error {
	t := model.ChildW(sect, "titlePg")
	if t == nil || !env.WS.Implied(t) || storyRef(sect, headerStory, "first") != nil || storyRef(sect, footerStory, "first") != nil {
		return nil
	}
	_, err := env.Rev.Property(h, sect, func() error { return h.RemoveNode(t) })
	return err
}

// emptySettings is a settings part without settings.
const emptySettings = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" + `<w:settings xmlns:w="` + model.NSW + `"/>`

// evenAndOdd turns the document's even and odd headers on, adding the
// settings part when there is none. A w:evenAndOddHeaders it makes is
// marked implied (dropEvenAndOdd).
func (env *Env) evenAndOdd() error {
	if env.settingsOn("evenAndOddHeaders") {
		return nil
	}
	part, ok := env.settingsPart()
	if !ok {
		part = "/word/settings.xml"
		if _, err := env.WS.AddPart(ctypes.RelSettings, ctypes.CTWordprocessingmlSettings, part, emptySettings); err != nil {
			return err
		}
	}
	h, err := env.WS.Core().Part(part)
	if err != nil {
		return err
	}
	root, err := env.storyRoot(part)
	if err != nil {
		return err
	}
	made := model.ChildW(root, "evenAndOddHeaders") == nil
	e, err := h.EnsureIn(root, docxedit.W("evenAndOddHeaders"))
	if err != nil {
		return err
	}
	if made {
		env.WS.MarkImplied(e)
	}
	if _, ok := model.Attr(e, "val"); ok {
		return h.SetNodeAttr(e, qname(e, "val"), "1")
	}
	return nil
}

// storyLink returns the hyperlink allocator of a story part: an existing
// external hyperlink relationship to the target, else a new one, with
// the relationships prefix declared on the part's root.
func (env *Env) storyLink(part string) func(string) (string, error) {
	return func(target string) (string, error) {
		id, err := env.findLink(part, target)
		if err != nil || id != "" {
			if err == nil {
				err = env.declareRelPrefix(part)
			}
			return id, err
		}
		rels, err := env.WS.Package().Rels(part)
		if err != nil {
			return "", err
		}
		env.WS.Core().DeclarePart(rels.Name())
		if id, err = rels.Add(env.WS.RelType(ctypes.RelHyperlink), target, true); err != nil {
			return "", err
		}
		return id, env.declareRelPrefix(part)
	}
}

// findLink returns the id of part's external hyperlink relationship to
// target, or "" when it has none.
func (env *Env) findLink(part, target string) (string, error) {
	rels, err := env.WS.Package().Rels(part)
	if err != nil {
		return "", err
	}
	return rels.HyperlinkTo(target), nil
}

// existingLink returns a Link that names the external hyperlink
// relationship of part to a target only if the part already has one,
// changing nothing; another target is an error.
func (env *Env) existingLink(part string) func(string) (string, error) {
	return func(target string) (string, error) {
		id, err := env.findLink(part, target)
		if err == nil && id == "" {
			err = errors.New("ops: no relationship to " + target)
		}
		return id, err
	}
}

// isParagraphOrMarker reports whether a story child is a paragraph or a
// range marker: the content a tracked story change can hold.
func isParagraphOrMarker(ch *tree.Node) bool {
	return model.IsW(ch, "p") || model.Classify(ch) == model.KindMarker
}

// trackable reports whether a story replacement fits the tracked layout:
// the old story holds paragraphs and markers only, without content
// controls, and the html keeps no placeholder.
func trackable(olds []*tree.Node, paras []build.Para) bool {
	for _, o := range olds {
		if !isParagraphOrMarker(o) || model.IsW(o, "p") && revise.ContentBlocker(o) != nil {
			return false
		}
	}
	for _, p := range paras {
		for _, a := range p.Atoms {
			if a.Kind == html.AtomOpaque {
				return false
			}
		}
	}
	return true
}

// dropEvenAndOdd takes away the document's w:evenAndOddHeaders when a
// header or footer op made it (evenAndOdd) and no section has an
// even-page header or footer left. Direct only: the setting is not
// tracked.
func (env *Env) dropEvenAndOdd() error {
	part, ok := env.settingsPart()
	if !ok {
		return nil
	}
	root, err := env.storyRoot(part)
	if err != nil {
		return nil //nolint:nilerr // a part that does not parse holds no element an operation made
	}
	e := model.ChildW(root, "evenAndOddHeaders")
	if e == nil || !env.WS.Implied(e) {
		return nil
	}
	_, x, err := env.Main()
	if err != nil {
		return err
	}
	for _, s := range view.SectPrNodes(x) {
		if storyRef(s, headerStory, "even") != nil || storyRef(s, footerStory, "even") != nil {
			return nil
		}
	}
	h, err := env.WS.Core().Part(part)
	if err != nil {
		return err
	}
	return h.RemoveNode(e)
}

// storyLists is the list builder of a story's paragraphs (ruling B21):
// a list whose data-list names a list the document defines joins it, as
// read shows it, and writes no definition; the others are planned as
// create plans them (data-list the new w:numId where it is free, the
// lists of one data-list one definition). A list attribute that cannot
// hold is refused at it (html@<attribute>). newList writes a definition
// (nil: build.NewListIn of the workspace).
func (env *Env) storyLists(paras []build.Para, newList func(string, []build.ListLevel) (string, error)) (*build.Lists, error) {
	var story []html.ParaAttrs
	for _, p := range paras {
		if p.Attrs.List.OK {
			story = append(story, p.Attrs)
		}
	}
	if newList == nil {
		newList = build.NewListIn(env.WS)
	}
	lists := &build.Lists{New: newList}
	if len(story) == 0 {
		return lists, nil
	}
	rest, err := lists.Join(story, model.LoadNumbering(env.ReadModel()))
	if err == nil {
		err = lists.Plan([][]html.ListAttrs{rest})
	}
	if at, ok := errors.AsType[*build.AttributeError](err); ok {
		return nil, reject("invalid_operation", "html@"+at.Attr, "%s", err.Error())
	}
	if err != nil {
		return nil, buildRejection(err, "html")
	}
	return lists, nil
}

// titlePageOn reports whether section sect's title page is on: a
// w:titlePg that is not off.
func titlePageOn(sect *tree.Node) bool {
	t := model.ChildW(sect, "titlePg")
	if t == nil {
		return false
	}
	v, _ := model.Attr(t, "val")
	return v != "0" && v != "false" && v != "off"
}

// storyDeletes checks del, the delete field of header.set or footer.set
// (op), against the story (ruling B42) and returns its entries with
// the paragraph part upper-cased, as read writes them. An entry names
// an equation or placeholder by the address read shows: shown maps
// each story-wide address (equation:N, opaque:N) to read's, and a
// story-wide address read shows another way (<paragraph>/opaque:N in a
// paragraph read addresses) is not_found at its index, the message
// giving read's form. An entry of tabled, the content of a table the
// html sends back (keptTableRefs), is invalid_operation: the table is
// kept as sent. Any other entry is left for accountFor.
func storyDeletes(op string, del []string, shown map[string]string, tabled []string) ([]string, error) {
	if len(del) == 0 {
		return del, nil
	}
	out := make([]string, len(del))
	for i, d := range del {
		d = canonicalContentRef(d)
		field := "delete[" + strconv.Itoa(i) + "]"
		if ref, ok := shown[d]; ok && ref != d {
			return nil, reject("not_found", field, "delete lists %s, which read shows as %s: name each equation and placeholder as read shows it", d, ref)
		}
		if slices.Contains(tabled, d) {
			return nil, reject("invalid_operation", field, "delete lists %s, which is inside a table the html sends back: %s keeps a table as read shows it, its content included, and does not change it; leave %s out of delete", d, op, d)
		}
		out[i] = d
	}
	return out, nil
}

// sentBackAsRead reports whether html src, with delete field del, is
// read's own markup of section sect's existing story of c and kind
// sent back as it is, so that header.set or footer.set leaves the
// document as it is (same): nothing deleted, and kind first or even
// already in effect (a title page, even and odd headers). It also
// returns what read shows of the story and its part (readStory), ""
// when the section has no story of that kind or it cannot be read; the
// operation then goes on as without this check.
func (env *Env) sentBackAsRead(sect *tree.Node, c chrome, kind, src string, del []string) (read view.Story, part string, same bool) {
	ref := storyRef(sect, c, kind)
	if ref == nil {
		return view.Story{}, "", false
	}
	part, err := env.storyPart(ref)
	if err != nil || part == "" {
		return view.Story{}, "", false
	}
	if read, err = env.readStory(part); err != nil {
		return view.Story{}, "", false
	}
	same = len(del) == 0 && !read.Blank && src == read.HTML &&
		(kind != "first" || titlePageOn(sect)) && (kind != "even" || env.settingsOn("evenAndOddHeaders"))
	return read, part, same
}

// keptPlaceholderIn returns the address of the first placeholder paras
// send back (an existing one kept by its data-ref), "" for none.
func keptPlaceholderIn(paras []build.Para) string {
	for _, p := range paras {
		for _, a := range p.Atoms {
			if a.Kind == html.AtomOpaque && isKept(a) {
				return a.Ref
			}
		}
	}
	return ""
}

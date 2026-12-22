package build

import (
	"errors"
	"fmt"
	"path"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// New notes. A <footnote> or <endnote> in a body paragraph's HTML is a
// reference run where it stands and a w:footnote (w:endnote) in the main
// document's footnotes (endnotes) part, built as Word builds one: a
// paragraph in the "footnote text" ("endnote text") style, when the
// document has it, that opens with the w:footnoteRef (w:endnoteRef) mark
// and a space, then the body. The part, its content type and
// relationship, its separator and continuation separator (ids -1 and 0)
// and the settings' w:footnotePr (w:endnotePr) naming them, as Word
// writes them, are added with the first note of its kind in a document
// that has no such part. The two kinds differ only in these names
// (NoteKind); one writer (Notes) writes both.

// NoteKind is the kind of a note: a footnote or an endnote.
type NoteKind uint8

const (
	// FootnoteKind is a footnote: w:footnote in word/footnotes.xml.
	FootnoteKind NoteKind = iota
	// EndnoteKind is an endnote: w:endnote in word/endnotes.xml.
	EndnoteKind
)

// KindOf returns the kind of an html note (html.AtomObject's Endnote).
func KindOf(endnote bool) NoteKind {
	if endnote {
		return EndnoteKind
	}
	return FootnoteKind
}

// Name returns the kind's element name, which is also its HTML tag:
// "footnote" or "endnote".
func (k NoteKind) Name() string {
	if k == EndnoteKind {
		return "endnote"
	}
	return "footnote"
}

// Article returns the kind's name with its indefinite article: "a
// footnote" or "an endnote".
func (k NoteKind) Article() string {
	if k == EndnoteKind {
		return "an endnote"
	}
	return "a footnote"
}

// part returns the only notes part name of the kind read shows notes
// from (the view renders word/footnotes.xml and word/endnotes.xml).
func (k NoteKind) part() string { return "/word/" + k.Name() + "s.xml" }

// rel returns the relationship type of the kind's part.
func (k NoteKind) rel() string {
	if k == EndnoteKind {
		return ctypes.RelEndnotes
	}
	return ctypes.RelFootnotes
}

// contentType returns the content type of the kind's part.
func (k NoteKind) contentType() string {
	if k == EndnoteKind {
		return ctypes.CTWordprocessingmlEndnotes
	}
	return ctypes.CTWordprocessingmlFootnotes
}

// emptyPart returns a new notes part of the kind: the separator and
// continuation separator notes Word writes, ids -1 and 0 (in the
// corpus's Word-written endnotes parts, 422 of 454 have this shape),
// their spacing in the form of the document's conformance class
// (strict: universal measures in points, w:after="0pt" w:line="12pt", as
// Word's Strict notes parts hold it; model.FormatTwips).
func (k NoteKind) emptyPart(strict bool) string {
	n := k.Name()
	after, line := model.FormatTwips("", false, strict, 0), model.FormatTwips("", false, strict, 240)
	sep := func(typ, id string) string {
		return `<w:` + n + ` w:type="` + typ + `" w:id="` + id + `"><w:p><w:pPr><w:spacing w:after="` + after + `" w:line="` + line + `" w:lineRule="auto"/></w:pPr>` +
			`<w:r><w:` + typ + `/></w:r></w:p></w:` + n + `>`
	}
	return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
		`<w:` + n + `s xmlns:w="` + model.NSW + `" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"` +
		` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
		` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14">` +
		sep("separator", "-1") + sep("continuationSeparator", "0") + `</w:` + n + `s>`
}

// separatorProps returns the settings' note properties of the kind
// naming the new part's separators, as Word writes them (391 of the
// corpus's 454 Word-written documents with endnotes have exactly
// <w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>).
func (k NoteKind) separatorProps() string {
	n := k.Name()
	return `<w:` + n + `Pr><w:` + n + ` w:id="-1"/><w:` + n + ` w:id="0"/></w:` + n + `Pr>`
}

// StyleNames returns the names and Word's English ids of the kind's
// "text" paragraph style and "reference" character style.
func (k NoteKind) StyleNames() (textName, textID, refName, refID string) {
	if k == EndnoteKind {
		return "endnote text", "EndnoteText", "endnote reference", "EndnoteReference"
	}
	return "footnote text", "FootnoteText", "footnote reference", "FootnoteReference"
}

// Note is a new note's reference.
type Note struct {
	// Kind is the note's kind.
	Kind NoteKind
	// ID is the note's w:id.
	ID string
	// RunProperties is the w:rPr (w prefix) of the reference run.
	RunProperties string
}

// Reference returns the reference element of the note (w prefix):
// w:footnoteReference or w:endnoteReference with its id.
func (n Note) Reference() string {
	return `<w:` + n.Kind.Name() + `Reference w:id="` + n.ID + `"/>`
}

// NoteOptions are a note writer's settings.
type NoteOptions struct {
	// Track records each group of a new note's content (sibling runs,
	// hyperlinks and equations of its paragraph) as an insertion (the
	// operation's Reviser); nil records nothing.
	Track func(h *core.Handle, group []*tree.Node) error
	// ComplexFields is Options.ComplexFields for the notes' content.
	ComplexFields bool
	// Styles, when set, is called once per kind, before the first note
	// of that kind is written, to add the styles a new document's notes
	// of the kind use.
	Styles func(kind NoteKind) error
}

// Notes writes new footnotes and endnotes into the main document's
// notes parts. It reads a kind's part, its ids and the styles once, on
// the first note of that kind, so a lowering's notes cost the same
// however many came before; both kinds share one paragraph id
// allocator, free across the package.
type Notes struct {
	ws     *docxedit.Workspace
	opt    NoteOptions
	paraID func() (string, error)
	kinds  [2]*noteStory
}

// noteStory is one notes part being written: set up by its kind's first
// note.
type noteStory struct {
	kind               NoteKind
	h                  *core.Handle
	root               *tree.Node
	next               int64
	textStyle, refRPr  string
	link               func(string) (string, error)
	declaredRelPrefix  bool
	declaredParaPrefix bool
}

// NewNotes returns a note writer over the workspace's main document.
// Its Add is Options.Note.
func NewNotes(ws *docxedit.Workspace, opt NoteOptions) *Notes {
	return &Notes{ws: ws, opt: opt}
}

// Add writes a note of the kind whose body is the inline content body
// and returns its reference. A note inside the body (a footnote or an
// endnote), an image and a placeholder are refused (ErrContent); a
// document whose notes part of the kind read cannot show (not
// word/footnotes.xml, word/endnotes.xml) is refused as well.
func (n *Notes) Add(kind NoteKind, body []html.Atom) (Note, error) {
	return n.add(kind, nil, []NoteBlock{{Body: body}})
}

// NoteBlock is one block of a note read showed: a paragraph, its
// properties as read shows them (build.Properties: its style, or none,
// and its paragraph CSS) and its content (in the first paragraph, the
// content after its note mark), or, when Table is set, a table.
type NoteBlock struct {
	// Attrs are the paragraph's properties.
	Attrs html.ParaAttrs
	// Body is the paragraph's inline content.
	Body []html.Atom
	// Table, when set, makes the block a table, built as create builds
	// a table of the body (PlaceTable); Attrs and Body are then unused.
	Table *Table
}

// AddBlocks is Add for a note read showed (create given read's <aside
// data-notes>): the note has one block per entry of blocks, at least
// one, each paragraph with the properties its Attrs give instead of the
// note text style and each table built as the body's tables are; the
// first block is a paragraph, which opens with the note mark, its Body
// following the mark with no space added. A list paragraph (in a table
// cell too) is refused, and so is a table when the writer records
// insertions (Track).
func (n *Notes) AddBlocks(kind NoteKind, blocks []NoteBlock) (Note, error) {
	if len(blocks) == 0 || blocks[0].Table != nil {
		return Note{}, &ElementError{Element: kind.Name(), Msg: kind.Article() + " opens with a paragraph, which holds its note mark"}
	}
	for _, b := range blocks {
		if b.Table != nil && n.opt.Track != nil {
			return Note{}, &ElementError{Element: kind.Name(), Msg: kind.Article() + "'s table cannot be recorded as an insertion"}
		}
		if b.Attrs.List.OK || b.Attrs.Num.OK {
			return Note{}, &ElementError{Element: kind.Name(), Msg: "a note's paragraph cannot be a list item"}
		}
	}
	return n.add(kind, &blocks[0].Attrs, blocks)
}

// checkNoteBody returns a copy of a new note's body with copied
// equations' addresses dropped, refusing a note inside it (at the inner
// note's element), an image and a placeholder.
func checkNoteBody(kind NoteKind, body []html.Atom) ([]html.Atom, error) {
	body = append([]html.Atom(nil), body...)
	for i, a := range body {
		switch {
		case a.Kind == html.AtomNote:
			return nil, &ElementError{Element: KindOf(a.Endnote).Name(), Msg: kind.Article() + "'s body cannot hold a footnote or an endnote"}
		case a.Kind == html.AtomImage:
			return nil, &ElementError{Element: "img", Msg: kind.Article() + "'s body holds no image"}
		case a.Kind == html.AtomOpaque:
			return nil, contentErr("data-ref %s in %s: a placeholder names existing content, and a new note's body is new content", a.Ref, kind.Article())
		case a.Kind == html.AtomEquation && a.Ref != "":
			// A copied equation's address names nothing in a new note:
			// it is built from its LaTeX.
			obj := *a.AtomObject
			obj.Ref = ""
			body[i].AtomObject = &obj
		}
	}
	return body, nil
}

// add writes a note of the kind, one block per entry of paras (a
// paragraph, or a table after the first). Its first paragraph is in the
// note text style and holds the mark, a space and its body; with attrs
// (a note read showed), every paragraph is in its own entry's properties
// and the first holds the mark and its body.
func (n *Notes) add(kind NoteKind, attrs *html.ParaAttrs, paras []NoteBlock) (Note, error) {
	bodies := make([][]html.Atom, len(paras))
	nparas := 0
	for i, p := range paras {
		if p.Table != nil {
			continue
		}
		nparas++
		body, err := checkNoteBody(kind, p.Body)
		if err != nil {
			return Note{}, err
		}
		bodies[i] = body
	}
	s := n.kinds[kind]
	if s == nil {
		var err error
		if s, err = n.setup(kind); err != nil {
			return Note{}, err
		}
		n.kinds[kind] = s
	}
	name := kind.Name()
	id := strconv.FormatInt(s.next, 10)
	s.next++
	ppr, space := "", `<w:r><w:t xml:space="preserve"> </w:t></w:r>`
	if s.textStyle != "" && attrs == nil {
		ppr = `<w:pPr><w:pStyle w:val="` + xmlscan.EscapeAttr(s.textStyle, '"') + `"/></w:pPr>`
	}
	if attrs != nil {
		var ok bool
		if bodies[0], ok = cutSpace(bodies[0]); !ok {
			space = ""
		}
	}
	frag := `<w:` + name + ` w:id="` + id + `"><w:p>` + ppr +
		`<w:r>` + s.refRPr + `<w:` + name + `Ref/></w:r>` + space + `</w:p>` +
		strings.Repeat(`<w:p/>`, nparas-1) + `</w:` + name + `>`
	nodes, err := n.ws.Core().Parse(s.root, []byte(frag), nsW)
	if err != nil || len(nodes) != 1 {
		return Note{}, errors.Join(fmt.Errorf("build: a new %s did not parse", name), err)
	}
	note := nodes[0]
	if err := s.h.PlaceAt(s.root, note, nil); err != nil {
		return Note{}, err
	}
	if !s.declaredParaPrefix {
		if err := n.ws.Core().EnsureRootNamespace(kind.part(), docxedit.W14.Prefix, docxedit.W14.URIs[0], true); err != nil {
			return Note{}, err
		}
		s.declaredParaPrefix = true
	}
	var groups [][]*tree.Node
	p := model.ChildW(note, "p")
	for i, blk := range paras {
		if blk.Table != nil {
			// Before the next paragraph's skeleton, or at the note's end.
			if _, err := PlaceTable(s.h, note, p, blk.Table, n.cellParagraph(s)); err != nil {
				return Note{}, err
			}
			continue
		}
		if err := n.setParaID(s, p); err != nil {
			return Note{}, err
		}
		var mark []*tree.Node
		if i == 0 {
			if mark = p.Elements(); ppr != "" {
				mark = mark[1:]
			}
		}
		if attrs != nil {
			if err := Properties(s.h, p, paras[i].Attrs); err != nil {
				return Note{}, err
			}
		}
		content, err := Inline(s.h, p, nil, bodies[i], Options{Link: s.link, ComplexFields: n.opt.ComplexFields})
		if err != nil {
			return Note{}, err
		}
		pg := content.Groups
		switch {
		case mark == nil:
		case len(pg) > 0 && model.PrevElement(pg[0][0]) == mark[len(mark)-1]:
			// The body's first runs follow the mark: one insertion, as
			// Word records a new note.
			pg = append([][]*tree.Node{append(mark, pg[0]...)}, pg[1:]...)
		default:
			pg = append([][]*tree.Node{mark}, pg...)
		}
		groups = append(groups, pg...)
		p = model.NextElement(p)
	}
	if n.opt.Track != nil {
		for _, g := range groups {
			if err := n.opt.Track(s.h, g); err != nil {
				return Note{}, err
			}
		}
	}
	return Note{Kind: kind, ID: id, RunProperties: s.refRPr}, nil
}

// cutSpace returns the content after a note's mark, in read's form,
// without the plain space it opens with, and whether it had one: that
// space is Word's (and <footnote>'s) space run after the mark, written
// as such, so a note read showed is written as Word writes one and the
// one-paragraph form gives <footnote>'s bytes (ruling B11). A formatted
// leading space stays in its text.
func cutSpace(body []html.Atom) ([]html.Atom, bool) {
	if len(body) == 0 {
		return body, false
	}
	a := body[0]
	if a.Kind != html.AtomChar || a.Text == "" || a.Text[0] != ' ' || a.Fmt != (html.Fmt{}) || a.FmtPending.OK ||
		a.Link.OK || a.Field.OK || a.Ins.OK || a.Del.OK || a.Seed != nil {
		return body, false
	}
	if a.Text == " " {
		return body[1:], true
	}
	a.Text = a.Text[1:]
	return append([]html.Atom{a}, body[1:]...), true
}

// setParaID gives p, a new paragraph of the note story s, the next
// paragraph id.
func (n *Notes) setParaID(s *noteStory, p *tree.Node) error {
	pid, err := n.paraID()
	if err != nil {
		return err
	}
	return s.h.SetNodeAttr(p, docxedit.W14.Prefix+":paraId", pid)
}

// cellParagraph returns the PlaceParagraph that builds a paragraph of a
// table in a note of story s: a new paragraph with its id, its
// properties and its content, checked as a note paragraph's body is (no
// note, image or placeholder in it, no list).
func (n *Notes) cellParagraph(s *noteStory) PlaceParagraph {
	return func(h *core.Handle, container, at *tree.Node, para Para) error {
		if para.Attrs.List.OK || para.Attrs.Num.OK {
			return &ElementError{Element: s.kind.Name(), Msg: "a note's paragraph cannot be a list item"}
		}
		body, err := checkNoteBody(s.kind, para.Atoms)
		if err != nil {
			return err
		}
		p, err := parseOne(h, container, `<w:p/>`)
		if err != nil {
			return err
		}
		if err := h.PlaceAt(container, p, at); err != nil {
			return err
		}
		if err := n.setParaID(s, p); err != nil {
			return err
		}
		if err := Properties(h, p, para.Attrs); err != nil {
			return err
		}
		_, err = Inline(h, p, nil, body, Options{Link: s.link, ComplexFields: n.opt.ComplexFields})
		return err
	}
}

// setup finds or adds the notes part of the kind and reads what every
// note of it needs: the next id, the styles and the part's link
// allocator (and, with the first note of either kind, the paragraph id
// allocator).
func (n *Notes) setup(kind NoteKind) (*noteStory, error) {
	name, want := kind.Name(), kind.part()
	part, ok, err := n.ws.NotesPart(kind.rel())
	if err != nil {
		return nil, err
	}
	if ok && part != want {
		return nil, &ElementError{Element: name, Msg: fmt.Sprintf("the document's %ss part is %s; %ss are written only to %s, the part read shows them from", name, part, name, want)}
	}
	if !ok {
		if err := n.ws.MissingNotesPart(kind.rel()); err != nil {
			return nil, err
		}
		if at := "/" + path.Join(strings.TrimPrefix(path.Dir(n.ws.DocumentPart()), "/"), path.Base(want)); at != want {
			return nil, &ElementError{Element: name, Msg: fmt.Sprintf("the main document is %s; %ss are written only to %s, the part read shows them from", n.ws.DocumentPart(), name, want)}
		}
		if _, err := n.ws.AddPart(kind.rel(), kind.contentType(), want, kind.emptyPart(n.ws.Strict())); err != nil {
			return nil, err
		}
		if err := n.separatorSettings(kind); err != nil {
			return nil, err
		}
	}
	s := &noteStory{kind: kind}
	if s.h, err = n.ws.Core().Part(want); err != nil {
		return nil, err
	}
	doc, err := n.ws.Tree(want)
	if err != nil {
		return nil, err
	}
	if s.root = doc.Root(); s.root == nil || !model.IsW(s.root, name+"s") {
		return nil, &docxedit.UnreadablePartError{Part: want, Why: "has no w:" + name + "s root"}
	}
	s.next = 1
	for _, c := range s.root.Elements() {
		if v, err := strconv.ParseInt(model.AttrOr(c, "id"), 10, 64); err == nil && model.IsW(c, name) && v+1 > s.next {
			s.next = v + 1
		}
	}
	if n.opt.Styles != nil {
		if err := n.opt.Styles(kind); err != nil {
			return nil, err
		}
	}
	text, ref, err := n.styles(kind)
	if err != nil {
		return nil, err
	}
	s.textStyle, s.refRPr = text, `<w:rPr><w:vertAlign w:val="superscript"/></w:rPr>`
	if ref != "" {
		s.refRPr = `<w:rPr><w:rStyle w:val="` + xmlscan.EscapeAttr(ref, '"') + `"/></w:rPr>`
	}
	if n.paraID == nil {
		n.paraID = n.ws.PackageParaIDs()
	}
	link := Linker(n.ws, want)
	s.link = func(href string) (string, error) {
		if !s.declaredRelPrefix {
			uri := core.REL.URIs[0]
			if n.ws.Strict() {
				uri = core.REL.URIs[1]
			}
			if err := n.ws.Core().EnsureRootNamespace(want, core.REL.Prefix, uri, false); err != nil {
				return "", err
			}
			s.declaredRelPrefix = true
		}
		return link(href)
	}
	return s, nil
}

// separatorSettings adds the settings' w:footnotePr (w:endnotePr) naming
// the new part's separators, as Word writes it, when the document has a
// settings part without one.
func (n *Notes) separatorSettings(kind NoteKind) error {
	settings, err := n.ws.SettingsPart()
	if err != nil || settings == "" {
		return err
	}
	doc, err := n.ws.Tree(settings)
	if err != nil {
		return err
	}
	root := doc.Root()
	if root == nil || model.ChildW(root, kind.Name()+"Pr") != nil {
		return nil
	}
	h, err := n.ws.Core().Part(settings)
	if err != nil {
		return err
	}
	nodes, err := n.ws.Core().Parse(root, []byte(kind.separatorProps()), nsW)
	if err != nil || len(nodes) != 1 {
		return errors.Join(fmt.Errorf("build: the %s properties did not parse", kind.Name()), err)
	}
	if err := h.PlaceNew(root, nodes[0]); err != nil {
		return err
	}
	// Made for the new part: it goes with the part when the plan
	// removes every note again (docxedit.Workspace.DropUnused).
	n.ws.MarkImplied(nodes[0])
	return nil
}

// styles returns the style ids of the document's note text paragraph
// style and note reference character style of the kind ("footnote text"
// and "footnote reference", or the endnote ones), "" for one it does not
// declare. A style is found by its name (Word's built-in names are
// English in every language's documents) or else by Word's English
// style id.
func (n *Notes) styles(kind NoteKind) (text, ref string, err error) {
	part := "/" + path.Join(strings.TrimPrefix(path.Dir(n.ws.DocumentPart()), "/"), "styles.xml")
	if !n.ws.Package().Has(part) {
		return "", "", nil
	}
	doc, err := n.ws.Tree(part)
	if err != nil {
		return "", "", err
	}
	root := doc.Root()
	if root == nil {
		return "", "", nil
	}
	textName, textID, refName, refID := kind.StyleNames()
	var textByID, refByID string
	for _, s := range root.Elements() {
		if !model.IsW(s, "style") {
			continue
		}
		id := model.AttrOr(s, "styleId")
		name := ""
		if nm := model.ChildW(s, "name"); nm != nil {
			name = ascii.Lower(model.AttrOr(nm, "val"))
		}
		switch model.AttrOr(s, "type") {
		case "paragraph", "":
			if name == textName && text == "" {
				text = id
			}
			if id == textID {
				textByID = id
			}
		case "character":
			if name == refName && ref == "" {
				ref = id
			}
			if id == refID {
				refByID = id
			}
		}
	}
	if text == "" {
		text = textByID
	}
	if ref == "" {
		ref = refByID
	}
	return text, ref, nil
}

// note returns the reference run of a new note for atom a, to be placed
// under container: the note is written through Options.Note, or, for a
// reference to a note read showed (NoteID), Options.ReadNote.
func (b *builder) note(container *tree.Node, a html.Atom) (*tree.Node, error) {
	kind := KindOf(a.Endnote)
	var n Note
	var err error
	switch {
	case a.NoteID.OK && b.opt.ReadNote == nil:
		return nil, &ElementError{Element: "sup", Msg: "a note reference (<sup data-note>) can stand only in a paragraph of the document's body (a table cell included), not in a header, footer or note"}
	case a.NoteID.OK:
		n, err = b.opt.ReadNote(kind, a.NoteID.V)
	case b.opt.Note == nil:
		return nil, &ElementError{Element: kind.Name(), Msg: kind.Article() + " can be written only in a paragraph of the document's body (create, paragraph.insert, paragraph.replace, text.insert), not in a header, footer, table cell an operation writes, or a note"}
	default:
		n, err = b.opt.Note(kind, a.Body)
	}
	if err != nil {
		return nil, err
	}
	return b.elem(container, `<w:r>`+n.RunProperties+n.Reference()+`</w:r>`)
}

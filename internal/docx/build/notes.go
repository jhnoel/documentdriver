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
)

// New footnotes. A <footnote> in a body paragraph's HTML is a reference
// run where it stands and a w:footnote in the main document's footnotes
// part, built as Word builds one: a paragraph in the "footnote text"
// style (when the document has it) that opens with the w:footnoteRef
// mark and a space, then the body. The part, its content type and
// relationship, its separator and continuation separator (ids -1 and 0)
// and the settings' w:footnotePr naming them, as Word writes them, are
// added with the first note of a document that has no footnotes part.
// Endnotes are not written.

// footnotesPart is the only footnotes part name read shows notes from
// (the view renders word/footnotes.xml).
const footnotesPart = "/word/footnotes.xml"

// emptyFootnotes is a new footnotes part: the separator and continuation
// separator notes Word writes, ids -1 and 0.
const emptyFootnotes = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
	`<w:footnotes xmlns:w="` + model.NSW + `" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"` +
	` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
	` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14">` +
	`<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p></w:footnote>` +
	`<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>` +
	`</w:footnotes>`

// separatorProps is the settings' footnote properties naming the new
// part's separators, as Word writes them.
const separatorProps = `<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr>`

// errEndnote refuses an endnote: only footnotes are written.
var errEndnote = &ElementError{Element: "endnote", Msg: "endnotes cannot be written; only footnotes (<footnote>)"}

// Note is a new footnote's reference.
type Note struct {
	// ID is the footnote's w:id.
	ID string
	// RunProperties is the w:rPr (w prefix) of the reference run.
	RunProperties string
}

// FootnoteOptions are a footnote writer's settings.
type FootnoteOptions struct {
	// Track records each group of a new note's content (sibling runs,
	// hyperlinks and equations of its paragraph) as an insertion (the
	// operation's Reviser); nil records nothing.
	Track func(h *core.Handle, group []*tree.Node) error
	// ComplexFields is Options.ComplexFields for the notes' content.
	ComplexFields bool
	// Styles, when set, is called once, before the first note is
	// written, to add the styles a new document's notes use.
	Styles func() error
}

// Footnotes writes new footnotes into the main document's footnotes part.
// It reads the part, its ids and the styles once, on the first note, so
// a lowering's notes cost the same however many came before.
type Footnotes struct {
	ws  *docxedit.Workspace
	opt FootnoteOptions
	// Set up by the first note.
	ready              bool
	part               string
	h                  *core.Handle
	root               *tree.Node
	next               int64
	paraID             func() (string, error)
	textStyle, refRPr  string
	link               func(string) (string, error)
	declaredRelPrefix  bool
	declaredParaPrefix bool
}

// NewFootnotes returns a footnote writer over the workspace's main
// document. Its Add is Options.Footnote.
func NewFootnotes(ws *docxedit.Workspace, opt FootnoteOptions) *Footnotes {
	return &Footnotes{ws: ws, opt: opt}
}

// Add writes a footnote whose body is the inline content body and returns
// its reference. A note inside the body, an image and an endnote are
// refused (ErrContent); a document whose footnotes part read cannot show
// (not word/footnotes.xml) is refused as well.
func (f *Footnotes) Add(body []html.Atom) (Note, error) { return f.add(nil, body) }

// AddParagraph is Add for a note read showed (create given read's
// <aside data-notes>): the note's paragraph has the properties attrs
// gives (build.Properties: its style, or none, and its paragraph CSS)
// instead of the footnote text style, and body, the paragraph's content
// after its note mark as read shows it, follows the mark with no space
// added. A list paragraph is refused.
func (f *Footnotes) AddParagraph(attrs html.ParaAttrs, body []html.Atom) (Note, error) {
	if attrs.List.OK || attrs.Num.OK {
		return Note{}, &ElementError{Element: "footnote", Msg: "a note's paragraph cannot be a list item"}
	}
	return f.add(&attrs, body)
}

// add writes a footnote: its paragraph in the footnote text style, the
// mark, a space and body; with attrs, in attrs' properties, the mark and
// body.
func (f *Footnotes) add(attrs *html.ParaAttrs, body []html.Atom) (Note, error) {
	body = append([]html.Atom(nil), body...)
	for i, a := range body {
		switch {
		case a.Kind == html.AtomNote:
			return Note{}, &ElementError{Element: "footnote", Msg: "a footnote's body cannot hold a footnote or an endnote"}
		case a.Kind == html.AtomImage:
			return Note{}, &ElementError{Element: "img", Msg: "a footnote's body holds no image"}
		case a.Kind == html.AtomOpaque:
			return Note{}, contentErr("data-ref %s in a footnote: a placeholder names existing content, and a new note's body is new content", a.Ref)
		case a.Kind == html.AtomEquation && a.Ref != "":
			// A copied equation's address names nothing in a new note:
			// it is built from its LaTeX.
			obj := *a.AtomObject
			obj.Ref = ""
			body[i].AtomObject = &obj
		}
	}
	if !f.ready {
		if err := f.setup(); err != nil {
			return Note{}, err
		}
	}
	id := strconv.FormatInt(f.next, 10)
	f.next++
	pid, err := f.paraID()
	if err != nil {
		return Note{}, err
	}
	ppr, space := "", `<w:r><w:t xml:space="preserve"> </w:t></w:r>`
	if f.textStyle != "" && attrs == nil {
		ppr = `<w:pPr><w:pStyle w:val="` + string(tree.EscapeText(f.textStyle)) + `"/></w:pPr>`
	}
	if attrs != nil {
		space = ""
	}
	frag := `<w:footnote w:id="` + id + `"><w:p>` + ppr +
		`<w:r>` + f.refRPr + `<w:footnoteRef/></w:r>` + space + `</w:p></w:footnote>`
	nodes, err := f.ws.Core().Parse(f.root, []byte(frag), nsW)
	if err != nil || len(nodes) != 1 {
		return Note{}, errors.Join(errors.New("build: a new footnote did not parse"), err)
	}
	note := nodes[0]
	if err := f.h.PlaceAt(f.root, note, nil); err != nil {
		return Note{}, err
	}
	p := model.ChildW(note, "p")
	if !f.declaredParaPrefix {
		if err := f.ws.Core().EnsureRootNamespace(f.part, docxedit.W14.Prefix, docxedit.W14.URIs[0], true); err != nil {
			return Note{}, err
		}
		f.declaredParaPrefix = true
	}
	if err := f.h.SetNodeAttr(p, docxedit.W14.Prefix+":paraId", pid); err != nil {
		return Note{}, err
	}
	mark := p.Elements()
	if ppr != "" {
		mark = mark[1:]
	}
	if attrs != nil {
		if err := Properties(f.h, p, *attrs); err != nil {
			return Note{}, err
		}
	}
	content, err := Inline(f.h, p, nil, body, Options{Link: f.link, ComplexFields: f.opt.ComplexFields})
	if err != nil {
		return Note{}, err
	}
	if f.opt.Track != nil {
		groups := content.Groups
		if len(groups) > 0 && model.PrevElement(groups[0][0]) == mark[len(mark)-1] {
			// The body's first runs follow the mark: one insertion, as
			// Word records a new note.
			groups = append([][]*tree.Node{append(mark, groups[0]...)}, groups[1:]...)
		} else {
			groups = append([][]*tree.Node{mark}, groups...)
		}
		for _, g := range groups {
			if err := f.opt.Track(f.h, g); err != nil {
				return Note{}, err
			}
		}
	}
	return Note{ID: id, RunProperties: f.refRPr}, nil
}

// setup finds or adds the footnotes part and reads what every note needs:
// the next id, the styles, the paragraph id allocator and the part's
// link allocator.
func (f *Footnotes) setup() error {
	part, ok, err := f.ws.FootnotesPart()
	if err != nil {
		return err
	}
	if ok && part != footnotesPart {
		return &ElementError{Element: "footnote", Msg: fmt.Sprintf("the document's footnotes part is %s; notes are written only to %s, the part read shows them from", part, footnotesPart)}
	}
	if !ok {
		if name := "/" + path.Join(strings.TrimPrefix(path.Dir(f.ws.DocumentPart()), "/"), "footnotes.xml"); name != footnotesPart {
			return &ElementError{Element: "footnote", Msg: fmt.Sprintf("the main document is %s; notes are written only to %s, the part read shows them from", f.ws.DocumentPart(), footnotesPart)}
		}
		if _, err := f.ws.AddPart(ctypes.RelFootnotes, ctypes.CTWordprocessingmlFootnotes, footnotesPart, emptyFootnotes); err != nil {
			return err
		}
		if err := f.separatorSettings(); err != nil {
			return err
		}
	}
	f.part = footnotesPart
	if f.h, err = f.ws.Core().Part(f.part); err != nil {
		return err
	}
	doc, err := f.ws.Tree(f.part)
	if err != nil {
		return err
	}
	if f.root = doc.Root(); f.root == nil || !model.IsW(f.root, "footnotes") {
		return errors.New("build: the footnotes part has no w:footnotes root")
	}
	f.next = 1
	for _, c := range f.root.Elements() {
		if v, err := strconv.ParseInt(model.AttrOr(c, "id"), 10, 64); err == nil && model.IsW(c, "footnote") && v+1 > f.next {
			f.next = v + 1
		}
	}
	if f.opt.Styles != nil {
		if err := f.opt.Styles(); err != nil {
			return err
		}
	}
	text, ref, err := f.styles()
	if err != nil {
		return err
	}
	f.textStyle, f.refRPr = text, `<w:rPr><w:vertAlign w:val="superscript"/></w:rPr>`
	if ref != "" {
		f.refRPr = `<w:rPr><w:rStyle w:val="` + string(tree.EscapeText(ref)) + `"/></w:rPr>`
	}
	f.paraID = f.ws.PackageParaIDs()
	link := Linker(f.ws, f.part)
	f.link = func(href string) (string, error) {
		if !f.declaredRelPrefix {
			if err := f.ws.Core().EnsureRootNamespace(f.part, core.REL.Prefix, core.REL.URIs[0], false); err != nil {
				return "", err
			}
			f.declaredRelPrefix = true
		}
		return link(href)
	}
	f.ready = true
	return nil
}

// separatorSettings adds the settings' w:footnotePr naming the new part's
// separators, as Word writes it, when the document has a settings part
// without one.
func (f *Footnotes) separatorSettings() error {
	settings, err := f.ws.SettingsPart()
	if err != nil || settings == "" {
		return err
	}
	doc, err := f.ws.Tree(settings)
	if err != nil {
		return err
	}
	root := doc.Root()
	if root == nil || model.ChildW(root, "footnotePr") != nil {
		return nil
	}
	h, err := f.ws.Core().Part(settings)
	if err != nil {
		return err
	}
	nodes, err := f.ws.Core().Parse(root, []byte(separatorProps), nsW)
	if err != nil || len(nodes) != 1 {
		return errors.Join(errors.New("build: the footnote properties did not parse"), err)
	}
	return h.PlaceNew(root, nodes[0])
}

// styles returns the style ids of the document's "footnote text"
// paragraph style and "footnote reference" character style, "" for one
// it does not declare. A style is found by its name (Word's built-in
// names are English in every language's documents) or else by Word's
// English style id.
func (f *Footnotes) styles() (text, ref string, err error) {
	part := "/" + path.Join(strings.TrimPrefix(path.Dir(f.ws.DocumentPart()), "/"), "styles.xml")
	if !f.ws.Package().Has(part) {
		return "", "", nil
	}
	doc, err := f.ws.Tree(part)
	if err != nil {
		return "", "", err
	}
	root := doc.Root()
	if root == nil {
		return "", "", nil
	}
	var textByID, refByID string
	for _, s := range root.Elements() {
		if !model.IsW(s, "style") {
			continue
		}
		id := model.AttrOr(s, "styleId")
		name := ""
		if n := model.ChildW(s, "name"); n != nil {
			name = ascii.Lower(model.AttrOr(n, "val"))
		}
		switch model.AttrOr(s, "type") {
		case "paragraph", "":
			if name == "footnote text" && text == "" {
				text = id
			}
			if id == "FootnoteText" {
				textByID = id
			}
		case "character":
			if name == "footnote reference" && ref == "" {
				ref = id
			}
			if id == "FootnoteReference" {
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

// footnote returns the reference run of a new footnote for atom a, to be
// placed under container: the note is written through Options.Footnote,
// or, for a reference to a note read showed (NoteID), Options.ReadNote.
func (b *builder) footnote(container *tree.Node, a html.Atom) (*tree.Node, error) {
	if a.Endnote {
		return nil, errEndnote
	}
	var n Note
	var err error
	switch {
	case a.NoteID.OK && b.opt.ReadNote == nil:
		return nil, &ElementError{Element: "sup", Msg: "a note reference (<sup data-note>) can stand only in a paragraph of the document's body (a table cell included), not in a header, footer or note"}
	case a.NoteID.OK:
		n, err = b.opt.ReadNote(a.NoteID.V)
	case b.opt.Footnote == nil:
		return nil, &ElementError{Element: "footnote", Msg: "a footnote can be written only in a paragraph of the document's body (create, paragraph.insert, paragraph.replace, text.insert), not in a header, footer, table cell an operation writes, or a note"}
	default:
		n, err = b.opt.Footnote(a.Body)
	}
	if err != nil {
		return nil, err
	}
	return b.elem(container, `<w:r>`+n.RunProperties+`<w:footnoteReference w:id="`+n.ID+`"/></w:r>`)
}

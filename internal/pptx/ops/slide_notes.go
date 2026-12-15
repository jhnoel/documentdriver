package ops

import (
	_ "embed" // the new notes slide's XML
	"fmt"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// SlideSetSpeakerNotes is slide.set_speaker_notes: the slide's speaker notes, the text
// of its notes slide's body placeholder (p:ph type="body"), are made to
// show HTML, through text.set's writer. A slide without a notes slide
// gets one made from the deck's notes master; "" (or any HTML that is
// one empty paragraph) on such a slide writes nothing.
type SlideSetSpeakerNotes struct {
	Slide string
	HTML  string
}

// Name implements Op.
func (*SlideSetSpeakerNotes) Name() string { return "slide.set_speaker_notes" }

// notesSlideXML is a new notes slide: PowerPoint's own, derived from
// ppt/notesSlides/notesSlide1.xml of the PowerPoint 16 deck
// shapecrawler/ShapeCrawler.Tests/Assets/018.pptx in the corpus (sha256
// 022b101c142addb9ddc747fab5dfae9d52bd123f507d2554b78778f4c1fa2221):
// its prolog, root, group properties and its "Slide Image Placeholder
// 1" (p:ph type="sldImg") and "Notes Placeholder 2" (p:ph type="body"
// idx="1") shapes byte for byte, which are also the placeholder
// references 688 of the corpus's 700 PowerPoint notes body placeholders
// carry (whatever idx the notes master gives its own), less its slide
// number placeholder, the end-of-paragraph language and colour of the
// empty notes paragraph, and its p14:creationId extension (optional, as
// the PowerPoint 16 deck libreoffice-core/sd/qa/unit/data/pptx/
// tdf104788.pptx shows).
//
//go:embed fragments/notesSlide.xml
var notesSlideXML []byte

// apply makes the slide's notes show the operation's HTML.
func (o *SlideSetSpeakerNotes) apply(t *Tx) error {
	part, err := t.slideAt("at", o.Slide)
	if err != nil {
		return err
	}
	rels, err := t.pkg.Rels(part)
	if err != nil {
		return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "at", Message: "the slide's relationships cannot be read, so its notes slide cannot be found", Detail: cli.Explain(err), Cause: err}
	}
	notes, err := t.notesSlideOf(part, rels)
	if err != nil {
		return err
	}
	if notes == "" {
		empty, err := text.Empty(o.HTML)
		if err != nil {
			return fmt.Errorf("html: %w", err)
		}
		if empty {
			return nil // no notes slide shows empty notes already
		}
		if notes, err = t.addNotesSlide(part, rels); err != nil {
			return err
		}
	} else if pt, err := t.pkg.Part(notes); err != nil {
		return err
	} else if _, err := pt.Tree(); err != nil {
		return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "at", Message: "the slide's notes slide is not well formed", Detail: err.Error(), Cause: err}
	}
	ref, n, err := t.ws.NotesBody(notes)
	if err != nil {
		return refuse("at", "", "%s: %v", notes, err)
	}
	switch n {
	case 0:
		return refuse("at", "", "the notes slide %s has no body placeholder (p:ph type=\"body\") to hold the notes; the tool does not add one", notes)
	case 1:
	default:
		return refuse("at", "", "the notes slide %s has %d body placeholders (p:ph type=\"body\"), not one; the tool does not choose where the notes go", notes, n)
	}
	h, err := t.ws.Target(ref)
	if err != nil {
		return err
	}
	if err := text.SetAt(h, o.HTML, h.Rels(), edit.SlideName(part), nil, t.slideSpellings(part)...); err != nil {
		return fmt.Errorf("%s notes: %w", edit.SlideName(part), placeholderError(err))
	}
	t.notedSlides = append(t.notedSlides, edit.SlideName(part))
	return nil
}

// notesSlideOf returns the notes slide part of the slide ("" when it
// has none), refusing a slide with several notes slide relationships or
// one whose target is missing: a new notes slide beside it would leave
// two.
func (t *Tx) notesSlideOf(part string, rels *opc.Rels) (string, error) {
	var found []string
	for _, r := range rels.All() {
		if r.External() || !ctypes.Is(r.Type, ctypes.RelNotesSlide) {
			continue
		}
		tp, err := rels.TargetPart(r)
		if err != nil {
			return "", refuse("at", "", "the notes slide relationship %s of %s does not name a part: %v", r.ID, edit.SlideName(part), err)
		}
		found = append(found, tp)
	}
	switch {
	case len(found) == 0:
		return "", nil
	case len(found) > 1:
		return "", refuse("at", "", "%s has %d notes slide relationships; the tool does not choose one", edit.SlideName(part), len(found))
	case !t.pkg.Has(found[0]):
		return "", refuse("at", "", "the notes slide %s of %s is missing", found[0], edit.SlideName(part))
	}
	return found[0], nil
}

// addNotesSlide makes the slide a notes slide from notesSlideXML under
// the next free /ppt/notesSlides/notesSlideN.xml, related to the deck's
// notes master and back to the slide as PowerPoint relates them (rId1
// the notes master, rId2 the slide), and returns its name. It refuses a
// deck without a notes master (the tool does not invent one), with
// several, a notes master that cannot be read or has no body
// placeholder for the notes to take their place and look from, and a
// strict deck (the template is transitional).
func (t *Tx) addNotesSlide(slide string, rels *opc.Rels) (string, error) {
	pres, err := t.ws.Presentation()
	if err != nil {
		return "", err
	}
	prels, err := t.pkg.Rels(pres)
	if err != nil {
		return "", refuse("at", "", "the presentation's relationships cannot be read to find the notes master: %v", err)
	}
	var masters []opc.Relationship
	for _, r := range prels.All() {
		if !r.External() && ctypes.Is(r.Type, ctypes.RelNotesMaster) {
			masters = append(masters, r)
		}
	}
	const hint = "a deck saved by PowerPoint after its notes were opened has one"
	switch len(masters) {
	case 0:
		return "", refuse("at", hint, "%s has no notes slide and the deck has no notes master to make one from; the tool does not invent a notes master", edit.SlideName(slide))
	case 1:
	default:
		return "", refuse("at", "", "the presentation has %d notes master relationships; the tool does not choose one", len(masters))
	}
	mrel := masters[0]
	if mrel.Type != ctypes.RelNotesMaster {
		return "", refuse("at", "", "the deck uses the relationship vocabulary of %s; a new notes slide is made only in a transitional deck", mrel.Type)
	}
	master, err := prels.TargetPart(mrel)
	if err != nil || !t.pkg.Has(master) {
		return "", refuse("at", "", "the notes master relationship %s does not name a part of the deck", mrel.ID)
	}
	if err := t.notesMasterBody(master); err != nil {
		return "", err
	}
	names, err := t.newNames([]string{"/ppt/notesSlides/notesSlide.xml"})
	if err != nil {
		return "", err
	}
	name := names[opc.PartKey("/ppt/notesSlides/notesSlide.xml")]
	t.ws.DeclarePart(opc.ContentTypesName)
	if _, err := t.pkg.AddPart(name, notesSlideXML, ctypes.CTPresentationmlNotesSlide); err != nil {
		return "", err
	}
	t.ws.DeclarePart(name)
	nrels, err := t.pkg.Rels(name)
	if err != nil {
		return "", err
	}
	t.ws.DeclarePart(nrels.Name())
	if _, err := nrels.Add(mrel.Type, relTarget(name, master), false); err != nil {
		return "", err
	}
	if _, err := nrels.Add(ctypes.RelSlide, relTarget(name, slide), false); err != nil {
		return "", err
	}
	t.ws.DeclarePart(rels.Name())
	if _, err := rels.Add(ctypes.RelNotesSlide, relTarget(slide, name), false); err != nil {
		return "", err
	}
	return name, nil
}

// notesMasterBody refuses a notes master that cannot be read or has no
// body placeholder: the new notes slide's body placeholder has no
// position or text style of its own and takes both from the master's.
func (t *Tx) notesMasterBody(master string) error {
	pt, err := t.pkg.Part(master)
	if err != nil {
		return err
	}
	doc, err := pt.Tree()
	if err != nil {
		return refuse("at", "", "the notes master %s cannot be read to make a notes slide from: %v", master, err)
	}
	if len(derive.PlaceholdersOf(derive.Path(doc.Root(), derive.PML, "cSld", "spTree"), "body")) == 0 {
		return refuse("at", "", "the notes master %s has no body placeholder for a new notes slide's text to take its place from", master)
	}
	return nil
}

// NotedSlides returns the addresses of the slides slide.set_speaker_notes
// wrote, in order (a slide may repeat).
func (t *Tx) NotedSlides() []string { return append([]string(nil), t.notedSlides...) }

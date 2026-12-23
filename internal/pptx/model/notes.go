package model

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// Notes is a slide's speaker notes as read shows them: the text of its
// notes slide's body placeholder (p:ph type="body"), in the text grammar
// text.set and slide.set_speaker_notes take.
type Notes struct {
	// Part is the notes slide part; "" when the slide has none, and then
	// read shows no notes.
	Part string
	// HTML is the body placeholder's text, when Shown.
	HTML  string
	Shown bool
	// Reason says why a notes slide's text is not shown (Part set, Shown
	// false): the part cannot be read, or it has no body placeholder or
	// several.
	Reason string
}

// Notes reads the speaker notes of the slide part. A defect of the notes
// slide is not an error: the notes are left out with a Reason. The error
// is for a slide whose own relationships cannot be read.
func (d *Deck) Notes(slide string) (Notes, error) {
	n, body, ctx, err := d.notesBody(slide)
	if err == nil && body != nil {
		n.HTML = text.RenderAt(text.ReadBodyWith(body, ctx), ShortName(slide))
	}
	return n, err
}

// notesBody is Notes with the notes' text body and its context in place of
// HTML; the body is nil when the notes are not shown or have none.
func (d *Deck) notesBody(slide string) (Notes, *tree.Node, notesCtx, error) {
	var none notesCtx
	rels, err := d.pkg.Rels(slide)
	if err != nil {
		return Notes{}, nil, none, err
	}
	var targets []string
	for _, r := range rels.All() {
		if r.External() || !relType(r.Type, ctypes.RelNotesSlide) {
			continue
		}
		tp, err := rels.TargetPart(r)
		if err != nil {
			return Notes{Part: r.Target, Reason: "the notes slide relationship's target is not a part name: " + err.Error()}, nil, none, nil
		}
		targets = append(targets, tp)
	}
	switch {
	case len(targets) == 0:
		return Notes{}, nil, none, nil
	case len(targets) > 1:
		return Notes{Part: targets[0], Reason: fmt.Sprintf("the slide has %d notes slide relationships", len(targets))}, nil, none, nil
	}
	n := Notes{Part: targets[0]}
	if !d.pkg.Has(n.Part) {
		n.Reason = "the notes slide " + n.Part + " is missing"
		return n, nil, none, nil
	}
	pt, err := d.pkg.Part(n.Part)
	if err != nil {
		n.Reason = "unreadable: " + cli.Explain(err)
		return n, nil, none, nil
	}
	doc, err := pt.Tree()
	if err != nil {
		n.Reason = "unreadable: " + cli.Explain(err)
		return n, nil, none, nil
	}
	bodies := derive.PlaceholdersOf(derive.Path(doc.Root(), derive.PML, "cSld", "spTree"), "body")
	switch len(bodies) {
	case 0:
		n.Reason = `the notes slide has no body placeholder (p:ph type="body") to hold its text`
		return n, nil, none, nil
	case 1:
	default:
		n.Reason = fmt.Sprintf(`the notes slide has %d body placeholders (p:ph type="body"), not one`, len(bodies))
		return n, nil, none, nil
	}
	ctx, err := d.notesCtx(n.Part, doc.Root())
	if err != nil {
		n.Reason = "unreadable: " + cli.Explain(err)
		return n, nil, none, nil
	}
	n.Shown = true
	return n, derive.Child(bodies[0], derive.PML, "txBody"), ctx, nil
}

// notesCtx is the text context of a notes slide: colours through its
// notes master's colour map and theme (left without a hex when neither
// can be read, as a slide without a theme shows them), hyperlinks
// through the notes slide's relationships.
func (d *Deck) notesCtx(part string, root *tree.Node) (notesCtx, error) {
	rels, err := d.pkg.Rels(part)
	if err != nil {
		return notesCtx{}, err
	}
	var master, theme *tree.Document
	if name, mst, err := d.related(part, ctypes.RelNotesMaster); err == nil && mst != nil {
		master = mst
		if _, th, err := d.related(name, ctypes.RelTheme); err == nil {
			theme = th
		}
	}
	return notesCtx{cc: derive.SlideColorCtx(root, nil, rootOf(master), rootOf(theme)), rels: rels}, nil
}

// notesCtx resolves a notes body's colours and hyperlinks (text.Ctx).
type notesCtx struct {
	cc   derive.ColorCtx
	rels *opc.Rels
}

// Color returns the displayed hex of a colour element, or false when
// there is no colour element.
func (c notesCtx) Color(prop string, el *tree.Node) (string, bool) {
	var n derive.Notes
	col := c.cc.ShowColor(prop, el, nil, &n)
	if col == nil {
		return "", false
	}
	return strings.TrimPrefix(col.Hex, "#"), true
}

// Link returns the target and external flag of a relationship of the
// notes slide.
func (c notesCtx) Link(rid string) (string, bool, bool) {
	rel, ok := c.rels.Get(rid)
	if !ok {
		return "", false, false
	}
	return rel.Target, rel.External(), true
}

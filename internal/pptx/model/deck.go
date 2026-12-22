package model

import (
	"errors"
	"fmt"
	"path"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// Deck gives read access to a presentation's slides.
type Deck struct {
	pkg *opc.Package
	// PresPart is the presentation part name.
	PresPart string
	Pres     *tree.Document
	// W, H are the slide size in EMU (p:sldSz); zero if not derived, with
	// the reason in Omitted.
	W, H float64
	// Omitted lists presentation-level omissions; every slide read
	// repeats them.
	Omitted []Omission
	// Slides are the slide part names in presentation order.
	Slides []string
	// Package are notes on the package itself (a defective content
	// types stream), which the deck summary shows; Omitted repeats them.
	Package []Omission
	// Unlisted are the entries of the presentation's slide list that
	// name no slide part of the package, each left out of Slides with
	// the reason (Readable reports them).
	Unlisted []Omission

	media map[string]*MediaFacts // by part name, once read
}

// mediaFacts reads a media part's content type and the facts its bytes
// give, once per part.
func (d *Deck) mediaFacts(name string) (*MediaFacts, error) {
	if m, ok := d.media[name]; ok {
		return m, nil
	}
	pt, err := d.pkg.Part(name)
	if err != nil {
		return nil, err
	}
	b, err := pt.Bytes()
	if err != nil {
		return nil, err
	}
	ct, err := pt.ContentType()
	if err != nil {
		return nil, err
	}
	m := &MediaFacts{Type: ct, Media: derive.ReadMedia(b)}
	if d.media == nil {
		d.media = map[string]*MediaFacts{}
	}
	d.media[name] = m
	return m, nil
}

// relType reports whether a relationship's type t is want (a ctypes.Rel
// constant) in the transitional or the strict vocabulary.
func relType(t, want string) bool {
	return ctypes.Is(t, want)
}

// OpenDeck locates the presentation part and reads the slide list. A
// package without a readable presentation part is an
// *opc.MainPartError (Open lists the other failures).
func OpenDeck(p *opc.Package) (*Deck, error) {
	pres, doc, err := presentation(p)
	if err != nil {
		return nil, err
	}
	d := &Deck{pkg: p, PresPart: pres, Pres: doc}
	if err := p.RegistersTypes(); err != nil {
		// A content types stream that is missing, not well formed or
		// under another root is the input's defect: the deck is read,
		// with a note (contract section 10), as xlsx does.
		cte, ok := errors.AsType[*opc.ContentTypesError](err)
		if !ok || errors.Is(err, opc.ErrLimit) {
			return nil, err
		}
		x := Omission{opc.ContentTypesName[1:], cte.Detail() + ": no content type is read from it"}
		d.Omitted = append(d.Omitted, x)
		d.Package = append(d.Package, x)
	}
	root := d.Pres.Root()
	if sz := derive.Child(root, derive.PML, "sldSz"); sz == nil {
		d.Omitted = append(d.Omitted, Omission{"size", "presentation has no p:sldSz"})
	} else {
		cx, err1 := derive.AttrEMU(sz, "cx")
		cy, err2 := derive.AttrEMU(sz, "cy")
		if err := errors.Join(err1, err2); err != nil {
			d.Omitted = append(d.Omitted, Omission{"size", err.Error()})
		} else {
			d.W, d.H = float64(cx), float64(cy)
		}
	}
	prels, err := p.Rels(d.PresPart)
	if err != nil {
		return nil, err
	}
	lst := derive.Child(root, derive.PML, "sldIdLst")
	if lst == nil {
		return d, nil
	}
	for id := range lst.ElementsSeq() {
		rid, ok := derive.AttrNS(id, derive.REL, "id")
		if !ok {
			continue
		}
		r, ok := prels.Get(rid)
		if !ok {
			d.Unlisted = append(d.Unlisted, Omission{strings.TrimPrefix(d.PresPart, "/"), "the slide list names relationship " + rid + ", which the presentation's relationships do not have"})
			continue
		}
		name, err := prels.TargetPart(r)
		if err != nil {
			d.Unlisted = append(d.Unlisted, Omission{strings.TrimPrefix(d.PresPart, "/"), "the slide list's relationship " + rid + " names no part: " + cli.Explain(err)})
			continue
		}
		if !p.Has(name) {
			d.Unlisted = append(d.Unlisted, Omission{ShortName(name), strings.TrimPrefix(name, "/") + " is not in the package, though the presentation lists it"})
			continue
		}
		d.Slides = append(d.Slides, name)
	}
	return d, nil
}

// ShortName is a slide part's short name: /ppt/slides/slide3.xml -> slide3.
func ShortName(part string) string {
	return strings.TrimSuffix(path.Base(part), ".xml")
}

// ResolveSlide maps a slide argument (slide3, slide3.xml,
// ppt/slides/slide3.xml or /ppt/slides/slide3.xml) to a part name.
func (d *Deck) ResolveSlide(arg string) (string, error) {
	cands := []string{arg, "/" + arg}
	if !strings.Contains(arg, "/") {
		base := arg
		if !strings.HasSuffix(base, ".xml") {
			base += ".xml"
		}
		cands = append(cands, path.Join(path.Dir(firstOr(d.Slides, "/ppt/slides/x.xml")), base), "/ppt/slides/"+base)
	}
	for _, c := range cands {
		for _, s := range d.Slides {
			if strings.EqualFold(c, s) {
				return s, nil
			}
		}
	}
	return "", fmt.Errorf("no slide %q in the presentation's slide list", arg)
}

// firstOr returns the first slide part, or d when empty.
func firstOr(s []string, d string) string {
	if len(s) > 0 {
		return s[0]
	}
	return d
}

// partTree loads a part related to src by a relationship of type want (a
// ctypes.Rel constant, either vocabulary).
func (d *Deck) related(src, want string) (string, *tree.Document, error) {
	rels, err := d.pkg.Rels(src)
	if err != nil {
		return "", nil, err
	}
	for _, r := range rels.All() {
		if relType(r.Type, want) && !r.External() {
			name, err := rels.TargetPart(r)
			if err != nil {
				return "", nil, err
			}
			pt, err := d.pkg.Part(name)
			if err != nil {
				return "", nil, err
			}
			doc, err := pt.Tree()
			if err != nil {
				return "", nil, err
			}
			return name, doc, nil
		}
	}
	return "", nil, nil
}

// SlideInfo summarises one slide for the list mode.
type SlideInfo struct {
	// Index is the slide's 1-based place in presentation order.
	Index   int
	Part    string
	Name    string
	Title   string
	Objects int
	// Notes are the slide's speaker notes (Notes.Part "" when it has
	// none).
	Notes Notes
	// Unreadable is set when the slide part cannot be read: only
	// Index, Part and Name are derived.
	Unreadable bool
}

// List reads every slide and summarises it; it fails on the first slide
// that cannot be read.
func (d *Deck) List() ([]SlideInfo, error) {
	var out []SlideInfo
	infos := slideInfos{d: d}
	for i, s := range d.Slides {
		info, err := infos.of(s)
		if err != nil {
			return nil, err
		}
		info.Index = i + 1
		out = append(out, info)
	}
	return out, nil
}

// Readable reads every slide and summarises it as List does, except
// that a slide that cannot be read (a damaged zip member, XML that is
// not well formed) is left out, with an omission at its short name
// saying why (contract section 10); the others keep their presentation
// index. The package's own notes (Package) and the slide list's
// entries that name no slide part (Unlisted) come first among the
// omissions.
func (d *Deck) Readable() ([]SlideInfo, []Omission) {
	var out []SlideInfo
	om := slices.Concat(d.Package, d.Unlisted)
	infos := slideInfos{d: d}
	for i, s := range d.Slides {
		info, err := infos.of(s)
		if err != nil {
			om = append(om, Omission{ShortName(s), cli.Explain(err)})
			continue
		}
		info.Index = i + 1
		out = append(out, info)
	}
	return out, om
}

// slideInfos gives the Info of slide parts, reading each part once
// however often the slide list names it.
type slideInfos struct {
	d    *Deck
	seen map[string]slideInfo
}

// slideInfo is what Info returned for a part.
type slideInfo struct {
	info SlideInfo
	err  error
}

// of returns Info's result for part.
func (s *slideInfos) of(part string) (SlideInfo, error) {
	r, ok := s.seen[part]
	if !ok {
		r.info, r.err = s.d.Info(part)
		if s.seen == nil {
			s.seen = map[string]slideInfo{}
		}
		s.seen[part] = r
	}
	return r.info, r.err
}

// Info reads one slide part and summarises it as List does.
func (d *Deck) Info(part string) (SlideInfo, error) {
	sl, err := d.ReadSlide(part)
	if err != nil {
		return SlideInfo{}, fmt.Errorf("%s: %w", part, err)
	}
	info := SlideInfo{Part: part, Name: sl.Name, Objects: len(sl.Objects)}
	if info.Notes, err = d.Notes(part); err != nil {
		return SlideInfo{}, fmt.Errorf("%s: %w", part, err)
	}
	for _, o := range sl.Objects {
		if o.Ph != nil && (o.Ph.Type == "title" || o.Ph.Type == "ctrTitle") && o.node != nil {
			info.Title = plainText(o.node)
			break
		}
	}
	return info, nil
}

// plainText is the text of an object's paragraphs, joined by spaces.
func plainText(n *tree.Node) string {
	body := derive.Child(n, derive.PML, "txBody")
	if body == nil {
		return ""
	}
	var paras []string
	for p := range body.ElementsSeq() {
		if !derive.Is(p, derive.DML, "p") {
			continue
		}
		var b strings.Builder
		p.Walk(func(e *tree.Node) bool {
			if derive.Is(e, derive.DML, "t") {
				b.WriteString(e.Text())
			}
			return true
		})
		if s := strings.TrimSpace(b.String()); s != "" {
			paras = append(paras, s)
		}
	}
	return strings.Join(paras, " ")
}

package model

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// DefaultLimit is find's default --limit.
const DefaultLimit = 10000

// RefusedNotes is the NotReplaceable of a match in speaker notes, which
// slide.set_speaker_notes writes whole.
const RefusedNotes = "speaker_notes"

// FindRequest is a find command.
type FindRequest struct {
	Query      string
	IgnoreCase bool // casefold.Simple on both sides
	Limit      int  // 0: no limit
}

// FindResult is find's output.
type FindResult struct {
	Base      string     `json:"base"`
	Matches   []Match    `json:"matches"`
	Truncated *FindCut   `json:"truncated,omitempty"`
	Notes     []FindNote `json:"notes"`
}

// Match is one text that contains the query: the address of its shape or
// table cell, or its slide for speaker notes, the whole text, and why
// text.replace refuses the query there ("" when it takes it).
type Match struct {
	At             string `json:"at"`
	Text           string `json:"text"`
	NotReplaceable string `json:"not_replaceable,omitempty"`
}

// FindCut names the last match returned when the limit cut the search.
type FindCut struct {
	After string `json:"after"`
}

// FindNote says what could not be searched, and why.
type FindNote struct {
	At     string `json:"at"`
	Reason string `json:"reason"`
}

// finder is one search: the request, its query folded once when the search
// ignores case, the result being filled, and cut, set when the limit
// stopped the search.
type finder struct {
	d     *Deck
	req   FindRequest
	query string
	fold  func(string) string
	res   *FindResult
	cut   bool
}

// newFinder starts a search of d.
func newFinder(d *Deck, base string, req FindRequest) *finder {
	f := &finder{d: d, req: req, query: req.Query, fold: func(s string) string { return s }}
	if req.IgnoreCase {
		f.fold = casefold.Simple
		f.query = casefold.Simple(req.Query)
	}
	f.res = &FindResult{Base: base, Matches: []Match{}, Notes: []FindNote{}}
	f.omitted(d.Package)
	return f
}

// Find searches the text of every slide in presentation order: its shapes
// and table cells in paint order, then its speaker notes. A slide that
// cannot be read is left out with a note, as Readable leaves it out.
func (d *Deck) Find(base string, req FindRequest) *FindResult {
	f := newFinder(d, base, req)
	f.omitted(d.Unlisted)
	seen := map[string]bool{}
	for _, part := range d.Slides {
		if f.cut {
			break
		}
		if seen[part] {
			continue
		}
		seen[part] = true
		s, err := d.ReadSlide(part)
		if err != nil {
			f.note(ShortName(part), cli.Explain(err))
			continue
		}
		f.slide(s)
	}
	return f.res
}

// FindIn searches the one slide s, as Find searches each.
func (d *Deck) FindIn(s *Slide, base string, req FindRequest) *FindResult {
	f := newFinder(d, base, req)
	f.slide(s)
	return f.res
}

// slide searches the texts of slide s and then its speaker notes.
func (f *finder) slide(s *Slide) {
	for _, x := range s.Omitted {
		f.note(s.Name, x.Prop+": "+x.Reason)
	}
	for _, o := range s.Objects {
		f.object(s.Name+"/"+o.ID, o)
		if f.cut {
			return
		}
	}
	n, body, _, err := f.d.notesBody(s.Part)
	switch {
	case err != nil:
		f.note(s.Name, "notes: "+cli.Explain(err))
	case n.Part != "" && !n.Shown:
		f.note(s.Name, "notes: "+n.Reason)
	case body != nil:
		f.body(s.Name, body, RefusedNotes)
	}
}

// object searches the text of the shape or the cells of the table at.
// Other objects hold no text a plan can write.
func (f *finder) object(at string, o *Object) {
	switch {
	case o.Kind == Shape:
		if body := derive.Child(o.node, derive.PML, "txBody"); body != nil {
			f.body(at, body, "")
		}
	case o.Type == "table":
		tbl, _ := derive.TableElem(o.node)
		if tbl == nil {
			return
		}
		g := derive.ReadTable(tbl)
		if g.CellsErr != nil {
			f.note(at, "cells: "+g.CellsErr.Error())
			return
		}
		for i, row := range g.Cells {
			for k, c := range row {
				if f.cut {
					return
				}
				if !c.Merged() && c.Body != nil {
					f.body(at+"/row:"+strconv.Itoa(i+1)+"/cell:"+strconv.Itoa(k+1), c.Body, "")
				}
			}
		}
	}
}

// body records the text body at when it contains the query; refused is why
// text.replace refuses every match in it, "" when that depends on the
// match. A match past the limit is not recorded: it cuts the search.
func (f *finder) body(at string, body *tree.Node, refused string) {
	shown, found, why := text.Find(body, f.query, f.fold)
	if !found {
		return
	}
	if n := len(f.res.Matches); f.req.Limit > 0 && n >= f.req.Limit {
		after := f.res.Matches[n-1].At
		f.res.Truncated = &FindCut{After: after}
		f.note(after, fmt.Sprintf("search stopped after %d matches at --limit", n))
		f.cut = true
		return
	}
	if refused == "" {
		refused = why
	}
	f.res.Matches = append(f.res.Matches, Match{At: at, Text: shown, NotReplaceable: refused})
}

// note records what could not be searched.
func (f *finder) note(at, reason string) {
	f.res.Notes = append(f.res.Notes, FindNote{At: at, Reason: reason})
}

// omitted records what the deck left out, as the slide list notes it.
func (f *finder) omitted(om []Omission) {
	for _, x := range om {
		f.note(x.Prop, x.Reason)
	}
}

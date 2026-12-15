package ops

import (
	"strconv"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// SetPageMargins is section.set_margins (docxdriver's set_page_margins).
type SetPageMargins struct {
	At     *SectionAddress `json:"at" default:"null" doc:"The section: section:<paraId> as read shows it, section:final, section:N (positional) or section:$name; section 1 when omitted."`
	Top    *Points         `json:"top" default:"null"`
	Right  *Points         `json:"right" default:"null"`
	Bottom *Points         `json:"bottom" default:"null"`
	Left   *Points         `json:"left" default:"null"`
	Header *Points         `json:"header" default:"null"`
	Footer *Points         `json:"footer" default:"null"`
	Gutter *Points         `json:"gutter" default:"null"`
}

// opSectionSetMargins is section.set_margins's entry in the operation table.
var opSectionSetMargins = OpDef{
	Name: "section.set_margins", Oracle: "set_page_margins", New: func() Spec { return &SetPageMargins{} },
	Moved:       "`at` `section:n` ← `section`",
	Rules:       setPageMarginsRules,
	TrackGuards: []string{"a pending section property change by another author"},
}

// pageMarginDefaults are the margins a new w:pgMar starts from: CT_PageMar
// requires all seven attributes, and these are Word's (layout.rs
// ensure_pg_mar).
var pageMarginDefaults = [7]struct {
	local string
	v     int64
}{{"top", 1440}, {"right", 1440}, {"bottom", 1440}, {"left", 1440}, {"header", 720}, {"footer", 720}, {"gutter", 0}}

// Run sets the section's page margins (layout.rs set_page_margins_typed):
// the given attributes of its w:pgMar, created with Word's defaults when
// the section has none. Track mode records the properties before the
// change in a w:sectPrChange (its author's own pending one keeps its
// snapshot; another author's is refused); direct mode accepts it.
// Margins already as given write nothing.
func (o *SetPageMargins) Run(env *Env) error {
	s, err := env.section(o.At)
	if err != nil {
		return err
	}
	if err := s.guardChange(false); err != nil {
		return err
	}
	want := [7]*Points{o.Top, o.Right, o.Bottom, o.Left, o.Header, o.Footer, o.Gutter}
	if err := o.textArea(s.sect); err != nil {
		return err
	}
	changed, err := s.change(func(h *core.Handle, sect *tree.Node) error {
		mar := model.ChildW(sect, "pgMar")
		if mar == nil {
			var err error
			if mar, err = h.EnsureIn(sect, docxedit.W("pgMar")); err != nil {
				return err
			}
			for _, d := range pageMarginDefaults {
				if err := setW(h, mar, d.local, twipsInt(d.v)); err != nil {
					return err
				}
			}
		}
		for i, v := range want {
			if v == nil {
				continue
			}
			if err := setTwips(h, mar, pageMarginDefaults[i].local, int64(*v)); err != nil {
				return err
			}
		}
		return nil
	})
	if err != nil {
		return err
	}
	if !changed {
		return nil
	}
	return nil
}

// textArea refuses margins that leave the page no text area: left and
// right together as wide as the page or wider, or top and bottom (each
// by its size: a negative one keeps the text clear of the header or
// footer at that distance) as tall or taller. Margins the op leaves out
// are the section's (Word's defaults when it has none), and so is the
// page (Word's default letter page when it has no w:pgSz). The fault is
// at the first of the pair the op sets.
func (o *SetPageMargins) textArea(sect *tree.Node) error {
	side := func(v *Points, local string) int64 {
		if v != nil {
			return int64(*v)
		}
		def := int64(1440)
		if sect != nil && model.ChildW(sect, "pgMar") != nil {
			def = 0
		}
		t := sectInt(sect, "pgMar", local, def)
		if t < 0 {
			return -t
		}
		return t
	}
	pairs := []struct {
		a, b      *Points
		la, lb    string
		page      int64
		dimension string
	}{
		{o.Left, o.Right, "left", "right", sectInt(sect, "pgSz", "w", 12240), "width"},
		{o.Top, o.Bottom, "top", "bottom", sectInt(sect, "pgSz", "h", 15840), "height"},
	}
	for _, p := range pairs {
		if p.a == nil && p.b == nil {
			continue
		}
		sum := satAdd(side(p.a, p.la), side(p.b, p.lb))
		if sum < p.page {
			continue
		}
		field := p.la
		if p.a == nil {
			field = p.lb
		}
		return reject("invalid_operation", field, "%s and %s margins of %s pt leave no text area on a page %s pt %s",
			p.la, p.lb, formatPoints(sum), formatPoints(p.page), p.dimension)
	}
	return nil
}

// formatPoints writes a length in twips as points for a message.
func formatPoints(twips int64) string { return strconv.FormatFloat(float64(twips)/20, 'f', -1, 64) }

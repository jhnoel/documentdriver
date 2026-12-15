package read

import (
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// hyperlinks returns the entries of links (the sheet's, in document
// order) whose range intersects rows r1..r2, columns c1..c2, unclipped.
// A link's URL is the target of its r:id relationship in the sheet's
// relationships, which must be an external hyperlink relationship.
// Left out, each with a NoteHyperlink note at the link's range (or the
// sheet): a range that does not parse as a cell or area, an r:id whose
// relationship is missing, not of the hyperlink type or not external,
// or any r:id when the sheet's relationships cannot be read. The
// relationships are read only when a link in the rectangle has an r:id.
// The second result holds each entry's areas (one), for the read's cut.
func (b *Book) hyperlinks(sh *SheetInfo, links []sheet.Hyperlink, r1, c1, r2, c2 int) ([]HyperlinkEntry, [][]sheet.Box) {
	out := []HyperlinkEntry{}
	var boxes [][]sheet.Box
	var rels *opc.Rels
	relsTried := false
	for _, h := range links {
		if !h.AreaOK {
			b.Notes.Add(model.NoteHyperlink, model.SheetID(sh.Name), "a hyperlink whose range does not parse is left out")
			continue
		}
		a, c, d, e := h.Area.Bounds()
		if a > r2 || d < r1 || c > c2 || e < c1 {
			continue
		}
		at := model.Area(sh.Name, a, c, d, e)
		entry := HyperlinkEntry{At: at, Location: h.Location, Display: h.Display, Tooltip: h.Tooltip}
		if h.RID != "" {
			if !relsTried {
				relsTried = true
				var err error
				if rels, err = b.pkg.Rels(sh.Part); err != nil {
					b.recordLimit(err)
					b.Notes.Add(model.NotePart, sh.Part, "the sheet's relationships cannot be read; hyperlinks to URLs are left out")
					rels = nil
				}
			}
			if rels == nil {
				continue
			}
			r, ok := rels.Get(h.RID)
			if !ok || !ctypes.Is(r.Type, ctypes.RelHyperlink) || !r.External() {
				b.Notes.Add(model.NoteHyperlink, at, "the hyperlink's relationship is missing or is not an external hyperlink; it is left out")
				continue
			}
			entry.URL = r.Target
		}
		out = append(out, entry)
		boxes = append(boxes, []sheet.Box{{R1: a, C1: c, R2: d, C2: e}})
	}
	return out, boxes
}

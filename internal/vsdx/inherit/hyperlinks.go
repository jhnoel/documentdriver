package inherit

import (
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Hyperlink is one effective Hyperlink row of a shape in read's form
// (docs/contract.md §8): the row name, the six text cells as stored
// ("" when no sheet on the chain stores the cell), the three boolean
// cells (false when absent), where the row is stored, and the cells
// whose stored value is not a boolean (Bad), which read leaves out
// and names in omitted. Read shows it and object.set compares a plan's
// hyperlinks with it, so both use this one decoding.
type Hyperlink struct {
	Name                                                        string
	Description, Address, SubAddress, ExtraInfo, Frame, SortKey string
	NewWindow, Default, Invisible                               bool
	Origin                                                      Origin
	Bad                                                         []string
}

// Hyperlinks returns the effective Hyperlink rows of s in Rows order
// (the master's rows, then the shape's own), each cell resolved
// through Cell (the shape's own, else its master's).
func (r *Resolver) Hyperlinks(s *Shape) []Hyperlink {
	rows := r.Rows(s, vsd.SectionHyperlink)
	if len(rows) == 0 {
		return nil
	}
	out := make([]Hyperlink, 0, len(rows))
	for _, row := range rows {
		h := Hyperlink{Name: row.Key.Row, Origin: row.Origin}
		text := func(cell string) string {
			c, _, ok := r.Cell(s, row.Key.WithCell(cell))
			if !ok {
				return ""
			}
			return c.V
		}
		flag := func(cell string) bool {
			c, _, ok := r.Cell(s, row.Key.WithCell(cell))
			if !ok {
				return false
			}
			b, ok := vsd.Bool(c.V)
			if !ok {
				h.Bad = append(h.Bad, cell)
			}
			return b
		}
		h.Description = text(vsd.CellLinkDescription)
		h.Address = text(vsd.CellLinkAddress)
		h.SubAddress = text(vsd.CellLinkSubAddress)
		h.ExtraInfo = text(vsd.CellLinkExtraInfo)
		h.Frame = text(vsd.CellLinkFrame)
		h.SortKey = text(vsd.CellLinkSortKey)
		h.NewWindow = flag(vsd.CellLinkNewWindow)
		h.Default = flag(vsd.CellLinkDefault)
		h.Invisible = flag(vsd.CellLinkInvisible)
		out = append(out, h)
	}
	return out
}

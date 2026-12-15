package edit

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// LayerEdit is one change to a page's Layer section: the row with
// index IX gets Cells set (an existing row), is removed (Remove), or is
// added (New, Cells then being the whole row in vsd.LayerCells order).
type LayerEdit struct {
	IX     int
	Cells  []Cell
	New    bool
	Remove bool
}

// SetLayers applies edits, in order, to the Layer section of the page
// sheet of page (page0) in pages.xml: an existing row (matched by its
// IX) has its cells set (setRowCell: a cell it lacks is added at the
// end of the row), or is removed; a new row is appended to the
// section, which is created at the end of the page sheet's sections
// when the page has none. A section left without rows is removed. It
// checks nothing about membership or numbering: the caller refuses a
// removal shapes depend on. A missing page or row is an ErrNotFound
// error, a page without a page sheet an ErrNoPageSheet one.
func (w *Workspace) SetLayers(page string, edits []LayerEdit) error {
	if len(edits) == 0 {
		return nil
	}
	part, h, ps, err := w.layerTarget(page)
	if err != nil {
		return err
	}
	sec := findChild(ps, vsd.ElemSection, vsd.SectionLayer)
	for _, e := range edits {
		if e.New {
			if sec == nil {
				if sec, err = w.ensureSectionIn(part, ps, "v:PageSheet", vsd.SectionLayer); err != nil {
					return err
				}
			}
			if err := w.appendRow(part, sec, layerRowFragment(e.IX, e.Cells)); err != nil {
				return err
			}
			continue
		}
		row := layerRow(sec, e.IX)
		if row == nil {
			return fmt.Errorf("%w: %s layer row %d", ErrNotFound, page, e.IX)
		}
		if e.Remove {
			if err := h.RemoveNode(row); err != nil {
				return fmt.Errorf("vsdx edit: %w", err)
			}
			continue
		}
		for _, c := range e.Cells {
			if err := w.setRowCell(part, h, row, c); err != nil {
				return err
			}
		}
	}
	if sec != nil && child(sec, vsd.ElemRow) == nil && child(sec, vsd.ElemCell) == nil {
		if err := h.RemoveNode(sec); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
	}
	return nil
}

// layerTarget returns the pages part, a handle declaring the page
// sheet of page (page0) as the write's target, and the page sheet.
func (w *Workspace) layerTarget(page string) (string, *core.Handle, *tree.Node, error) {
	a, err := vsd.Parse(page)
	if err != nil {
		return "", nil, nil, fmt.Errorf("vsdx edit: %w", err)
	}
	if a.Kind != vsd.KindPage || a.InMaster || w.pagesPart == "" {
		return "", nil, nil, fmt.Errorf("%w: %s", ErrNotFound, page)
	}
	part := w.pagesPart
	d, err := w.core.Tree(part)
	if err != nil {
		return "", nil, nil, &Unreadable{Target: page, Detail: err.Error()}
	}
	ps := findPageSheet(d.Root(), a.Container, a.PageDup)
	if ps == nil {
		return "", nil, nil, fmt.Errorf("%w: %s", ErrNoPageSheet, page)
	}
	return part, w.core.Target(part, page, []*tree.Node{ps}), ps, nil
}

// RenumberLayers gives the Layer rows of the page sheet of page
// (page0) new indices: a row whose IX is a key of to gets the value
// as its IX, and the rows are then put in the order of their indices,
// moving only from the first row out of place (a nil to only puts
// them in order). Rows keep their cells and bytes; the caller
// rewrites the memberships that name them and refuses what it cannot
// rewrite. A page with no Layer section, or a row of the section with
// an IX that is not a number, is an ErrNotFound error.
func (w *Workspace) RenumberLayers(page string, to map[int]int) error {
	_, h, ps, err := w.layerTarget(page)
	if err != nil {
		return err
	}
	sec := findChild(ps, vsd.ElemSection, vsd.SectionLayer)
	if sec == nil {
		return fmt.Errorf("%w: %s layer section", ErrNotFound, page)
	}
	type indexed struct {
		row *tree.Node
		ix  int
	}
	var rows []indexed
	for r := range sec.ElementsSeq() {
		if !isElem(r, vsd.ElemRow) {
			continue
		}
		v, _ := r.Attr("IX")
		ix, err := strconv.Atoi(v)
		if err != nil {
			return fmt.Errorf("%w: %s layer row IX %q", ErrNotFound, page, v)
		}
		if nx, ok := to[ix]; ok && nx != ix {
			if err := h.SetNodeAttr(r, "IX", strconv.Itoa(nx)); err != nil {
				return fmt.Errorf("vsdx edit: %w", err)
			}
			ix = nx
		}
		rows = append(rows, indexed{r, ix})
	}
	sorted := slices.Clone(rows)
	slices.SortStableFunc(sorted, func(a, b indexed) int { return a.ix - b.ix })
	from := 0
	for from < len(rows) && rows[from].row == sorted[from].row {
		from++
	}
	for _, r := range sorted[from:] {
		if err := h.Append(sec, r.row); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
	}
	return nil
}

// layerRow returns the Row child of the Layer section sec whose IX is
// ix, or nil (also when sec is nil).
func layerRow(sec *tree.Node, ix int) *tree.Node {
	if sec == nil {
		return nil
	}
	want := strconv.Itoa(ix)
	for r := range sec.ElementsSeq() {
		if !isElem(r, vsd.ElemRow) {
			continue
		}
		if v, _ := r.Attr("IX"); v == want {
			return r
		}
	}
	return nil
}

// layerRowFragment returns a Layer Row of index ix holding cells, as
// XML.
func layerRowFragment(ix int, cells []Cell) []byte {
	var b strings.Builder
	b.WriteString("<Row IX='" + strconv.Itoa(ix) + "'>")
	for _, c := range cells {
		b.WriteString(propCellFragment(c.N, c.V, c.U))
	}
	b.WriteString("</Row>")
	return []byte(b.String())
}

// appendRow parses frag, one Row element, under the section sec of
// part and inserts it at the end of the section's rows.
func (w *Workspace) appendRow(part string, sec *tree.Node, frag []byte) error {
	nodes, err := w.core.Parse(sec, frag, nil)
	if err != nil {
		return fmt.Errorf("vsdx edit: layer row: %w", err)
	}
	if len(nodes) != 1 || nodes[0].Kind() != tree.ElementNode || !isElem(nodes[0], vsd.ElemRow) {
		return errors.New("vsdx edit: layer row fragment is not a single Row element")
	}
	pos, err := w.core.SlotEnd(sec, "v:Section", vsdxNS.Name(vsd.ElemRow), true, nil, nil)
	if err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	if err := w.core.Insert(part, pos, nodes[0], nil); err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	return nil
}

// ensureSectionIn returns the Section named name of the sheet element
// el (schema type typ, v:PageSheet), creating an empty one at the end
// of el's sections when it has none.
func (w *Workspace) ensureSectionIn(part string, el *tree.Node, typ, name string) (*tree.Node, error) {
	if s := findChild(el, vsd.ElemSection, name); s != nil {
		return s, nil
	}
	nodes, err := w.core.Parse(el, []byte("<Section N='"+xmlscan.EscapeAttr(name, '\'')+"'/>"), nil)
	if err != nil {
		return nil, fmt.Errorf("vsdx edit: %s section: %w", name, err)
	}
	if len(nodes) != 1 || nodes[0].Kind() != tree.ElementNode || !isElem(nodes[0], vsd.ElemSection) {
		return nil, errors.New("vsdx edit: section fragment is not a single Section element")
	}
	pos, err := w.core.SlotEnd(el, typ, vsdxNS.Name(vsd.ElemSection), true, nil, nil)
	if err != nil {
		return nil, fmt.Errorf("vsdx edit: %w", err)
	}
	if err := w.core.Insert(part, pos, nodes[0], nil); err != nil {
		return nil, fmt.Errorf("vsdx edit: %w", err)
	}
	return nodes[0], nil
}

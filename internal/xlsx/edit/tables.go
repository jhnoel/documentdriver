package edit

import (
	"maps"
	"path"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// The parts of a sheet's tables (table.add, table.delete): a table part
// (xl/tables/tableN.xml, small, written whole) and the sheet's table
// relationship to it. The sheet's tableParts element is the op's, set
// through SetElement.

// AddTablePart adds a table part holding text in the tables directory
// beside the sheet's (tables/tableN.xml, the first free N, as Excel
// names them), with its content type override and the sheet's table
// relationship, and returns the part and the relationship id.
func (s *Sheet) AddTablePart(text string) (part, rid string, err error) {
	dir, prefix := s.partsDir()
	n := 1
	for s.w.pkg.Has(path.Join(dir, "tables", "table"+strconv.Itoa(n)+".xml")) {
		n++
	}
	base := "tables/table" + strconv.Itoa(n) + ".xml"
	part = path.Join(dir, base)
	if err := s.w.AddPart(part, []byte(text), ctypes.CTSpreadsheetmlTable); err != nil {
		return "", "", err
	}
	if rid, err = s.addRel(ctypes.RelTable, prefix+base); err != nil {
		return "", "", err
	}
	s.w.made = append(s.w.made, tableMade{sheet: s.ref.Part, rid: rid, part: part})
	return part, rid, nil
}

// PartRels reports whether part has relationships of its own (a table
// linked to a query table has one): an error when its relationships
// part cannot be read.
func (w *Workspace) PartRels(part string) (bool, error) {
	rels, err := w.pkg.Rels(part)
	if err != nil {
		return false, err
	}
	return len(rels.All()) > 0, nil
}

// dropEmptyNewRels deletes each relationships part this plan created
// that no relationship is left in (a table or comments part added and
// deleted again), so that such a plan writes nothing. It runs in
// Finish, after the last op: opc keeps a source's relationships as one
// object for the whole plan, so an op could not delete the part and
// let a later op add to it.
func (w *Workspace) dropEmptyNewRels() error {
	for _, name := range slices.Sorted(maps.Keys(w.newRels)) {
		if !w.pkg.Has(name) {
			continue
		}
		rels, err := w.pkg.Rels(w.newRels[name])
		if err != nil {
			return err
		}
		if len(rels.All()) == 0 {
			if err := w.DeletePart(name); err != nil {
				return err
			}
		}
	}
	return nil
}

// BaseElement returns the top-level element local as the sheet's text
// held it before this plan's element edits (Element shows them), and
// whether it was there.
func (s *Sheet) BaseElement(local string) (string, bool) {
	var b strings.Builder
	occ := s.lay.element(local)
	for _, c := range occ {
		b.WriteString(s.base[c.start:c.end])
	}
	return b.String(), len(occ) > 0
}

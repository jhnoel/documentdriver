package shift

import "github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"

// deletedCell refuses the edit when the cell at t, which it deletes,
// anchors an array formula or a data table that reaches past the deleted
// rows or columns: the cells that stay would lose their formula. An
// anchor whose ref cannot be read goes with its cell.
func (w *sdW) deletedCell(t xmlscan.Token) error {
	if t.Kind == xmlscan.EmptyTag {
		return nil
	}
	if _, cut, ref, ftype, err := sdArrayCell(w.xml, t, w.e, w.isRow); err == nil && cut {
		return w.cutArray(ftype, ref)
	}
	return nil
}

// cutArray is the refusal of an edit that cuts the array formula or data
// table (ftype, the <f>'s t) that fills ref.
func (w *sdW) cutArray(ftype, ref string) error {
	kind := "a multi-cell array formula"
	if ftype == "dataTable" {
		kind = "a data table"
	}
	return &Refused{Construct: kind + " at " + w.e.Sheet + "!" + ref}
}

package edit

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// FilterDatabase is the built-in defined name Excel keeps beside a
// sheet's filter, scoped to the sheet and hidden: its text is the
// filter's range ('Sheet 1'!$A$1:$C$10).
const FilterDatabase = "_xlnm._FilterDatabase"

// SetFilterDatabase makes the FilterDatabase names scoped to sheet (by
// name, ignoring case) hold text: each one's stored formula is
// replaced (its other attributes kept), or, when the sheet has none,
// one is added as Excel writes it (name, localSheetId, hidden="1"),
// after the last name. It reports whether anything changed; a sheet the
// workbook does not have is ErrNotFound.
func (w *Workspace) SetFilterDatabase(sheet, text string) (bool, error) {
	ref, ok := w.SheetRef(sheet)
	if !ok {
		return false, fmt.Errorf("%w: sheet %s", ErrNotFound, sheet)
	}
	root, err := w.namesRoot()
	if err != nil {
		return false, err
	}
	changed, found := false, false
	if c := sml.MainChild(root, "definedNames"); c != nil {
		entries := sml.DefinedNames(c, len(w.sheets))
		k := 0
		for e := range c.ElementsSeq() {
			if !e.Is(c.Space(), "definedName") {
				continue
			}
			n := entries[k]
			k++
			if n.Local != ref.Index || !strings.EqualFold(n.Name, FilterDatabase) {
				continue
			}
			found = true
			if n.Text == text {
				continue
			}
			h, err := w.WorkbookHandle()
			if err != nil {
				return false, err
			}
			if err := h.SetText(e, text); err != nil {
				return false, err
			}
			changed = true
		}
	}
	if found {
		return changed, nil
	}
	return true, w.addDefinedName(FilterDatabase, ref.Name, text, true)
}

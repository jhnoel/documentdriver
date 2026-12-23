package edit

import (
	"errors"
	"testing"
)

// TestCheckBaseBorder: an entry that names a border the part does not have
// is no base for a new one; a part without borders has none to check.
func TestCheckBaseBorder(t *testing.T) {
	st := &Styles{part: "/xl/styles.xml", cellStyleXfs: -1}
	st.table.Fonts, st.table.Fills = []string{"<font/>"}, []string{"<fill/>"}
	st.table.XFs = []string{`<xf fontId="0" fillId="0" borderId="0"/>`, `<xf fontId="0" fillId="0" borderId="9"/>`}
	if err := st.checkBase(1); err != nil {
		t.Errorf("no borders: %v", err)
	}
	st.table.Borders = []string{"<border/>"}
	if err := st.checkBase(0); err != nil {
		t.Errorf("border 0 of 1: %v", err)
	}
	var u *Unreadable
	if err := st.checkBase(1); !errors.As(err, &u) {
		t.Errorf("border 9 of 1: %v", err)
	}
}

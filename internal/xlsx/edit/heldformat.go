package edit

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
)

// dropHeld returns f without the fields that cellXfs entry xf already
// has, as read --detail styles shows them (cellfmt.Of): a colour that
// matches (case aside), a number format, alignment or border that is
// the same, and a default (false, general, bottom, General, none) where
// read shows none and has no reason to leave a field out. held is true
// when nothing is left: the cell keeps its style index. Writing what
// read shows is then a no-op, however the part spells the elements.
func dropHeld(t StyleTable, xf int, f CellFormat) (rest CellFormat, held bool) {
	have, why := cellfmt.Of(t, xf)
	clean := len(why) == 0
	sameStr := func(set, shown *string, def string) bool {
		switch {
		case set == nil:
			return true
		case shown != nil:
			return strings.EqualFold(*set, *shown)
		default:
			return clean && def != "" && *set == def
		}
	}
	sameBool := func(set, shown *bool) bool {
		switch {
		case set == nil:
			return true
		case shown != nil:
			return *set == *shown
		default:
			return clean && !*set
		}
	}
	drop := func(p **string, shown *string, def string) {
		if sameStr(*p, shown, def) {
			*p = nil
		}
	}
	dropB := func(p **bool, shown *bool) {
		if sameBool(*p, shown) {
			*p = nil
		}
	}
	drop(&f.NumberFormat, have.NumberFormat, "General")
	dropB(&f.Bold, have.Bold)
	dropB(&f.Italic, have.Italic)
	dropB(&f.Underline, have.Underline)
	dropB(&f.Wrap, have.Wrap)
	drop(&f.Color, have.Color, "")
	drop(&f.Fill, have.Fill, "")
	drop(&f.Align, have.Align, "general")
	drop(&f.Valign, have.Valign, "bottom")
	if f.Border != nil {
		sameColor := (f.BorderColor == nil && have.BorderColor == nil) ||
			(f.BorderColor != nil && have.BorderColor != nil && strings.EqualFold(*f.BorderColor, *have.BorderColor))
		if sameStr(f.Border, have.Border, "none") && (*f.Border == "none" || sameColor) {
			f.Border, f.BorderColor = nil, nil
		}
	}
	return f, f == (CellFormat{})
}

// Holds reports whether cellXfs entry xf already has every field of f,
// as read --detail styles shows it, so that WithFormat gives xf back
// with nothing added; it changes nothing. An entry that exists holds
// even when it could not be the base of a new entry (checkBase): a
// format equal to what read shows needs no new entry, so a defect
// elsewhere in the styles part does not block it (contract §10). An
// entry that does not exist, or a value WithFormat refuses, does not
// hold: the caller writes as it would have and WithFormat reports the
// fault there.
func (st *Styles) Holds(xf int, f CellFormat) bool {
	if xf < 0 || xf >= len(st.table.XFs) {
		return false
	}
	p, err := PlanFormat(st.table, xf, f)
	return err == nil && p.XF == xf && p.NewNumFmt == "" && p.NewFont == "" && p.NewFill == "" && p.NewBorder == "" && p.NewXF == ""
}

// Shown returns cellXfs entry xf's format as read --detail styles shows
// it (cellfmt.Of) and the reasons for each field it leaves out.
func (st *Styles) Shown(xf int) (cellfmt.Format, []string) { return cellfmt.Of(st.table, xf) }

package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// SheetSet is sheet.set.
type SheetSet struct {
	At     SheetAddress `json:"at" doc:"The sheet: sheet:Budget, or $name."`
	State  *string      `json:"state" doc:"visible, hidden or very_hidden (hidden from Excel's Unhide list too), as read shows it."`
	Freeze *string      `json:"freeze" doc:"The first cell that scrolls, as read shows it: B2 keeps row 1 and column A in view, A2 the top row, B1 the first column; A1 unfreezes."`
}

// opSheetSet is sheet.set's entry in the operation table.
var opSheetSet = OpDef{
	Name: "sheet.set", New: func() Spec { return &SheetSet{} },
	Summary: "Hides or shows a sheet, and freezes or unfreezes its panes. A workbook keeps at least one visible sheet; hiding the active sheet makes the nearest visible sheet active, as Excel does.",
	Rules:   sheetSetRules,
}

// storedState maps sheet.set's state values to sheet@state as stored.
var storedState = map[string]string{"visible": "visible", "hidden": "hidden", "very_hidden": "veryHidden"}

// Run applies sheet.set. not_found for the sheet. state: the same state is a no-op;
// hiding the last visible sheet is operation_failed (path state). A
// sheet hidden while a workbookView's activeTab names it moves that
// view to the nearest visible sheet to its right, else to its left
// (Excel's choice; no bookViews is one view on sheet 0) and selects the
// new active worksheet's tab; a hidden worksheet's tab is never left
// selected. freeze: a worksheet only
// (operation_failed on a chartsheet or other sheet); a freeze the
// first sheetView already has (sheet.Freeze, so a frozenSplit pane
// counts) in every view is a no-op (FrozenAt: A1 over a pane that does
// not parse is one too); otherwise FreezeViews over sheetViews.
func (o *SheetSet) Run(env *Env) error {
	ref, ok := env.WS.SheetRef(o.At.Name)
	if !ok {
		return Refuse(cli.CodeNotFound, "at", "sheet %s not found", o.At.Name)
	}
	changed := false
	if o.State != nil {
		c, err := o.setState(env, ref)
		if err != nil {
			return err
		}
		changed = changed || c
	}
	if o.Freeze != nil {
		c, err := o.setFreeze(env, ref)
		if err != nil {
			return err
		}
		changed = changed || c
	}
	if changed {
		env.ChangedSheet(ref.Name, 0)
	}
	return nil
}

// setState applies state to ref and reports whether anything changed.
func (o *SheetSet) setState(env *Env, ref edit.SheetRef) (bool, error) {
	want := storedState[*o.State]
	if ref.State == want {
		return false, nil
	}
	sheets := env.WS.Sheets()
	if want != "visible" {
		others := false
		for _, s := range sheets {
			if s.Index != ref.Index && s.State == "visible" {
				others = true
				break
			}
		}
		if !others {
			return false, Refuse(cli.CodeOperationFailed, "state", "%s is the only visible sheet; a workbook keeps at least one visible sheet", ref.Name)
		}
	}
	if err := env.WS.SetSheetState(ref.Index, want); err != nil {
		return false, FromEdit(err, "at")
	}
	if want == "visible" {
		return true, nil
	}
	// A hidden sheet is never left selected: Excel groups selected tabs,
	// so edits would reach it.
	if err := selectTab(env, ref, false); err != nil {
		return false, err
	}
	tabs, err := env.WS.ActiveTabs()
	if err != nil {
		return false, err
	}
	for view, tab := range tabs {
		if tab != ref.Index {
			continue
		}
		next := nearestVisible(env.WS.Sheets(), ref.Index)
		if err := env.WS.SetActiveTab(view, next); err != nil {
			return false, err
		}
		if view == 0 {
			if err := selectTab(env, env.WS.Sheets()[next], true); err != nil {
				return false, err
			}
		}
	}
	return true, nil
}

// nearestVisible is the index of the visible sheet nearest to index:
// the first to its right, else the last to its left (the caller has
// made sure there is one).
func nearestVisible(sheets []edit.SheetRef, index int) int {
	for i := index + 1; i < len(sheets); i++ {
		if sheets[i].State == "visible" {
			return i
		}
	}
	for i := index - 1; i >= 0; i-- {
		if sheets[i].State == "visible" {
			return i
		}
	}
	return index
}

// selectTab sets (on) or clears tabSelected on a worksheet's
// sheetViews, and clears it on a chartsheet's; another kind of sheet is
// left alone.
func selectTab(env *Env, ref edit.SheetRef, on bool) error {
	if ref.Kind == edit.KindChartsheet && !on {
		return deselectChartsheet(env, ref)
	}
	if ref.Kind != edit.KindWorksheet {
		return nil
	}
	s, err := env.Sheet(ref.Name, "at")
	if err != nil {
		return err
	}
	views, present, err := s.Element("sheetViews")
	if err != nil || !present {
		return err
	}
	out, err := SelectViews(views, on)
	if err != nil {
		return err
	}
	if out == views {
		return nil
	}
	if err := s.SetElement("sheetViews", out); err != nil {
		return err
	}
	env.ChangedSheet(ref.Name, 0)
	return nil
}

// deselectChartsheet clears tabSelected in the sheetViews of chartsheet
// ref. A part that cannot be read is left alone: its defect does not
// block hiding the sheet.
func deselectChartsheet(env *Env, ref edit.SheetRef) error {
	text, err := env.WS.PartText(ref.Part)
	if err != nil {
		return nil //nolint:nilerr // the sheet's defect does not block
	}
	start, end, ok := childSpan(text, "sheetViews")
	if !ok {
		return nil
	}
	out, err := SelectViews(text[start:end], false)
	if err != nil || out == text[start:end] {
		return nil //nolint:nilerr // the sheet's defect does not block
	}
	if err := env.WS.SetPartText(ref.Part, text[:start]+out+text[end:]); err != nil {
		return FromEdit(err, "at")
	}
	env.ChangedSheet(ref.Name, 0)
	return nil
}

// childSpan returns the span of the first child element named local of
// the root of src, a part's text; false when there is none or src does
// not lex that far.
func childSpan(src, local string) (start, end int, ok bool) {
	inRoot := false
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return 0, 0, false
		}
		i = t.End
		switch {
		case !t.IsElement():
			continue
		case !inRoot:
			inRoot = true
			continue
		}
		if _, i, err = xmlscan.ElementEnd(src, t); err != nil {
			return 0, 0, false
		}
		if t.Local(src) == local {
			return t.Start, i, true
		}
	}
	return 0, 0, false
}

// setFreeze applies freeze to ref and reports whether anything changed.
func (o *SheetSet) setFreeze(env *Env, ref edit.SheetRef) (bool, error) {
	if ref.Kind != edit.KindWorksheet {
		return false, Refuse(cli.CodeOperationFailed, "freeze", "%s is not a worksheet; only a worksheet has panes", ref.Name)
	}
	cell, _ := formula.ParseCell(*o.Freeze)
	s, err := env.Sheet(ref.Name, "at")
	if err != nil {
		return false, err
	}
	views, _, err := s.Element("sheetViews")
	if err != nil {
		return false, err
	}
	p := s.Prefix()
	if done, err := FrozenAt(views, cell); err == nil && done {
		return false, nil
	}
	out, err := FreezeViews(views, p, cell)
	if err != nil {
		return false, Refuse(cli.CodeUnreadableTarget, "at", "the sheet's views cannot be read: %v", err)
	}
	if out == views {
		return false, nil
	}
	return true, s.SetElement("sheetViews", out)
}

package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// SheetReorder is sheet.reorder.
type SheetReorder struct {
	At       SheetAddress `json:"at" doc:"The sheet to move: sheet:Budget, or $name."`
	To       SheetAddress `json:"to" doc:"The sheet it goes next to."`
	Position Position     `json:"position" enum:"before,after" doc:"Before or after to."`
}

// opSheetReorder is sheet.reorder's entry in the operation table.
var opSheetReorder = OpDef{
	Name: "sheet.reorder", New: func() Spec { return &SheetReorder{} },
	Summary: "Moves a sheet's tab before or after another sheet. Sheet-scoped names and the active sheet follow it; a 3-D reference (Jan:Mar!B2) covers the sheets between its ends in the new order, as in Excel, and its cached values go stale.",
	Rules:   sheetReorderRules,
}

// Run applies sheet.reorder: not_found for either sheet (path at or
// to); a sheet moved next to itself is operation_failed (path to); a
// move that leaves the order as it was is a no-op. edit.MoveSheet moves
// the entry and renumbers what names a sheet by index. If any cell
// formula on a worksheet or defined name has a 3-D span whose sheets
// change (SpanMoved), the save asks for recalculation (MarkValues: the
// stale-values hazard). Changed: the moved sheet.
func (o *SheetReorder) Run(env *Env) error {
	ref, ok := env.WS.SheetRef(o.At.Name)
	if !ok {
		return Refuse(cli.CodeNotFound, "at", "sheet %s not found", o.At.Name)
	}
	to, ok := env.WS.SheetRef(o.To.Name)
	if !ok {
		return Refuse(cli.CodeNotFound, "to", "sheet %s not found", o.To.Name)
	}
	if to.Index == ref.Index {
		return Refuse(cli.CodeOperationFailed, "to", "a sheet cannot move next to itself")
	}
	before := env.WS.Order()
	perm, err := env.WS.MoveSheet(ref.Index, to.Index, o.Position == After)
	if err != nil {
		return FromEdit(err, "at")
	}
	if perm[ref.Index] == ref.Index {
		return nil
	}
	after := env.WS.Order()
	stale, err := spansMoved(env, before, after)
	if err != nil {
		return err
	}
	if stale {
		env.WS.MarkValues()
	}
	env.ChangedSheet(ref.Name, 0)
	return nil
}

// spansMoved reports whether a defined name or a worksheet's cell
// formula has a 3-D span the move changed; a worksheet that cannot be
// read counts as changed.
func spansMoved(env *Env, before, after []string) (bool, error) {
	names, err := env.WS.DefinedNames()
	if err != nil {
		return false, err
	}
	for _, n := range names {
		if SpanMoved(n.Text, before, after) {
			return true, nil
		}
	}
	for _, sr := range env.WS.Sheets() {
		if sr.Kind != edit.KindWorksheet {
			continue
		}
		// A sheet that cannot be read is not the target: its formulas
		// cannot be checked, so the values are taken as stale (§10).
		s, err := env.WS.Sheet(sr.Name)
		var u *edit.Unreadable
		if errors.As(err, &u) {
			return true, nil
		}
		if err != nil {
			return false, err
		}
		text, err := s.Text()
		if err != nil {
			return false, err
		}
		moved, err := SpanMovedInSheet(text, before, after)
		env.WS.Release(sr.Name)
		if errors.As(err, &u) || err != nil && errors.Is(err, sheet.ErrNotWorksheet) {
			return true, nil
		}
		if err != nil || moved {
			return moved, err
		}
	}
	return false, nil
}

package shift

import (
	"errors"
	"fmt"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TooLarge is a structural edit refused because the shared formulas it
// takes apart would make the worksheet part Part larger than Room bytes.
type TooLarge struct {
	Part string
	Room int64
}

// Error implements error.
func (t *TooLarge) Error() string {
	return fmt.Sprintf("the edit would make %s larger than %d bytes", t.Part, t.Room)
}

// errTooLarge is checkRoom's refusal, which Apply gives as a *TooLarge.
var errTooLarge = errors.New("shift: the formulas take more bytes than a part may hold")

// checkRoom refuses (errTooLarge) when the texts e makes PlanShared write
// for the shared groups of one sheet take more than room bytes together,
// before any of them is written; room 0 is no bound. Groups that could
// not come near it are not reckoned.
func checkRoom(groups []SharedGroup, sh formula.Sheets, e formula.Edit, room int64) error {
	if room <= 0 {
		return nil
	}
	var all int64
	for _, g := range groups {
		all += int64(len(g.Members)) * int64(len(g.Text))
	}
	if all <= room/4 {
		return nil
	}
	for _, g := range groups {
		room -= formula.SharedSize(formula.Group{Ref: g.Ref, Master: g.Master, Text: g.Text, Members: g.Members}, sh, e, room)
		if room < 0 {
			return errTooLarge
		}
	}
	return nil
}

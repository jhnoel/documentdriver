package shift

import (
	"errors"
	"fmt"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// Unlexed is a stored formula the shift must rewrite that does not lex
// cleanly (formula.Validate fails), so its rewrite cannot be faithful:
// either it names the edited sheet and cannot be read, or its rewritten
// text would lex into other tokens ("#N/D1" moved to "#N/AL1"). It is a
// defect of the input in what the op must edit, so Apply reports it as
// *edit.Unreadable (unreadable_target, contract §10; ruling C2), never
// as a *Refused limit of the tool.
type Unlexed struct {
	// Target is the unit id of what holds the formula: the sheet
	// ("sheet:Budget") or the defined name ("name:Tax").
	Target string
	// Where names the formula as the detail shows it: a cell
	// ("Budget!B2"), a name, or a block ("an x14 extension formula on
	// Budget").
	Where string
	// Text is the formula as stored.
	Text string
}

// Error describes the formula and why it cannot be rewritten.
func (u *Unlexed) Error() string {
	return fmt.Sprintf("the formula at %s (%q) does not lex cleanly, so the shift cannot rewrite it faithfully", u.Where, u.Text)
}

// unlexed returns u (Text set to text) when err is a formula rewrite
// refusal (*formula.Refusal) of a text that does not lex cleanly, and
// err otherwise: a refusal of a well-formed formula stays a limit of
// the tool (*Refused through shiftError). formula.Validate runs only on
// this error path.
func unlexed(err error, u Unlexed, text string) error {
	var refusal *formula.Refusal
	if err == nil || !errors.As(err, &refusal) || formula.Validate(text) == nil {
		return err
	}
	u.Text = text
	return &u
}

package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/prop"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// refuseAt places err, an operation's failure, at the plan field it is
// about (at, to, at[1], from_glue, ...), relative to the operation, with
// the message in the plan's terms: addr (the object's address as a plan
// writes it, slide3/s17), when given, then err. What is already placed
// keeps its own code and path: an error the operation classified (a
// *cli.Error), and the kinds the edit result classifies by type (an
// ambiguous or out-of-range text match, a value outside what its type
// allows, a value of the target that cannot be read, which is at at).
// An address that names nothing is not_found at field; anything else
// is operation_failed there.
func refuseAt(field, addr string, err error) error {
	if err == nil {
		return nil
	}
	var own *cli.Error
	var many *text.ManyError
	var rng *text.RangeError
	switch {
	case errors.As(err, &own), errors.As(err, &many), errors.As(err, &rng),
		errors.Is(err, prop.ErrNotDerived), errors.Is(err, text.ErrNoMatch):
		return err
	}
	code := cli.CodeOperationFailed
	if errors.Is(err, edit.ErrNoObject) || errors.Is(err, edit.ErrBadAddress) {
		code = cli.CodeNotFound
	}
	msg := err.Error()
	if addr != "" {
		msg = addr + ": " + msg
	}
	e := cli.Errorf(code, field, "%s", msg)
	e.Cause = err
	return e
}

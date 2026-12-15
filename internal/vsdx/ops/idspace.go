package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
)

// idSpaceError returns err as the refusal of an op that needs a new
// shape ID on page when the page has none left (edit.ErrIDSpace):
// operation_failed at at, naming the page. Any other err is returned
// unchanged.
func idSpaceError(err error, page string) error {
	if errors.Is(err, edit.ErrIDSpace) {
		return cli.Errorf(cli.CodeOperationFailed, "at", "%s has no shape ID left for a new shape: a shape on it already holds the largest ID, 4294967295", page)
	}
	return err
}

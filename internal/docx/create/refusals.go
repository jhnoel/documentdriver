package create

import (
	"errors"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// Errors are several refusals of the input, in document order.
type Errors []*Error

// Error joins the messages.
func (es Errors) Error() string {
	var b strings.Builder
	for _, e := range es {
		b.WriteString("; " + e.Error())
	}
	return strings.TrimPrefix(b.String(), "; ")
}

// withRefusals is refusal err of input together with every other style
// property and table attribute create refuses in it, so that one answer
// names them all; err itself when it is not a refusal or the only one.
func withRefusals(input string, err error) error {
	first, ok := errors.AsType[*Error](err)
	if !ok || first.Code != "invalid_operation" {
		return err
	}
	var all Errors
	known := false
	for _, r := range html.StyleRefusals(input, build.CheckTableCSS) {
		refused := htmlRefusal(r)
		if _, ok := errors.AsType[*build.AttributeError](r); ok {
			refused = contentRefusal(r)
		}
		if e, ok := errors.AsType[*Error](refused); ok {
			all = append(all, e)
			// The first refusal names the note it is in, if any, first.
			known = known || strings.HasSuffix(first.Msg, e.Msg)
		}
	}
	if !known {
		all = append(all, first)
	}
	if len(all) == 1 {
		return first
	}
	return all
}

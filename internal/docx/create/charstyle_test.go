package create

import (
	"errors"
	"testing"
)

// TestCharacterStyleRefusalPath: a span's data-style naming no character
// style of the new document is refused at html@data-style, the attribute
// that holds it, not at html@style (the path of a refused table CSS),
// with the message it had; in a header too.
func TestCharacterStyleRefusalPath(t *testing.T) {
	for _, in := range []string{
		`<p><span data-style="Nope">x</span></p>`,
		`<table><tr><td><p>a <span data-style="Nope">x</span></p></td></tr></table>`,
		`<section><header><p><span data-style="Nope">h</span></p></header><p>a</p></section>`,
	} {
		_, err := Build(in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != "html@data-style" || e.Msg != `style: unknown character style "Nope"` {
			t.Errorf("%s: %v (%+v), want invalid_operation at html@data-style", in, err, e)
		}
	}
}

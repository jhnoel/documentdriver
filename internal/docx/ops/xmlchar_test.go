package ops

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: checkWith (text.replace, text.insert, text.revise)
// refuses exactly the shared rows' characters XML cannot store, as
// invalid_operation at the field in cli.CharFault's words, and a
// carriage return, which plain text gives no meaning, besides.
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		s := xmlchartest.Text(row.R)
		err := checkWith("with", s)
		var rej *Rejection
		switch {
		case row.R == '\r':
			if !errors.As(err, &rej) || rej.Code != "invalid_operation" || rej.Field != "with" {
				t.Errorf("checkWith %U: %v, want invalid_operation at with", row.R, err)
			}
		case row.OK:
			if err != nil {
				t.Errorf("checkWith %U: %v, want stored", row.R, err)
			}
		default:
			if !errors.As(err, &rej) || rej.Code != "invalid_operation" || rej.Field != "with" || rej.Msg != cli.CharFault("with", s) {
				t.Errorf("checkWith %U: %v, want invalid_operation at with: %s", row.R, err, cli.CharFault("with", s))
			}
		}
	}
}

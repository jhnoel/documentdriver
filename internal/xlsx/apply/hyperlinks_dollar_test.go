package apply

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestHyperlinkLocationDollar: the "$" of a location's range is not part
// of the reference, the "$" of its sheet name is.
func TestHyperlinkLocationDollar(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := hlBook()
		b.Sheets[1].Name = "US$"
		b.Sheets[0].Tail, b.Sheets[0].Rels = "", nil
		for _, c := range []struct{ location, code string }{
			{"'US$'!$A$1", ""}, {"'US$'!A1:$B$2", ""}, {"Budget!$A$1", ""},
			{"US!A1", cli.CodeNotFound}, {"'U$S'!A1", cli.CodeNotFound},
		} {
			_, _, _, err := tbRun(t, b, &ops.RangeSetHyperlink{At: ops.AtRange("Budget!A1"), Location: ops.Ptr(c.location)})
			if code, _ := errCodePath(err); code != c.code || (err != nil) != (c.code != "") {
				t.Errorf("%s: %v, want code %q", c.location, err, c.code)
			}
		}
	})
}

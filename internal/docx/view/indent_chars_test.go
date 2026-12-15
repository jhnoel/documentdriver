package view

import (
	"math"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// TestHundredths: data-indent-chars numbers are the stored hundredths
// divided by 100, exactly, and html.ParseIndentChars reads each back to
// the same hundredths.
func TestHundredths(t *testing.T) {
	for v, want := range map[int64]string{
		0: "0", 200: "2", 150: "1.5", 216: "2.16", 7: "0.07", -5: "-0.05", -150: "-1.5", 1000: "10",
		math.MaxInt32: "21474836.47", math.MinInt32: "-21474836.48",
	} {
		got := hundredths(v)
		if got != want {
			t.Errorf("hundredths(%d) = %q, want %q", v, got, want)
		}
		ic, err := html.ParseIndentChars("left:" + got)
		if err != nil || !ic.Left.OK || ic.Left.V != v {
			t.Errorf("ParseIndentChars(left:%s) = %+v %v, want %d", got, ic, err, v)
		}
	}
}

package math

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestScaling: parsing and writing an equation of many characters or
// many runs costs in proportion to its length. The smaller sample takes
// tens of milliseconds, so that one garbage collection does not decide the
// ratio.
func TestScaling(t *testing.T) {
	canonical := func(n int) (func() error, error) {
		src := strings.Repeat("abcdefgh", 5*n)
		return func() error { _, err := CanonicalLaTeX(src, false); return err }, nil
	}
	read := func(n int) (func() error, error) {
		doc, err := tree.Parse([]byte(`<m:oMath xmlns:m="` + OMMLNS + `">` + strings.Repeat(`<m:r><m:t>abcdefgh</m:t></m:r>`, 40*n) + `</m:oMath>`))
		if err != nil {
			return nil, err
		}
		return func() error { OMMLToLaTeX(doc.Root()); return nil }, nil
	}
	laws.Scales(t, "equation characters", canonical)
	laws.TimeScales(t, "equation characters", canonical)
	laws.Scales(t, "equation runs", read)
	laws.TimeScales(t, "equation runs", read)
}

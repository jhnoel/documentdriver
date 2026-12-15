package htmlx

import (
	"fmt"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// largeShapes are the pathological input shapes of TestScalingLargeInputs:
// long text split by comments, many attributes, many paragraphs,
// deep-but-capped nesting over long text, many table cells, and one
// long run of letters after an ampersand (20,000 at laws.Large), which
// the character reference state reads. Each builds its input for n laws
// units; at laws.Large units every shape but that is the size this test
// has always parsed (200,000 comments or paragraphs,
// 48,000 attributes or cells, 100,000 characters under MaxDepth-1
// spans).
var largeShapes = []struct {
	name  string
	build func(n int) string
}{
	{"comments", func(n int) string { return "<p>" + strings.Repeat("a<!---->", 50*n) + "</p>" }},
	{"attributes", func(n int) string { return "<p" + attrs(12*n) + ">x</p>" }},
	{"paragraphs", func(n int) string { return strings.Repeat("<p>x", 50*n) }},
	{"nesting", func(n int) string { return strings.Repeat("<span>", MaxDepth-1) + strings.Repeat("x", 25*n) }},
	{"cells", func(n int) string { return "<table>" + strings.Repeat("<tr><td>x", 12*n) + "</table>" }},
	{"reference", func(n int) string { return "<p>&" + strings.Repeat("a", 5*n) }},
}

// TestScalingLargeInputs guards the HTML parser against quadratic paths
// on each of largeShapes: laws.Scales holds bytes and allocations at 4n
// against n units to at most 5.5 times in every run, and laws.TimeScales
// holds the time ratio to at most 8, a verdict only in make scaling
// (LAWS_TIME_VERDICT=1), so a quadratic loop that allocates nothing is
// caught there.
func TestScalingLargeInputs(t *testing.T) {
	for _, s := range largeShapes {
		t.Run(s.name, func(t *testing.T) {
			setup := func(n int) (func() error, error) {
				in := s.build(n)
				return func() error {
					if _, err := ParseHTML(in, Options{}); err != nil {
						return fmt.Errorf("parse %s at %d units: %w", s.name, n, err)
					}
					return nil
				}, nil
			}
			laws.Scales(t, "htmlx parse "+s.name, setup)
			laws.TimeScales(t, "htmlx parse "+s.name, setup)
		})
	}
}

// attrs returns n attributes of varied names, each with a leading space.
func attrs(n int) string {
	var b strings.Builder
	for i := range n {
		b.WriteString(" x")
		b.WriteString(strings.Repeat("y", i%7))
		b.WriteByte(byte('a' + i%26))
		b.WriteString(strconv.Itoa(i))
	}
	return b.String()
}

// TestLongestReference checks that the bounded scan of a character
// reference still reads the longest name. (Longer runs of letters are
// among the inputs of TestFrozenResults.)
func TestLongestReference(t *testing.T) {
	in := "<p>&CounterClockwiseContourIntegral;x"
	if got, want := parseDump(t, in, Options{}), "<p>\n  \"\u2233x\"\n"; got != want {
		t.Errorf("%q:\n%s\nwant:\n%s", in, got, want)
	}
}

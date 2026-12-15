package model

import (
	"math/rand/v2"
	"strconv"
	"strings"
	"testing"
)

// TestLevelTextParts (ruling B23): a placeholder is % and one digit, so
// %10 is %1 and the text 0; a % before no digit is text.
func TestLevelTextParts(t *testing.T) {
	for _, c := range []struct{ in, want string }{
		{"%1.", "[%1]."},
		{"%10", "[%1]0"},
		{"%1%10", "[%1][%1]0"},
		{"%0.%9", "[%0].[%9]"},
		{"(%1)%", "([%1])%"},
		{"%%1", "%[%1]"},
		{"a%b", "a%b"},
		{"", ""},
		{"•", "•"},
	} {
		var b strings.Builder
		for p := range LevelTextParts(c.in) {
			if p.Placeholder {
				if p.Text != "%"+strconv.Itoa(int(p.Digit)) {
					t.Errorf("%q: placeholder %q has digit %d", c.in, p.Text, p.Digit)
				}
				b.WriteString("[" + p.Text + "]")
				continue
			}
			b.WriteString(p.Text)
		}
		if b.String() != c.want {
			t.Errorf("LevelTextParts(%q) = %s, want %s", c.in, b.String(), c.want)
		}
	}
}

// expandNaive is ExpandLevelText as it was before LevelTextParts, a rune
// scan: the reference the property test compares with.
func expandNaive(text string, number func(level uint32) (string, bool)) string {
	var b strings.Builder
	rs := []rune(text)
	for i := 0; i < len(rs); i++ {
		if rs[i] != '%' {
			b.WriteRune(rs[i])
			continue
		}
		if i+1 < len(rs) && rs[i+1] >= '1' && rs[i+1] <= '9' {
			i++
			if n, ok := number(uint32(rs[i] - '1')); ok {
				b.WriteString(n)
			}
			continue
		}
		b.WriteRune('%')
	}
	return strings.TrimSpace(b.String())
}

// TestExpandLevelTextUnchanged: read's markers are what the rune scan
// gave on random level texts of %, digits, letters, spaces and a bullet:
// ruling B23 changes the check, not the markers.
func TestExpandLevelTextUnchanged(t *testing.T) {
	r := rand.New(rand.NewPCG(1, 2))
	alphabet := []string{"%", "%", "0", "1", "2", "9", ".", " ", "a", "•"}
	number := func(l uint32) (string, bool) { return "<" + strconv.Itoa(int(l)) + ">", l != 4 }
	for range 20000 {
		var b strings.Builder
		for range r.IntN(8) {
			b.WriteString(alphabet[r.IntN(len(alphabet))])
		}
		s := b.String()
		if got, want := ExpandLevelText(s, number), expandNaive(s, number); got != want {
			t.Fatalf("ExpandLevelText(%q) = %q, rune scan %q", s, got, want)
		}
	}
}

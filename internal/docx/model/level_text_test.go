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

// TestLevelTextFault (ruling B26): the one rule for a new level text of
// a list at a level: %1 up to the level's own number is a placeholder
// (%10 is %1 and 0); %0, a %n above the level, and a % before no digit
// or at the end are refused, the message naming the part.
func TestLevelTextFault(t *testing.T) {
	for _, c := range []struct {
		text  string
		level int
		// names is the part the refusal names; "" for none.
		names string
	}{
		{"%1.", 0, ""},
		{"%10", 0, ""},
		{"%1%10", 0, ""},
		{"%1.%2.%3.", 2, ""},
		{"%9", 8, ""},
		{"•", 0, ""},
		{"", 0, ""},
		{"(%1)", 0, ""},
		{"%0", 0, "%0"},
		{"%1.%0", 3, "%0"},
		{"%2.", 0, "%2"},
		{"%1.%20", 0, "%2"},
		{"%9", 7, "%9"},
		{"50%", 0, "%"},
		{"%", 0, "%"},
		{"%a", 3, "%"},
		{"%%1", 0, "%"},
		{"a%.%1", 0, "%"},
	} {
		msg, bad := LevelTextFault(c.text, c.level)
		switch {
		case c.names == "" && bad:
			t.Errorf("LevelTextFault(%q, %d) refuses: %s", c.text, c.level, msg)
		case c.names != "" && !bad:
			t.Errorf("LevelTextFault(%q, %d) accepts, want a refusal naming %s", c.text, c.level, c.names)
		case c.names != "" && !strings.HasPrefix(msg, "names "+c.names+",") && !strings.HasPrefix(msg, "names "+c.names+" "):
			t.Errorf("LevelTextFault(%q, %d) = %q, want it to name %s", c.text, c.level, msg, c.names)
		}
	}
}

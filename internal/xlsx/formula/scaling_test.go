package formula

import (
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestScalingLex: every token of one long run of name characters is lexed
// without walking the run to its end again, whatever the run is made of.
// lexesAs steps the lexer as Lex does but allocates nothing, so the time
// is the lexer's alone and not that of a growing token slice.
func TestScalingLex(t *testing.T) {
	for _, unit := range []string{"1.", "?", "a:", "'a':"} {
		laws.TimeScales(t, fmt.Sprintf("formula lexer, repeated %q", unit), func(n int) (func() error, error) {
			s := strings.Repeat(unit, 16*n)
			toks := Lex(s)
			return func() error {
				if !lexesAs(s, toks, nil) {
					return fmt.Errorf("%.20q… lexes in two ways", s)
				}
				return nil
			}, nil
		})
	}
}

// TestLexReadsARunOnce: the end of a run of name characters, and of a
// quoted name, is found once and remembered for the tokens inside it.
func TestLexReadsARunOnce(t *testing.T) {
	var m nameEnds
	s := strings.Repeat("1.", 50)
	if got := m.run(s+"+A1", 0); got != len(s) {
		t.Fatalf("run ends at %d, want %d", got, len(s))
	}
	// Another text, so an answer that reads it would differ.
	if got := m.run("1.+", 2); got != len(s) {
		t.Errorf("the run was read again: end %d, want %d", got, len(s))
	}
	if got := m.quoted("'a'", 0); got != 3 {
		t.Fatalf("quoted name ends at %d, want 3", got)
	}
	if got := m.quoted("'", 0); got != 3 {
		t.Errorf("the quoted name was read again: end %d, want 3", got)
	}
}

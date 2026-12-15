package formula

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// RenumberSheets returns f with every Sheet.N! reference prefix whose
// N is a key of ids rewritten to Sheet.ids[N]!, and whether it
// rewrote any (object.duplicate: references inside a copy follow the
// copy's new shape IDs). Text the lexer classifies as a string
// literal is never touched, and every other byte is kept, so a
// formula with no such reference comes back unchanged. foreign is
// the first reference f makes to another sheet in a form other than
// Sheet.N!, ThePage! or TheDoc! (a shape named by its name, such as
// Rectangle!Width, or a stray "!", as in Pages[Page-2]!Width), or ""
// when there is none: such a reference cannot be followed to a
// shape ID, so the caller must not copy it blindly. It never panics.
func RenumberSheets(f string, ids map[uint32]uint32) (string, bool, string) {
	if !strings.Contains(f, "!") {
		return f, false, ""
	}
	toks := Lex(f)
	var b strings.Builder
	changed := false
	foreign := ""
	for _, tok := range toks {
		text := tok.Text
		switch {
		case tok.Kind == Ref && strings.Contains(text, "!"):
			prefix, rest, _ := strings.Cut(text, "!")
			if id, ok := sheetPrefixID(prefix); ok {
				if to, hit := ids[id]; hit && to != id {
					text = "Sheet." + strconv.FormatUint(uint64(to), 10) + "!" + rest
					changed = true
				}
				break
			}
			if !ascii.EqualFold(prefix, "ThePage") && !ascii.EqualFold(prefix, "TheDoc") && foreign == "" {
				foreign = prefix + "!"
			}
		case tok.Kind == Invalid && strings.Contains(text, "!") && foreign == "":
			foreign = text
		}
		b.WriteString(text)
	}
	if !changed {
		return f, false, foreign
	}
	return b.String(), true, foreign
}

// MaxSheetRef returns the largest N of f's Sheet.N! reference
// prefixes, the ones RenumberSheets rewrites (text the lexer classifies
// as a string literal is not a reference; N past 32 bits is not a
// shape ID), and whether f has one: the highest shape ID a formula
// names (D11: a new shape's ID is above every ID its page names). It
// never panics.
func MaxSheetRef(f string) (uint32, bool) {
	if !digitBang(f) {
		return 0, false
	}
	var top uint32
	found := false
	// Lex's own step, token by token, without building the token
	// slice: the scan is the one RenumberSheets reads.
	for i := 0; i < len(f); {
		kind, end := next(f, i)
		text := f[i:end]
		i = end
		if kind != Ref {
			continue
		}
		prefix, _, ok := strings.Cut(text, "!")
		if !ok {
			continue
		}
		if id, ok := sheetPrefixID(prefix); ok && (!found || id > top) {
			top, found = id, true
		}
	}
	return top, found
}

// digitBang reports whether f has a "!" right after a digit, which
// every Sheet.N! prefix has: formulas without one (most, and those
// naming only ThePage! or TheDoc!) are not lexed.
func digitBang(f string) bool {
	for i := 1; i < len(f); i++ {
		if f[i] == '!' && ascii.IsDigit(rune(f[i-1])) {
			return true
		}
	}
	return false
}

// sheetPrefixID returns N of a reference prefix Sheet.N (the text
// before "!", "Sheet" in any case, N decimal digits that fit in 32
// bits), and whether prefix has that form.
func sheetPrefixID(prefix string) (uint32, bool) {
	name, num, ok := strings.Cut(prefix, ".")
	if !ok || !ascii.EqualFold(name, "Sheet") || num == "" {
		return 0, false
	}
	for i := 0; i < len(num); i++ {
		if !ascii.IsDigit(rune(num[i])) {
			return 0, false
		}
	}
	u, err := strconv.ParseUint(num, 10, 32)
	if err != nil {
		return 0, false
	}
	return uint32(u), true
}

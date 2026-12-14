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

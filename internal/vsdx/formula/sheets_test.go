package formula

import (
	"strings"
	"testing"
)

// TestRenumberSheets checks the object.duplicate rows: Sheet.N!
// prefixes whose N is mapped follow the map (inside functions, in
// any case of "Sheet", with a section reference after the "!"),
// unmapped ones and string literals stay, ThePage! and TheDoc! are
// not foreign, and a name prefix or a stray "!" is reported foreign.
func TestRenumberSheets(t *testing.T) {
	ids := map[uint32]uint32{5: 12, 7: 13}
	for _, tc := range []struct {
		in, want, foreign string
		changed           bool
	}{
		{"Width*0.5", "Width*0.5", "", false},
		{"Sheet.5!Width*0.25", "Sheet.12!Width*0.25", "", true},
		{"GUARD(Sheet.5!Width*0.25)", "GUARD(Sheet.12!Width*0.25)", "", true},
		{"PAR(PNT(Sheet.7!Connections.X1,Sheet.7!Connections.Y1))", "PAR(PNT(Sheet.13!Connections.X1,Sheet.13!Connections.Y1))", "", true},
		{"_XFTRIGGER(Sheet.9!EventXFMod)", "_XFTRIGGER(Sheet.9!EventXFMod)", "", false},
		{"sheet.5!Height+Sheet.9!Height", "Sheet.12!Height+Sheet.9!Height", "", true},
		{`"Sheet.5!Width"&Sheet.5!Width`, `"Sheet.5!Width"&Sheet.12!Width`, "", true},
		{"ThePage!PageHeight*Sheet.5!Width", "ThePage!PageHeight*Sheet.12!Width", "", true},
		{"TheDoc!User.x", "TheDoc!User.x", "", false},
		{"Rectangle!Width", "Rectangle!Width", "Rectangle!", false},
		{"Rectangle.12!Width+Sheet.5!Width", "Rectangle.12!Width+Sheet.12!Width", "Rectangle.12!", true},
		{"Pages[Page-2]!Width", "Pages[Page-2]!Width", "!", false},
		{"Sheet.99999999999!Width", "Sheet.99999999999!Width", "Sheet.99999999999!", false},
		{"Sheet.5!", "Sheet.12!", "", true},
		{"", "", "", false},
	} {
		got, changed, foreign := RenumberSheets(tc.in, ids)
		if got != tc.want || changed != tc.changed || foreign != tc.foreign {
			t.Errorf("RenumberSheets(%q) = %q, %v, %q; want %q, %v, %q", tc.in, got, changed, foreign, tc.want, tc.changed, tc.foreign)
		}
	}
}

// FuzzRenumberSheets feeds arbitrary formulas to RenumberSheets: it
// never panics; with an empty map, or a map of every ID to itself, it
// returns the input unchanged; and renumbering by a map and back by
// its inverse returns the input whenever the input names none of the
// map's targets (a round trip over disjoint IDs).
func FuzzRenumberSheets(f *testing.F) {
	for _, s := range []string{
		"", "Sheet.5!Width*0.25", "GUARD(Sheet.5!Width)", `"Sheet.5!x"`, "PAR(PNT(Sheet.7!Connections.X1,Sheet.7!Connections.Y1))",
		"ThePage!PageHeight", "Rectangle!Width", "Pages[Page-2]!Width", "Sheet.!", "sheet.07!Width", "\xff!", "Sheet.5!Sheet.7!",
	} {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, s string) {
		if got, changed, _ := RenumberSheets(s, nil); got != s || changed {
			t.Errorf("RenumberSheets(%q, nil) = %q, %v; want the input", s, got, changed)
		}
		if got, changed, _ := RenumberSheets(s, map[uint32]uint32{5: 5, 7: 7}); got != s || changed {
			t.Errorf("identity map: RenumberSheets(%q) = %q, %v; want the input", s, got, changed)
		}
		fwd := map[uint32]uint32{5: 1000005, 7: 1000007}
		back := map[uint32]uint32{1000005: 5, 1000007: 7}
		// Inputs naming a target, spelling "Sheet" in another case or
		// writing N with a leading zero do not come back byte for byte.
		lower := strings.ToLower(s)
		if strings.Contains(s, "1000005") || strings.Contains(s, "1000007") || strings.Contains(lower, "sheet.0") ||
			strings.Count(lower, "sheet.") != strings.Count(s, "Sheet.") {
			return
		}
		mid, _, _ := RenumberSheets(s, fwd)
		if got, _, _ := RenumberSheets(mid, back); got != s {
			t.Errorf("round trip of %q gave %q (via %q)", s, got, mid)
		}
	})
}

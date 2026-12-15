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

// TestMaxSheetRef checks that MaxSheetRef finds the largest N of the
// Sheet.N! references RenumberSheets rewrites, in any case of "Sheet",
// and nothing in a string literal, a name or page prefix, or an N past
// 32 bits.
func TestMaxSheetRef(t *testing.T) {
	for _, tc := range []struct {
		in    string
		want  uint32
		found bool
	}{
		{"Width*0.5", 0, false},
		{"Sheet.5!Width*0.25", 5, true},
		{"PAR(PNT(Sheet.7!Connections.X1,Sheet.12!Connections.Y1))", 12, true},
		{"sheet.30!Height+Sheet.9!Height", 30, true},
		{`"Sheet.50!Width"&Sheet.5!Width`, 5, true},
		{`LEN("Sheet.50!Width")`, 0, false},
		{"ThePage!PageHeight", 0, false},
		{"Rectangle.12!Width", 0, false},
		{"Pages[Page-2]!Sheet.4!Width", 4, true},
		{"Sheet.4294967295!Width", 4294967295, true},
		{"Sheet.4294967296!Width", 0, false},
		{"Sheet.0!Width", 0, true},
		{"", 0, false},
	} {
		got, found := MaxSheetRef(tc.in)
		if got != tc.want || found != tc.found {
			t.Errorf("MaxSheetRef(%q) = %d, %v; want %d, %v", tc.in, got, found, tc.want, tc.found)
		}
	}
}

// FuzzRenumberSheets feeds arbitrary formulas to RenumberSheets: it
// never panics; with an empty map, or a map of every ID to itself, it
// returns the input unchanged; and renumbering by a map and back by
// its inverse returns the input whenever the input names none of the
// map's targets (a round trip over disjoint IDs). MaxSheetRef agrees
// with it: renumbering the largest N it finds changes the formula,
// and no N above it is a reference RenumberSheets would rewrite.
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
		if top, found := MaxSheetRef(s); found {
			if _, changed, _ := RenumberSheets(s, map[uint32]uint32{top: top ^ 1}); !changed {
				t.Errorf("MaxSheetRef(%q) = %d, which RenumberSheets does not rewrite", s, top)
			}
			if top < ^uint32(0) {
				if _, changed, _ := RenumberSheets(s, map[uint32]uint32{top + 1: top}); changed {
					t.Errorf("MaxSheetRef(%q) = %d, but RenumberSheets rewrites %d", s, top, top+1)
				}
			}
		} else if _, changed, _ := RenumberSheets(s, map[uint32]uint32{5: 6, 7: 8, 0: 1}); changed {
			t.Errorf("MaxSheetRef(%q) finds none, but RenumberSheets rewrites one", s)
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

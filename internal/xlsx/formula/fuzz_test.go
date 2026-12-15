package formula

import (
	"errors"
	"strings"
	"testing"
)

var fuzzSeeds = []string{
	"SUM(A1:B2)", "'It''s'!$A$1:B2+Jan:Mar!C3", "[1]Sheet1!A1+[1]!Rate", "Sales[[#This Row],[Qty]]",
	"{1,2;-3,\"x\"}", "_xlfn._xlws.SORT(_xlfn.ANCHORARRAY(A1))", "_xlfn.LET(_xlpm.x,1,_xlpm.x)",
	"A1 B1:C3", "(A1,B1)", "IF(A1,,#N/A)", "Sheet2!#REF!", "\"open", "'a':'b'!A1", "A:A+1:1",
	"A1048576:XFD1048576", "Sheet・1!A1", "1E+5%", "A1#", "@A1", "A:Gone:A!A",
	"'S'!A1+S!B2", "SUM('S':'Mar'!A1)+'Jan:S'!B2", "A:'S':'Mar'!A1",
}

// FuzzLex: the tokens of any input join back to it, with offsets in
// order, and Validate returns nil or a *Refusal without panicking.
func FuzzLex(f *testing.F) {
	for _, s := range fuzzSeeds {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, s string) {
		toks := Lex(s)
		if Join(toks) != s {
			t.Fatalf("Lex(%q) does not join back", s)
		}
		pos := 0
		for _, tk := range toks {
			if tk.Pos != pos || tk.Text == "" {
				t.Fatalf("Lex(%q): token %+v at %d", s, tk, pos)
			}
			pos += len(tk.Text)
		}
		if err := ValidateTokens(toks); err != nil {
			if _, ok := errors.AsType[*Refusal](err); !ok {
				t.Fatalf("Validate(%q) = %v, not a refusal", s, err)
			}
		}
		for _, tk := range toks {
			if tk.Kind == Ref || tk.Kind == Name || tk.Kind == Func {
				SplitQualified(tk.Text)
			}
		}
	})
}

// FuzzShift: Shift, Rename and Translate never panic; an insert that
// succeeds is undone by its inverse up to the canonical form of the
// references it moved (insert(delete(insert(s))) == insert(s)); and, for
// a valid formula, a rename there and back is stable the same way, and a
// rename to a quoted or a bare name lexes into tokens of the same kinds
// (a renamed span end must not join the token before it: A:Gone:A!A to
// A:Q:A!A would read as the columns A:Q).
func FuzzShift(f *testing.F) {
	for i, s := range fuzzSeeds {
		f.Add(s, uint8(i), uint16(i+1), uint8(i%3+1))
	}
	f.Fuzz(func(t *testing.T, s string, kind uint8, at uint16, n uint8) {
		sh := Sheets{Own: "S", Order: []string{"Jan", "S", "Mar"}}
		e := Edit{Sheet: "S", Kind: EditKind(kind % 4), At: int(at), Count: int(n)}
		got, err := Shift(s, sh, e)
		if err != nil {
			if _, ok := errors.AsType[*Refusal](err); !ok {
				t.Fatalf("Shift error %v is not a refusal", err)
			}
		}
		if err == nil && e.insert() {
			back, err := Shift(got, sh, e.Inverse())
			if err != nil {
				t.Fatalf("Shift(%q) inverse refused: %v", got, err)
			}
			again, err := Shift(back, sh, e)
			if err != nil || again != got {
				t.Fatalf("insert/delete/insert of %q: %q then %q then %q, %v", s, got, back, again, err)
			}
		}
		r1 := Rename(s, "S", "My Sheet")
		r2 := Rename(r1, "My Sheet", "S")
		// Stable for formulas that validate: in a malformed one a renamed
		// prefix may run into the token before it ("0'S'!A" to "0S!A").
		if Validate(s) == nil && Rename(r2, "S", "My Sheet") != r1 {
			t.Fatalf("rename of %q is not stable", s)
		}
		// Sequencing law (hunt4 finding 9): to a name that needs no
		// quotes and back restores the bytes, for a formula that spells
		// the sheet as it is named (no s or ſ, which fold to S) and does not name
		// the intermediate sheet. Names no sheet can have (holding ":",
		// as in 'S:'!A and 'S::0'!A), bare names that need quotes
		// ('S':0!A) and spans after ":", whose quotes may be the
		// context's (A:'Feb':'Mar'!A1), are written afresh
		// (sheetNamesPlain).
		if Validate(s) == nil && !strings.ContainsAny(s, "sſ") && !strings.Contains(strings.ToUpper(s), "TQ") && sheetNamesPlain(s) {
			if there := Rename(s, "S", "Tq"); Rename(there, "Tq", "S") != s {
				t.Fatalf("rename of %q to Tq and back: %q then %q", s, there, Rename(there, "Tq", "S"))
			}
			// Through a name that needs quotes the bytes may change, but
			// only in spelling (sheet.rename then keeps the input's).
			if !SameReferences(s, r2, false) {
				t.Fatalf("rename of %q to My Sheet and back: %q names other references", s, r2)
			}
		}
		if SameReferences(s, r1, true) != SameReferences(r1, s, true) {
			t.Fatalf("SameReferences(%q, %q) is not symmetric", s, r1)
		}
		if Validate(s) == nil {
			for _, rn := range [][2]string{{"S", "My Sheet"}, {"Gone", "Q"}} {
				r, a := Rename(s, rn[0], rn[1]), Lex(s)
				b := Lex(r)
				same := len(a) == len(b)
				for i := 0; same && i < len(a); i++ {
					same = a[i].Kind == b[i].Kind
				}
				if !same {
					t.Fatalf("Rename(%q, %s, %s) = %q lexes into other tokens", s, rn[0], rn[1], r)
				}
			}
		}
		if _, err := Translate(s, Cell{Row: 1, Col: 1}, Cell{Row: int(at)%MaxRows + 1, Col: int(n)%MaxCols + 1}); err != nil {
			if _, ok := errors.AsType[*Refusal](err); !ok {
				t.Fatalf("Translate error %v is not a refusal", err)
			}
		}
	})
}

// sheetNamesPlain reports whether every sheet name src writes is one a
// sheet may have (no ":"), every name written without quotes is one
// NeedsQuote lets go bare, and no 3-D span follows a ":" token.
func sheetNamesPlain(src string) bool {
	toks := Lex(src)
	for i, t := range toks {
		if t.Kind != Ref && t.Kind != Name && t.Kind != Func {
			continue
		}
		pre, _, ok := SplitQualified(t.Text)
		if !ok || !pre.HasSheet() {
			continue
		}
		if pre.ThreeD() && i > 0 && toks[i-1].Text == ":" {
			return false
		}
		if strings.Contains(pre.First+pre.Last, ":") || strings.HasSuffix(pre.Text, ":'!") {
			return false
		}
		if a, b, apart := splitApart(pre); apart {
			if a[0] != '\'' && NeedsQuote(pre.First) || b[0] != '\'' && NeedsQuote(pre.Last) {
				return false
			}
		} else if !pre.Quoted && (NeedsQuote(pre.First) || pre.Last != "" && NeedsQuote(pre.Last)) {
			return false
		}
	}
	return true
}

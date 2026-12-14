package formula

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
)

// Drop is what DropSheet found in one formula.
type Drop struct {
	// Text is the formula after the delete (src itself when unchanged).
	Text string
	// RefError says a reference became #REF!.
	RefError bool
	// Depends says the formula read the deleted sheet: a reference to it
	// became #REF!, or a 3-D span lost it (its text may stay the same,
	// but its value changes).
	Depends bool
}

// DropSheet rewrites src for deleting sheet name (ignoring case) from a
// workbook whose sheets, in tab order before the delete, are order.
// tables are the names of the tables on the deleted sheet. Every other
// byte is copied verbatim.
//
// The rules (Excel-authored corpus files store a whole reference to a
// missing sheet as a bare #REF!, as in OFFSET(#REF!,,,#REF!); the 3-D
// rule is Excel's documented one; neither is verified in Excel yet):
//   - A reference or a sheet-qualified name on the deleted sheet
//     (Gone!A1, 'Gone'!$A:$B, Gone!Rate, Gone!#REF!) becomes #REF!,
//     prefix and all.
//   - A structured reference to one of its tables (T[Qty], T[#All]) and
//     a table named bare (T) become #REF!.
//   - A 3-D span with the deleted sheet at one end narrows to the next
//     sheet inward (Jan:Mar!A1 without Jan is Feb:Mar!A1; a span left
//     with one sheet is written as that sheet, Feb!A1); a span that is
//     only the deleted sheet becomes #REF!; one with the deleted sheet
//     inside keeps its text (Depends is set: its value changes).
//   - References into another workbook ("[1]Gone!A1") and text in string
//     literals are never changed.
//
// The error is a *Refusal: a function name qualified by the deleted
// sheet (a macro sheet's function), a 3-D span with the deleted sheet
// at one end and an end that is not in order, and a valid formula that
// the rewrite would leave invalid (a reference to the sheet that is an
// operand of the intersection operator: A1 Gone!B1).
func DropSheet(src string, order []string, name string, tables []string) (Drop, error) {
	d := Drop{Text: src}
	// Every sheet reference has "!" (a 3-D span can hold the deleted
	// sheet without naming it); a table reference names its table.
	if !strings.Contains(src, "!") && !mentionsAny(casefold.Simple(src), tables) {
		return d, nil
	}
	toks := Lex(src)
	var b strings.Builder
	changed := false
	for i, t := range toks {
		out := t.Text
		switch t.Kind {
		case Ref, Name, Func:
			s, err := dropToken(t, order, name, tables, i > 0 && toks[i-1].Text == ":", &d)
			if err != nil {
				return Drop{}, err
			}
			out = s
		case StructRef:
			if table, _, ok := strings.Cut(t.Text, "["); ok && table != "" && hasFold(tables, table) {
				out, d.RefError, d.Depends = "#REF!", true, true
			}
		}
		if out != t.Text && !changed {
			changed = true
			b.Grow(len(src))
			for _, p := range toks[:i] {
				b.WriteString(p.Text)
			}
		}
		if changed {
			b.WriteString(out)
		}
	}
	if changed {
		d.Text = b.String()
		// A bare #REF! is not an operand of the intersection operator
		// (a space) for Validate; a rewrite that would leave a valid
		// formula invalid refuses rather than write it.
		if Validate(d.Text) != nil && Validate(src) == nil {
			return Drop{}, refuse(0, "the formula %q would not be valid with its references to sheet %q as #REF!", src, name)
		}
	}
	return d, nil
}

// dropToken returns the text of a Ref, Name or Func token after deleting
// sheet name, recording in d what changed. afterColon is as for
// renameToken.
func dropToken(t Token, order []string, name string, tables []string, afterColon bool, d *Drop) (string, error) {
	pre, rest, ok := SplitQualified(t.Text)
	if !ok || pre.HasBook {
		return t.Text, nil
	}
	if !pre.HasSheet() {
		// A table named bare is a whole-table reference.
		if t.Kind == Name && hasFold(tables, t.Text) {
			d.RefError, d.Depends = true, true
			return "#REF!", nil
		}
		return t.Text, nil
	}
	first, last := pre.First, pre.Last
	firstHit := strings.EqualFold(first, name)
	lastHit := last != "" && strings.EqualFold(last, name)
	if !pre.ThreeD() || firstHit && lastHit {
		if !firstHit {
			return t.Text, nil
		}
		if t.Kind == Func {
			return "", refuse(t.Pos, "function %q is qualified by the deleted sheet %q", t.Text, name)
		}
		d.RefError, d.Depends = true, true
		return "#REF!", nil
	}
	sh := Sheets{Order: order}
	lo, hi, at := sh.index(first), sh.index(last), sh.index(name)
	if !firstHit && !lastHit {
		if lo >= 0 && hi >= 0 && at >= min(lo, hi) && at <= max(lo, hi) {
			d.Depends = true
		}
		return t.Text, nil
	}
	if lo < 0 || hi < 0 {
		return "", refuse(t.Pos, "3-D reference %q names a sheet not in the workbook", t.Text)
	}
	// Move the deleted end one sheet toward the other end.
	step := 1
	if lo > hi {
		step = -1
	}
	if firstHit {
		first = order[lo+step]
	} else {
		last = order[hi-step]
	}
	d.Depends = true
	if strings.EqualFold(first, last) {
		last = ""
	}
	p := SheetPrefix(first, last)
	if afterColon && last != "" && p[0] == '\'' {
		p = quotedApart(first, last)
	}
	return p + rest, nil
}

// hasFold reports whether list holds s ignoring case.
func hasFold(list []string, s string) bool {
	return Sheets{Order: list}.index(s) >= 0
}

// mentionsAny reports whether folded (a casefold.Simple text) holds any
// of names, ignoring case: the byte prefilter for table names.
func mentionsAny(folded string, names []string) bool {
	for _, n := range names {
		if strings.Contains(folded, casefold.Simple(n)) {
			return true
		}
	}
	return false
}

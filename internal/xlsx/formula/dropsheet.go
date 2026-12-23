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

// Tabs are a workbook's sheets in tab order, for DropSheet.
type Tabs struct {
	// Order is their names.
	Order []string
	// NoCells says, at each place of Order, that the sheet has no cells
	// (a chartsheet); nil when every sheet has them.
	NoCells []bool
}

// noCells reports whether the sheet at place i has no cells.
func (t Tabs) noCells(i int) bool {
	return i < len(t.NoCells) && t.NoCells[i]
}

// left reports whether a sheet with cells is left at the places from lo
// to hi without the one at gone; also when gone had none, so that the
// span loses nothing.
func (t Tabs) left(lo, hi, gone int) bool {
	if t.noCells(gone) {
		return true
	}
	for i := lo; i <= hi; i++ {
		if i != gone && !t.noCells(i) {
			return true
		}
	}
	return false
}

// inward returns the place of the first sheet with cells after from on
// the way to to, both ends of a 3-D span; false when none is left.
func (t Tabs) inward(from, to int) (int, bool) {
	step := 1
	if from > to {
		step = -1
	}
	for i := from; i != to; {
		i += step
		if !t.noCells(i) {
			return i, true
		}
	}
	return 0, false
}

// DropSheet rewrites src for deleting sheet name (ignoring case) from a
// workbook whose sheets, in tab order before the delete, are tabs.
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
//     sheet inward that has cells (Jan:Mar!A1 without Jan is
//     Feb:Mar!A1; a span left with one sheet is written as that sheet,
//     Feb!A1); a span that is only the deleted sheet, or holds no other
//     sheet with cells, becomes #REF!; one with the deleted sheet
//     inside keeps its text (Depends is set: its value changes).
//   - References into another workbook ("[1]Gone!A1") and text in string
//     literals are never changed.
//
// The error is a *Refusal: a function name qualified by the deleted
// sheet (a macro sheet's function), a 3-D span with the deleted sheet
// at one end and an end that is not in order, a valid formula that the
// rewrite would leave invalid (a reference to the sheet that is an
// operand of the intersection operator: A1 Gone!B1), and a rewrite whose
// text would lex into other tokens however it is written, so that it
// reads as another formula (Jan:Gone:Feb!A1 is the name Jan, the range operator and the span
// Gone:Feb!A1; without Gone it would be Jan:Feb!A1, which reads as the
// span Jan:Feb, as ECMA-376 Part 1 §18.17.2 lets a sheet prefix name
// two sheets joined by ":" and Lex reads the longest prefix).
func DropSheet(src string, tabs Tabs, name string, tables []string) (Drop, error) {
	d := Drop{Text: src}
	// Every sheet reference has "!" (a 3-D span can hold the deleted
	// sheet without naming it); a table reference names its table.
	if !strings.Contains(src, "!") && !mentionsAny(casefold.Simple(src), tables) {
		return d, nil
	}
	toks := Lex(src)
	var text string
	changed, same := false, true
	// The plain form first; when it would read differently, 3-D spans
	// after ":" quoted apart; when that still would, refuse.
	for _, apart := range []bool{false, true} {
		d = Drop{Text: src}
		var err error
		text, changed, same = rewrite(toks, func(i int, t Token) string {
			if err != nil {
				return t.Text
			}
			switch t.Kind {
			case Ref, Name, Func:
				var s string
				s, err = dropToken(t, tabs, name, tables, i > 0 && toks[i-1].Text == ":", apart, &d)
				if err != nil {
					return t.Text
				}
				return s
			case StructRef:
				if table, _, ok := strings.Cut(t.Text, "["); ok && table != "" && hasFold(tables, table) {
					d.RefError, d.Depends = true, true
					return "#REF!"
				}
			}
			return t.Text
		})
		if err != nil {
			return Drop{}, err
		}
		if same {
			break
		}
	}
	if !changed {
		return d, nil
	}
	if !same {
		return Drop{}, refuse(0, "the formula %q would read differently with its references to sheet %q rewritten (%q)", src, name, text)
	}
	d.Text = text
	// A bare #REF! is not an operand of the intersection operator (a
	// space) for Validate; a rewrite that would leave a valid formula
	// invalid refuses rather than write it.
	if Validate(d.Text) != nil && Validate(src) == nil {
		return Drop{}, refuse(0, "the formula %q would not be valid with its references to sheet %q as #REF!", src, name)
	}
	return d, nil
}

// dropToken returns the text of a Ref, Name or Func token after deleting
// sheet name, recording in d what changed. afterColon and apart are as
// for spanPrefix.
func dropToken(t Token, tabs Tabs, name string, tables []string, afterColon, apart bool, d *Drop) (string, error) {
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
		return refErrorFor(t, name, d)
	}
	sh := Sheets{Order: tabs.Order}
	lo, hi, at := sh.index(first), sh.index(last), sh.index(name)
	if !firstHit && !lastHit {
		if lo >= 0 && hi >= 0 && at >= min(lo, hi) && at <= max(lo, hi) {
			if !tabs.left(min(lo, hi), max(lo, hi), at) {
				return refErrorFor(t, name, d)
			}
			d.Depends = true
		}
		return t.Text, nil
	}
	if lo < 0 || hi < 0 {
		return "", refuse(t.Pos, "3-D reference %q names a sheet not in the workbook", t.Text)
	}
	// Move the deleted end toward the other end, to a sheet with cells.
	from, to := lo, hi
	if lastHit {
		from, to = hi, lo
	}
	next, ok := tabs.inward(from, to)
	if !ok {
		return refErrorFor(t, name, d)
	}
	if firstHit {
		first = tabs.Order[next]
	} else {
		last = tabs.Order[next]
	}
	d.Depends = true
	if strings.EqualFold(first, last) {
		last = ""
	}
	return spanPrefix(first, last, afterColon, apart) + rest, nil
}

// refErrorFor returns the text of t, all of whose sheets go with sheet
// name: #REF!, recorded in d, and a refusal for a function name.
func refErrorFor(t Token, name string, d *Drop) (string, error) {
	if t.Kind == Func {
		return "", refuse(t.Pos, "function %q is qualified by the deleted sheet %q", t.Text, name)
	}
	d.RefError, d.Depends = true, true
	return "#REF!", nil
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

package formula

import (
	"strings"
)

// EditKind is the kind of a structural edit of one sheet.
type EditKind uint8

// The structural edits.
const (
	InsertRows EditKind = iota
	DeleteRows
	InsertCols
	DeleteCols
)

// Edit is a structural edit: Count rows or columns inserted before, or
// deleted from, index At (1-based) of Sheet.
type Edit struct {
	Sheet string
	Kind  EditKind
	At    int
	Count int
}

// Inverse is the edit that undoes e: an insert's inverse deletes what it
// inserted, and a delete's inverse inserts as many again.
func (e Edit) Inverse() Edit {
	switch e.Kind {
	case InsertRows:
		e.Kind = DeleteRows
	case DeleteRows:
		e.Kind = InsertRows
	case InsertCols:
		e.Kind = DeleteCols
	default:
		e.Kind = InsertCols
	}
	return e
}

// rows reports whether the edit inserts or deletes rows.
func (e Edit) rows() bool { return e.Kind == InsertRows || e.Kind == DeleteRows }

// insert reports whether the edit inserts rows or columns.
func (e Edit) insert() bool { return e.Kind == InsertRows || e.Kind == InsertCols }

// limit returns MaxRows for a row edit and MaxCols for a column edit.
func (e Edit) limit() int {
	if e.rows() {
		return MaxRows
	}
	return MaxCols
}

// check returns a *Refusal when the edit is outside the sheet or names no sheet.
func (e Edit) check() error {
	lim := e.limit()
	if e.At < 1 || e.At > lim || e.Count < 1 || e.Count > lim {
		return refuse(0, "edit outside the sheet: at %d, count %d", e.At, e.Count)
	}
	if !e.insert() && e.At+e.Count-1 > lim {
		return refuse(0, "edit outside the sheet: deletes past index %d", lim)
	}
	if e.Sheet == "" {
		return refuse(0, "edit names no sheet")
	}
	return nil
}

// Sheets is where a formula lives: Own is its sheet ("" for a
// workbook-level defined name, where an unqualified reference has no
// sheet), and Order is the workbook's sheets in tab order, which says
// which sheets a 3-D span covers.
type Sheets struct {
	Own   string
	Order []string
}

// index returns the position of name in the sheet order, or -1 when absent.
func (s Sheets) index(name string) int {
	for i, n := range s.Order {
		if strings.EqualFold(n, name) {
			return i
		}
	}
	return -1
}

// Shift rewrites the references in src that a row or column insert or
// delete on e.Sheet moves, and copies every other byte verbatim; a
// reference left in place keeps its text. Sheet names match ignoring
// case. src should lex cleanly (Validate); Invalid tokens are copied.
//
// Rules (assumptions for excel-smoke to check; docs/design.md, xlsx,
// Formulas):
//   - Insert: a coordinate at or after At moves by Count; an area's ends
//     move independently, so an area spanning At grows.
//   - Delete: a reference wholly inside the deleted rows or columns
//     becomes #REF! (after its prefix, so Sheet2!A1 becomes Sheet2!#REF!);
//     an area that overlaps them partly is clipped to what remains.
//   - Absolute and relative coordinates move alike.
//   - Whole columns do not change on a row edit, nor whole rows on a
//     column edit.
//   - An area whose far end is the last row (column) keeps it there: it
//     reads "to the end of the sheet".
//   - A coordinate on e.Sheet that would pass row 1,048,576 or column
//     XFD refuses.
//   - References into another workbook ("[1]Sheet1!A1") are never
//     changed, nor is one whose sheet is gone ("#REF!A1").
//   - A shift whose output would lex into other tokens than the ones
//     written refuses: in the malformed "#N/D1" ("#", N, "/", D1; no
//     error constant of ECMA-376 Part 1 §18.17.2), D1 moved to AL1
//     would read as the constant #N/A and the name L1.
//   - A 3-D reference whose span holds e.Sheet refuses when the edit
//     would move it; so does an unqualified reference when the formula
//     has no own sheet, and a span whose ends are not in Order.
//
// The error is a *Refusal.
func Shift(src string, sh Sheets, e Edit) (string, error) {
	if err := e.check(); err != nil {
		return "", err
	}
	toks := Lex(src)
	var err error
	text, changed, same := rewrite(toks, func(i int, t Token) string {
		if err != nil || t.Kind != Ref || afterRefError(toks, i) {
			return t.Text
		}
		var s string
		if s, err = shiftToken(t, sh, e); err != nil {
			return t.Text
		}
		return s
	})
	if err != nil {
		return "", err
	}
	if !changed {
		return src, nil
	}
	if !same {
		return "", refuse(0, "shifted formula %q would read as another formula", text)
	}
	return text, nil
}

// afterRefError reports whether token i stands right after #REF!, which
// took the place of its sheet ("#REF!$A$1:$B$2", as Excel writes a name
// of a deleted sheet): it names no cell of any sheet.
func afterRefError(toks []Token, i int) bool {
	return i > 0 && toks[i-1].Kind == Error && strings.EqualFold(toks[i-1].Text, "#REF!")
}

// shiftToken returns the text of a Ref token after the edit.
func shiftToken(t Token, sh Sheets, e Edit) (string, error) {
	pre, body, ok := SplitQualified(t.Text)
	if !ok {
		return t.Text, nil
	}
	r, isErr, ok := ParseRefBody(body)
	if !ok || isErr || pre.HasBook {
		return t.Text, nil
	}
	nr, gone, past := shiftRange(r, e)
	if past == nil && !gone && nr == r {
		return t.Text, nil
	}
	// The reference would change: is it on the edited sheet?
	switch {
	case pre.ThreeD():
		lo, hi := sh.index(pre.First), sh.index(pre.Last)
		at := sh.index(e.Sheet)
		if lo < 0 || hi < 0 {
			return "", refuse(t.Pos, "3-D reference %q names a sheet not in the workbook", t.Text)
		}
		if lo > hi {
			lo, hi = hi, lo
		}
		if at >= lo && at <= hi {
			return "", refuse(t.Pos, "3-D reference %q spans sheet %q", t.Text, e.Sheet)
		}
		return t.Text, nil
	case pre.HasSheet():
		if !strings.EqualFold(pre.First, e.Sheet) {
			return t.Text, nil
		}
	default:
		if sh.Own == "" {
			return "", refuse(t.Pos, "reference %q has no sheet and the formula has none", t.Text)
		}
		if !strings.EqualFold(sh.Own, e.Sheet) {
			return t.Text, nil
		}
	}
	if past != nil {
		past.Pos = t.Pos
		return "", past
	}
	if gone {
		return pre.Text + "#REF!", nil
	}
	return pre.Text + nr.String(), nil
}

// shiftRange applies the edit to one range on the edited sheet. gone
// means the range was wholly deleted.
func shiftRange(r Range, e Edit) (Range, bool, *Refusal) {
	if e.rows() && r.Kind == Cols || !e.rows() && r.Kind == Rows {
		return r, false, nil
	}
	lim := e.limit()
	get := func(c Cell) int {
		if e.rows() {
			return c.Row
		}
		return c.Col
	}
	set := func(c *Cell, v int) {
		if e.rows() {
			c.Row = v
		} else {
			c.Col = v
		}
	}
	a, b := get(r.From), get(r.To)
	fromIsLo := a <= b
	lo, hi := min(a, b), max(a, b)
	single := r.Kind == Cells && r.Single
	var nlo, nhi int
	if e.insert() {
		move := func(v int) int {
			if v >= e.At {
				return v + e.Count
			}
			return v
		}
		nlo, nhi = move(lo), move(hi)
		if !single && hi == lim {
			nhi = lim
		}
		if nlo > lim || nhi > lim {
			return r, false, refuse(0, "the edit moves a reference past %s", limitName(e))
		}
	} else {
		first, last := e.At, e.At+e.Count-1
		if lo >= first && hi <= last {
			return r, true, nil
		}
		switch {
		case lo < first:
			nlo = lo
		case lo <= last:
			nlo = first
		default:
			nlo = lo - e.Count
		}
		switch {
		case !single && hi == lim:
			nhi = lim
		case hi > last:
			nhi = hi - e.Count
		case hi >= first:
			nhi = first - 1
		default:
			nhi = hi
		}
	}
	if single {
		set(&r.From, nlo)
		set(&r.To, nlo)
		return r, false, nil
	}
	if fromIsLo {
		set(&r.From, nlo)
		set(&r.To, nhi)
	} else {
		set(&r.From, nhi)
		set(&r.To, nlo)
	}
	return r, false, nil
}

// limitName returns "row 1,048,576" for row edits and "column XFD" otherwise.
func limitName(e Edit) string {
	if e.rows() {
		return "row 1,048,576"
	}
	return "column XFD"
}

// Rename rewrites every sheet prefix in src that names old (ignoring
// case), the ends of 3-D spans included, to name, quoting it when it
// needs quotes (NeedsQuote: R10's re-quoting of names that look like
// references) and dropping quotes only the old name needed; quotes no
// name of the prefix needed are kept ('Sheet1'! stays quoted), and a
// span written with its ends quoted apart stays so. References into
// other workbooks, unqualified references and every other byte are
// unchanged. Text in string literals (INDIRECT("Old!A1")) is not a
// reference and is not changed.
func Rename(src, old, name string) string {
	toks := Lex(src)
	// The plain form first; when it would read differently (a span's
	// first end joining the token before it), 3-D spans after ":" quoted
	// apart.
	var text string
	changed := false
	for _, apart := range []bool{false, true} {
		var same bool
		text, changed, same = rewrite(toks, func(i int, t Token) string {
			if t.Kind == Ref || t.Kind == Name || t.Kind == Func {
				return renameToken(t.Text, old, name, i > 0 && toks[i-1].Text == ":", apart)
			}
			return t.Text
		})
		if same {
			break
		}
	}
	if !changed {
		return src
	}
	return text
}

// renameToken renames the sheet prefix in text to name when it names old
// ignoring case. afterColon and apart are as for spanPrefix.
func renameToken(text, old, name string, afterColon, apart bool) string {
	pre, rest, ok := SplitQualified(text)
	if !ok || !pre.HasSheet() || pre.HasBook {
		return text
	}
	first, last := pre.First, pre.Last
	hitFirst := strings.EqualFold(first, old)
	hitLast := last != "" && strings.EqualFold(last, old)
	if !hitFirst && !hitLast {
		return text
	}
	if hitFirst {
		first = name
	}
	if hitLast {
		last = name
	}
	if !afterColon {
		// After ":" a span's quotes may be the context's, not a choice
		// (A:'Jan':'Mar'! keeps A:Jan from reading as columns): there
		// the prefix is written afresh.
		if wa, wb, ok := splitApart(pre); ok {
			a, b := renamedEnd(wa, pre.First, first, hitFirst, apart), renamedEnd(wb, pre.Last, last, hitLast, apart)
			if a[0] != '\'' && b[0] != '\'' {
				// Both ends bare would make it a bare span (Jan:Mar!),
				// which a later rename writes as one quoted span: the
				// quotes stay, so that the form does.
				a, b = renamedEnd(wa, pre.First, first, hitFirst, true), renamedEnd(wb, pre.Last, last, hitLast, true)
			}
			if (a[0] == '\'' || !NeedsQuote(first)) && (b[0] == '\'' || !NeedsQuote(last)) {
				return a + ":" + b + "!" + rest
			}
		}
	}
	p := SheetPrefix(first, last)
	if p[0] != '\'' && !NeedsQuote(first) && (last == "" || !NeedsQuote(last)) && quotedByChoice(pre) && (!afterColon || last == "") {
		p = quotedPrefix(first, last)
	}
	if afterColon && last != "" && (apart || p[0] == '\'') {
		p = quotedApart(first, last)
	}
	return p + rest
}

// quotedByChoice reports whether prefix pre was written in quotes that
// none of its sheet names needs ('Sheet1'!): a rename keeps them, so
// that renaming there and back restores the text whenever the
// intermediate name needs no quotes either. Quotes a name needed are
// not kept for a new name that needs none.
func quotedByChoice(pre Prefix) bool {
	return pre.Quoted && !NeedsQuote(pre.First) && (pre.Last == "" || !NeedsQuote(pre.Last))
}

// splitApart returns the two ends of a 3-D span prefix written with its
// ends quoted apart ('Jan':'Mar'!, or one end bare: Jan:'My Sheet'!),
// each as written; ok is false for any other prefix ('Jan:Mar'!,
// Jan:Mar!, a single sheet).
func splitApart(pre Prefix) (first, last string, ok bool) {
	if !pre.ThreeD() || !pre.Quoted || pre.HasBook {
		return "", "", false
	}
	body := strings.TrimSuffix(pre.Text, "!")
	e := sheetPart(body, 0, new(nameEnds))
	if e <= 0 || e >= len(body) || body[e] != ':' {
		return "", "", false
	}
	return body[:e], body[e+1:], true
}

// renamedEnd returns one end of a span written apart after a rename:
// written as it was when it was not renamed (renamed false), else name,
// quoted when it needs quotes or when the end was quoted though its old
// name (was) needed none, or when keep asks to keep the quotes it had
// (Rename's second pass, when a bare end ran into the other: 'S':A!
// renamed back to S:A! would read as the columns S:A). renameToken
// writes the span afresh instead when an end left bare needs quotes
// ('S':0! renamed).
func renamedEnd(written, was, name string, renamed, keep bool) string {
	if !renamed {
		return written
	}
	if NeedsQuote(name) || written[0] == '\'' && (keep || !NeedsQuote(was)) {
		return "'" + strings.ReplaceAll(name, "'", "''") + "'"
	}
	return name
}

// quotedPrefix writes the prefix for sheet first or the span first:last
// quoted as one ('Jan:Mar'!), "!" included, for names that hold no ":".
func quotedPrefix(first, last string) string {
	p := "'" + strings.ReplaceAll(first, "'", "''")
	if last != "" {
		p += ":" + strings.ReplaceAll(last, "'", "''")
	}
	return p + "'!"
}

package text

import (
	"fmt"
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// Equations (a14:m, PowerPoint's Office Math in a paragraph) are shown
// as placeholders that carry their address, <opaque
// data-ref="slide3/s17/equation:2" data-kind="equation"></opaque>
// (docs/contract.md, section 7): HTML does not show their content. Sent
// back, a placeholder keeps the equation's bytes exactly, wherever in the
// same html it stands; one left out must be listed in delete, which
// removes it.
//
// Fields (a:fld: a slide number, a date) are placeholders in the same way,
// <opaque data-ref="slide3/s17/field:1" data-kind="field"
// data-text="3"></opaque>, numbered apart from the equations: their text is
// PowerPoint's to write. Unlike an equation a field has run formatting,
// which the HTML shows around it and can change.

// Mark names a placeholder of a text body: an equation, or with Field a
// field, by its number among those of its kind in document order, from 1.
type Mark struct {
	Field bool
	N     int
}

// kind returns what m names, as its data-kind.
func (m Mark) kind() string {
	if m.Field {
		return "field"
	}
	return "equation"
}

// one returns m's kind with its article, for a message.
func (m Mark) one() string {
	if m.Field {
		return "a field"
	}
	return "an equation"
}

// Address returns the address of m in the text at the address at:
// at/equation:n, or equation:n when at is "".
func (m Mark) Address(at string) string {
	ref := m.kind() + ":" + strconv.Itoa(m.N)
	if at != "" {
		ref = at + "/" + ref
	}
	return ref
}

// isFieldRef reports whether ref is a field's address, by its last part.
func isFieldRef(ref string) bool {
	return strings.HasPrefix(ref[strings.LastIndexByte(ref, '/')+1:], "field:")
}

// counts says how many placeholders of each kind a text has.
type counts struct{ eqs, flds int }

// anyNumber allows every number the grammar does, for a text whose
// placeholders are not at hand.
var anyNumber = counts{math.MaxInt, math.MaxInt}

// of returns the count of m's kind.
func (c counts) of(m Mark) int {
	if m.Field {
		return c.flds
	}
	return c.eqs
}

// RefError is a placeholder's data-ref, or an entry of the delete list,
// that names no equation or field of the text being replaced, or names
// one twice.
type RefError struct {
	// Ref is the address as given.
	Ref string
	// Delete is the index of the entry in the delete list, -1 for a
	// data-ref in the html.
	Delete int
	// Reason says what is wrong.
	Reason string
}

// Error says which address names nothing, and why.
func (e *RefError) Error() string {
	where := "data-ref"
	if e.Delete >= 0 {
		where = "delete[" + strconv.Itoa(e.Delete) + "]"
	}
	return fmt.Sprintf("%s %q: %s", where, e.Ref, e.Reason)
}

// MissingError is an html that leaves out equations or fields of the text it
// replaces without listing them in delete: leaving something out is
// refused, not a deletion.
type MissingError struct {
	// Refs are the addresses left out, in document order.
	Refs []string
}

// Error lists the equations and fields left out.
func (e *MissingError) Error() string {
	what := "it"
	switch n := countFieldRefs(e.Refs); n {
	case 0:
		what = "the equation"
	case len(e.Refs):
		what = "the field"
	}
	return fmt.Sprintf("the html leaves out %s; send each placeholder back as read shows it, or list it in delete to remove %s", strings.Join(e.Refs, ", "), what)
}

// countFieldRefs returns how many of refs are fields' addresses.
func countFieldRefs(refs []string) int {
	n := 0
	for _, ref := range refs {
		if isFieldRef(ref) {
			n++
		}
	}
	return n
}

// objChar stands for a placeholder in a paragraph's plain text, as in
// docx's selectable text (docs/contract.md, section 6).
const objChar = '\uFFFC'

// markIn returns the placeholder ref names under the address at, in a text
// with n of them, or false.
func markIn(ref, at string, n counts) (Mark, bool) {
	rest := ref
	if at != "" {
		var ok bool
		if rest, ok = strings.CutPrefix(ref, at+"/"); !ok {
			return Mark{}, false
		}
	}
	m := Mark{Field: isFieldRef(rest)}
	s, ok := strings.CutPrefix(rest, m.kind()+":")
	if !ok || s == "" || s[0] == '0' {
		return Mark{}, false
	}
	k, err := strconv.Atoi(s)
	if err != nil || k < 1 || k > n.of(m) {
		return Mark{}, false
	}
	m.N = k
	return m, true
}

// ParseAt is Parse for the html read shows of the text at the address
// at (the inverse of RenderAt): a placeholder whose data-ref is
// at/equation:n is read as equation n (Run.Eq), at/field:n as field n
// (Run.Fld), so the body shows the same as ReadBody of that text. A
// data-ref under another address keeps it (Run.Ref), as Parse reads it.
func ParseAt(h, at string) (Body, error) {
	b, err := Parse(h)
	if err != nil {
		return Body{}, err
	}
	for pi := range b.Paras {
		runs := b.Paras[pi].Runs
		for ri := range runs {
			// The body is not known here, so any n the grammar allows.
			if m, ok := markIn(runs[ri].Ref, at, anyNumber); ok {
				runs[ri] = runs[ri].resolved(m)
			}
		}
	}
	return b, nil
}

// resolve numbers the placeholders of want (Run.Ref) as the equations and
// fields they name among the n of the text at the address at, and checks
// that each of the n is sent back exactly once or listed in del, never
// both. It returns those del lists.
//
// ats are the names of the text: its address as read shows it first,
// then any other name the plan gives it (an alias, $d, for an object
// the plan made), each taking the same equation:n and field:n suffixes.
func resolve(want *Body, ats []string, n counts, del []string) (map[Mark]bool, error) {
	at := ats[0]
	number := func(ref string) (Mark, bool) { return markUnder(ref, ats, n) }
	sent := map[Mark]bool{}
	for pi := range want.Paras {
		runs := want.Paras[pi].Runs
		for ri := range runs {
			r := &runs[ri]
			if r.Ref == "" {
				continue
			}
			k, ok := number(r.Ref)
			switch {
			case !ok:
				return nil, &RefError{Ref: r.Ref, Delete: -1, Reason: noneSuch(r.Ref, at, n)}
			case sent[k]:
				return nil, &RefError{Ref: r.Ref, Delete: -1, Reason: "sent back twice; " + k.one() + " stands in one place"}
			}
			sent[k] = true
			*r = r.resolved(k)
		}
	}
	var gone map[Mark]bool
	for j, ref := range del {
		k, ok := number(ref)
		switch {
		case !ok:
			return nil, &RefError{Ref: ref, Delete: j, Reason: noneSuch(ref, at, n)}
		case sent[k]:
			return nil, &RefError{Ref: ref, Delete: j, Reason: "the html sends it back"}
		case gone[k]:
			return nil, &RefError{Ref: ref, Delete: j, Reason: "listed twice"}
		}
		if gone == nil {
			gone = map[Mark]bool{}
		}
		gone[k] = true
	}
	var missing []string
	for m := range n.all {
		if !sent[m] && !gone[m] {
			missing = append(missing, m.Address(at))
		}
	}
	if missing != nil {
		return nil, &MissingError{Refs: missing}
	}
	return gone, nil
}

// all yields every placeholder the counts allow, the equations first.
func (c counts) all(yield func(Mark) bool) {
	for k := 1; k <= c.eqs; k++ {
		if !yield(Mark{N: k}) {
			return
		}
	}
	for k := 1; k <= c.flds; k++ {
		if !yield(Mark{Field: true, N: k}) {
			return
		}
	}
}

// heldList holds the placeholders of a text body, each kind in document
// order: eqs[k-1] is equation k, flds[k-1] field k.
type heldList struct{ eqs, flds []*tree.Node }

// heldIn returns the placeholders of a text body (none for a nil body).
func heldIn(body *tree.Node) heldList {
	if body == nil {
		return heldList{}
	}
	return heldBy(placeholders(body))
}

// heldBy returns the placeholders num numbers.
func heldBy(num map[*tree.Node]int) heldList {
	eqs := 0
	for n := range num {
		if !isField(n) {
			eqs++
		}
	}
	h := heldList{eqs: make([]*tree.Node, eqs), flds: make([]*tree.Node, len(num)-eqs)}
	for n, k := range num {
		if isField(n) {
			h.flds[k-1] = n
		} else {
			h.eqs[k-1] = n
		}
	}
	return h
}

// counts returns how many placeholders of each kind h holds.
func (h heldList) counts() counts { return counts{len(h.eqs), len(h.flds)} }

// follow returns what another mc:AlternateContent version of the text,
// holding to, is made to show when the text holding h is made to show want
// with those gone lists deleted, and which of its own placeholders that
// deletes. A version with the same equations, or as many fields, follows
// want in them; one without shows a field's text in its place, and no
// equation, which is possible only while every equation stays in its order.
func (h heldList) follow(to heldList, want Body, gone map[Mark]bool) (Body, map[Mark]bool, error) {
	eqs, flds := sameEquations(h.eqs, to.eqs), len(h.flds) == len(to.flds)
	if eqs && flds {
		return want, gone, nil
	}
	its := map[Mark]bool{}
	for m := range gone {
		if !m.Field && eqs || m.Field && flds {
			its[m] = true
		}
	}
	if !eqs {
		if !inOrder(want, len(h.eqs)) {
			return Body{}, nil, fmt.Errorf("%w: the object's other mc:AlternateContent version does not hold the text's equations (PowerPoint keeps a picture of them there), so it cannot follow an equation's deletion or reordering", ErrUnsupported)
		}
		want = withoutEquations(want)
	}
	if !flds {
		want = h.withoutFields(want)
	}
	return want, its, nil
}

// withoutFields returns want with each field of h a run of the field's text
// (want itself is not changed).
func (h heldList) withoutFields(want Body) Body {
	var out Body
	for _, p := range want.Paras {
		var runs []Run
		for _, r := range p.Runs {
			if r.fld() {
				t := ""
				if n := derive.Child(h.flds[r.Fld-1], derive.DML, "t"); n != nil {
					t = n.Text()
				}
				r = Run{Text: t, Fmt: r.Fmt}
			}
			runs = append(runs, r)
		}
		p.Runs = canonical(runs)
		out.Paras = append(out.Paras, p)
	}
	return out
}

// sameEquations reports whether two lists of equations hold the same
// equations, byte for byte, in the same order.
func sameEquations(a, b []*tree.Node) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if string(a[i].Bytes()) != string(b[i].Bytes()) {
			return false
		}
	}
	return true
}

// inOrder reports whether want sends back equations 1 to n, each once,
// in that order.
func inOrder(want Body, n int) bool {
	k := 0
	for _, p := range want.Paras {
		for _, r := range p.Runs {
			if r.eq() {
				k++
				if r.Eq != k {
					return false
				}
			}
		}
	}
	return k == n
}

// withoutEquations returns want with its equation placeholders left out
// (want itself is not changed).
func withoutEquations(want Body) Body {
	out := Body{Paras: make([]Para, len(want.Paras))}
	for i, p := range want.Paras {
		q := p
		q.Runs = nil
		for _, r := range p.Runs {
			if !r.eq() {
				q.Runs = append(q.Runs, r)
			}
		}
		q.Runs = canonical(q.Runs)
		out.Paras[i] = q
	}
	return out
}

// renumbered returns want with its equations and its fields numbered in the
// order they stand, each from 1, as a read of the text written shows them
// (want itself is not changed).
func renumbered(want Body) Body {
	out := Body{Paras: make([]Para, len(want.Paras))}
	next := map[bool]int{}
	for i, p := range want.Paras {
		q := p
		q.Runs = append([]Run(nil), p.Runs...)
		for j, r := range q.Runs {
			if r.held() {
				m := r.mark()
				next[m.Field]++
				m.N = next[m.Field]
				q.Runs[j] = r.resolved(m)
			}
		}
		out.Paras[i] = q
	}
	return out
}

// noneSuch says that ref names none of the placeholders of its kind of the
// text at the address at, which has n, naming the ones it has.
func noneSuch(ref, at string, n counts) string {
	what := "the text replaced"
	if at != "" {
		what = at
	}
	m := Mark{Field: isFieldRef(ref), N: 1}
	last := Mark{Field: m.Field, N: n.of(m)}
	switch last.N {
	case 0:
		return "names no " + m.kind() + " of " + what + ", which has none"
	case 1:
		return "names no " + m.kind() + " of " + what + ", whose one " + m.kind() + " is " + m.Address(at)
	}
	return fmt.Sprintf("names no %s of %s, whose %ss are %s to %s", m.kind(), what, m.kind(), m.Address(at), last.Address(at))
}

// markUnder returns the placeholder ref names under any of the names ats, in
// a text with n of them, or false.
func markUnder(ref string, ats []string, n counts) (Mark, bool) {
	for _, a := range ats {
		if m, ok := markIn(ref, a, n); ok {
			return m, true
		}
	}
	return Mark{}, false
}

// Kept returns what an html SetAt accepted for the text named ats (its
// address first, then the plan's other names for it) does to the text's
// equations and fields: kept holds, in document order, the mark each one of
// the new text had before (its placeholder's), and gone those del lists, in
// its order. Callers use it to follow a number through the plan's
// renumberings.
func Kept(html string, ats []string, del []string) (kept, gone []Mark, err error) {
	want, err := ParseEdit(html)
	if err != nil {
		return nil, nil, err
	}
	for _, p := range want.Paras {
		for _, r := range p.Runs {
			if m, ok := markUnder(r.Ref, ats, anyNumber); ok && r.Ref != "" {
				kept = append(kept, m)
			}
		}
	}
	for _, ref := range del {
		if m, ok := markUnder(ref, ats, anyNumber); ok {
			gone = append(gone, m)
		}
	}
	return kept, gone, nil
}

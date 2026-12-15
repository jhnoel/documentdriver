package text

import (
	"fmt"
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Equations (a14:m, PowerPoint's Office Math in a paragraph) are shown
// as placeholders that carry their address, <opaque
// data-ref="slide3/s17/equation:2" data-kind="equation"></opaque>
// (docs/contract.md, section 7): HTML does not show their content. Sent
// back, a placeholder keeps the equation's bytes exactly, wherever in the
// same html it stands; one left out must be listed in delete, which
// removes it.

// RefError is a placeholder's data-ref, or an entry of the delete list,
// that names no equation of the text being replaced, or names one twice.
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

// MissingError is an html that leaves out equations of the text it
// replaces without listing them in delete: leaving something out is
// refused, not a deletion.
type MissingError struct {
	// Refs are the addresses left out, in document order.
	Refs []string
}

// Error lists the equations left out.
func (e *MissingError) Error() string {
	return fmt.Sprintf("the html leaves out %s; send each placeholder back as read shows it, or list it in delete to remove the equation", strings.Join(e.Refs, ", "))
}

// objChar stands for an equation in a paragraph's plain text, as in
// docx's selectable text (docs/contract.md, section 6).
const objChar = '\uFFFC'

// eqAddress is the address of equation k of the text at the address at.
func eqAddress(at string, k int) string { return eqRef(at, Run{Eq: k}) }

// eqNumber returns the number of the equation ref names under the
// address at, among n equations, or false.
func eqNumber(ref, at string, n int) (int, bool) {
	rest := ref
	if at != "" {
		var ok bool
		if rest, ok = strings.CutPrefix(ref, at+"/"); !ok {
			return 0, false
		}
	}
	s, ok := strings.CutPrefix(rest, "equation:")
	if !ok || s == "" || s[0] == '0' {
		return 0, false
	}
	k, err := strconv.Atoi(s)
	if err != nil || k < 1 || k > n {
		return 0, false
	}
	return k, true
}

// ParseAt is Parse for the html read shows of the text at the address
// at (the inverse of RenderAt): a placeholder whose data-ref is
// at/equation:n is read as equation n (Run.Eq), so the body shows the
// same as ReadBody of that text. A data-ref under another address keeps
// it (Run.Ref), as Parse reads it.
func ParseAt(h, at string) (Body, error) {
	b, err := Parse(h)
	if err != nil {
		return Body{}, err
	}
	for pi := range b.Paras {
		runs := b.Paras[pi].Runs
		for ri := range runs {
			// The body is not known here, so any n the grammar allows.
			if k, ok := eqNumber(runs[ri].Ref, at, math.MaxInt); ok {
				runs[ri].Eq, runs[ri].Ref = k, ""
			}
		}
	}
	return b, nil
}

// resolve numbers the equation placeholders of want (Run.Ref) as the
// equations they name among the n equations of the text at the address
// at, and checks that each of the n is sent back exactly once or listed
// in del, never both. It returns the numbers del lists.
//
// ats are the names of the text: its address as read shows it first,
// then any other name the plan gives it (an alias, $d, for an object
// the plan made), each taking the same equation:n suffixes.
func resolve(want *Body, ats []string, n int, del []string) (map[int]bool, error) {
	at := ats[0]
	number := func(ref string) (int, bool) { return numberIn(ref, ats, n) }
	sent := map[int]bool{}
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
				return nil, &RefError{Ref: r.Ref, Delete: -1, Reason: noEquation(at, n)}
			case sent[k]:
				return nil, &RefError{Ref: r.Ref, Delete: -1, Reason: "sent back twice; an equation stands in one place"}
			}
			sent[k] = true
			r.Eq, r.Ref = k, ""
		}
	}
	var gone map[int]bool
	for j, ref := range del {
		k, ok := number(ref)
		switch {
		case !ok:
			return nil, &RefError{Ref: ref, Delete: j, Reason: noEquation(at, n)}
		case sent[k]:
			return nil, &RefError{Ref: ref, Delete: j, Reason: "the html sends it back"}
		case gone[k]:
			return nil, &RefError{Ref: ref, Delete: j, Reason: "listed twice"}
		}
		if gone == nil {
			gone = map[int]bool{}
		}
		gone[k] = true
	}
	var missing []string
	for k := 1; k <= n; k++ {
		if !sent[k] && !gone[k] {
			missing = append(missing, eqAddress(at, k))
		}
	}
	if missing != nil {
		return nil, &MissingError{Refs: missing}
	}
	return gone, nil
}

// eqList returns the equations of a text body in document order (nil
// for a nil body).
func eqList(body *tree.Node) []*tree.Node {
	if body == nil {
		return nil
	}
	num := equations(body)
	out := make([]*tree.Node, len(num))
	for n, k := range num {
		out[k-1] = n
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

// renumbered returns want with its equations numbered in the order they
// stand, from 1, as a read of the text written shows them (want itself
// is not changed).
func renumbered(want Body) Body {
	out := Body{Paras: make([]Para, len(want.Paras))}
	k := 0
	for i, p := range want.Paras {
		q := p
		q.Runs = append([]Run(nil), p.Runs...)
		for j := range q.Runs {
			if q.Runs[j].eq() {
				k++
				q.Runs[j].Eq, q.Runs[j].Ref = k, ""
			}
		}
		out.Paras[i] = q
	}
	return out
}

// noEquation says that an address names none of the n equations of the
// text at the address at, naming the ones it has.
func noEquation(at string, n int) string {
	what := "the text replaced"
	if at != "" {
		what = at
	}
	switch n {
	case 0:
		return "names no equation of " + what + ", which has none"
	case 1:
		return "names no equation of " + what + ", whose one equation is " + eqAddress(at, 1)
	}
	return fmt.Sprintf("names no equation of %s, whose equations are %s to %s", what, eqAddress(at, 1), eqAddress(at, n))
}

// numberIn returns the number of the equation ref names under any of
// the names ats, among n equations, or false.
func numberIn(ref string, ats []string, n int) (int, bool) {
	for _, a := range ats {
		if k, ok := eqNumber(ref, a, n); ok {
			return k, true
		}
	}
	return 0, false
}

// Kept returns what an html SetAt accepted for the text named ats (its
// address first, then the plan's other names for it) does to the
// text's equations: kept holds, in document order, the number each
// equation of the new text had before (its placeholder's), and gone
// the numbers del lists, in its order. Callers use it to follow an
// equation's number through the plan's renumberings.
func Kept(html string, ats []string, del []string) (kept, gone []int, err error) {
	want, err := ParseEdit(html)
	if err != nil {
		return nil, nil, err
	}
	for _, p := range want.Paras {
		for _, r := range p.Runs {
			if k, ok := numberIn(r.Ref, ats, math.MaxInt); ok && r.Ref != "" {
				kept = append(kept, k)
			}
		}
	}
	for _, ref := range del {
		if k, ok := numberIn(ref, ats, math.MaxInt); ok {
			gone = append(gone, k)
		}
	}
	return kept, gone, nil
}

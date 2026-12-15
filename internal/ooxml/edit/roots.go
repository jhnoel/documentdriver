package edit

import (
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/plan"
)

// Root declarations the plan added. EnsureRootNamespace records, per
// part, each namespace declaration it adds to the root element, the
// mc declaration it adds for a new mc:Ignorable list, and each prefix it
// appends to that list. DropUnusedRootNamespaces takes back, after the
// last operation, those that nothing in the part uses any more (a w14
// declared for an inserted paragraph that a later operation deleted), so
// that a plan whose content changes cancel out writes nothing
// (docs/design.md R2(a)). Declarations and list entries the input had
// are never touched.

// rootRecord is what this plan added to one part's root element.
type rootRecord struct {
	// root is the element the additions were made on; a part whose tree
	// was replaced since is left alone.
	root *tree.Node
	// decls are the prefixes whose xmlns:prefix declaration the plan
	// added, in the order added (the mc prefix of a new list included).
	decls []string
	// list is the qualified name of the root's mc:Ignorable attribute
	// when the plan appended to it or made it, and tokens the prefixes
	// it appended there, in order.
	list   string
	tokens []string
	// mc is the prefix of the markup-compatibility declaration the plan
	// added for a list it made, "" when it added none.
	mc string
}

// rootRecordFor returns the record of part's root element root, making
// it when absent or when the part's root has changed since.
func (w *Workspace) rootRecordFor(part string, root *tree.Node) *rootRecord {
	k := plan.PartKey(part)
	if w.roots == nil {
		w.roots = map[string]*rootRecord{}
	}
	r := w.roots[k]
	if r == nil || r.root != root {
		r = &rootRecord{root: root}
		w.roots[k] = r
	}
	return r
}

// noteDecl records that the plan declared prefix on part's root.
func (r *rootRecord) noteDecl(prefix string) {
	if !slices.Contains(r.decls, prefix) {
		r.decls = append(r.decls, prefix)
	}
}

// noteToken records that the plan appended prefix to the root's
// mc:Ignorable list named list.
func (r *rootRecord) noteToken(list, prefix string) {
	r.list = list
	if !slices.Contains(r.tokens, prefix) {
		r.tokens = append(r.tokens, prefix)
	}
}

// DropUnusedRootNamespaces takes back, in every part whose root element
// this plan gave a namespace declaration or an mc:Ignorable entry, each
// such addition nothing needs any more:
//
//   - an mc:Ignorable entry the plan appended, when nothing the plan made
//     uses its prefix: no element it made, and no attribute whose value
//     is not the input's, has the prefix in its name or in a
//     markup-compatibility list (Requires, ProcessContent and the like).
//     The input's own uses never needed the entry, since it lacked it;
//   - a declaration the plan added, when no element or attribute name of
//     the part, nor any markup-compatibility list outside the root's own
//     mc:Ignorable, uses its prefix where it resolves to the root's
//     declaration (a use under a nearer declaration of the prefix does
//     not count);
//   - the mc:Ignorable attribute and the mc declaration the plan made for
//     it, once the list holds none of the plan's entries.
//
// What is taken back is restored to the input's bytes
// (tree.Node.RestoreAttr): with nothing left to keep, the root reads byte
// for byte as the input's. Declarations and entries the input had are
// never touched. Each part with a record is walked once; a part the plan
// deleted, or whose tree was replaced since, is skipped. A format calls
// it after its last operation, before anything that decides whether the
// plan wrote a part (its own id repairs, ChangedParts).
func (w *Workspace) DropUnusedRootNamespaces() error {
	for _, k := range slices.Sorted(maps.Keys(w.roots)) {
		r := w.roots[k]
		if !w.pkg.Has(k) {
			continue
		}
		doc, err := w.Tree(k)
		if err != nil {
			return err
		}
		if doc.Root() != r.root {
			continue
		}
		if err := r.drop(r.usesIn(doc)); err != nil {
			return fmt.Errorf("edit: %s: %w", k, err)
		}
	}
	return nil
}

// drop takes back the record's additions that u shows nothing needs, as
// DropUnusedRootNamespaces says.
func (r *rootRecord) drop(u uses) error {
	root := r.root
	var kept []string
	for _, t := range r.tokens {
		if u.made[t] {
			kept = append(kept, t)
		}
	}
	if r.list != "" && len(kept) < len(r.tokens) {
		if len(kept) == 0 {
			root.RestoreAttr(r.list)
		} else {
			// The list keeps the input's entries (none when the plan
			// made it) and the plan's that are still used.
			orig, _ := root.OriginalAttr(r.list)
			if err := root.SetAttr(r.list, strings.Join(append(strings.Fields(orig), kept...), " ")); err != nil {
				return err
			}
		}
		r.tokens = kept
	}
	_, hasList := root.Attr(r.list)
	listGone := r.list != "" && len(kept) == 0 && !hasList
	for _, p := range r.decls {
		if u.root[p] || slices.Contains(kept, p) || (p == r.mc && !listGone) {
			continue
		}
		root.RestoreAttr("xmlns:" + p)
	}
	return nil
}

// mcLists are the markup-compatibility attributes whose values list
// prefixes or qualified names (ECMA-376 Part 3): a prefix they name is
// in use.
var mcLists = map[string]bool{
	"Ignorable": true, "ProcessContent": true, "MustUnderstand": true,
	"Requires": true, "PreserveElements": true, "PreserveAttributes": true,
}

// uses are the prefixes a part's content uses, as
// DropUnusedRootNamespaces weighs them: root, the uses that resolve to a
// declaration on the root element, and made, the uses the plan made.
type uses struct {
	root, made map[string]bool
}

// usesIn walks the record's part doc once and returns its uses. The
// root's own list attribute is left out: its entries are what is being
// decided.
func (r *rootRecord) usesIn(doc *tree.Document) uses {
	u := uses{root: map[string]bool{}, made: map[string]bool{}}
	type frame struct {
		e *tree.Node
		// shadowed are the record's prefixes a nearer element declares.
		shadowed map[string]bool
	}
	stack := []frame{{e: r.root}}
	for len(stack) > 0 {
		f := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		e := f.e
		if e != r.root {
			f.shadowed = r.shadowing(e, f.shadowed)
		}
		_, _, input := e.SpanIn(doc)
		changed := e.Modified()
		use := func(p string, made bool) {
			if !f.shadowed[p] {
				u.root[p] = true
			}
			if made {
				u.made[p] = true
			}
		}
		use(e.Prefix(), !input)
		for name := range e.AttrNamesSeq() {
			p, local, ok := strings.Cut(name, ":")
			if !ok {
				p, local = "", name
			}
			if name == "xmlns" || p == "xmlns" || (e == r.root && name == r.list) {
				continue
			}
			made := !input || (changed && !sameAsInput(e, name))
			if ok {
				use(p, made)
			}
			if mcLists[local] {
				v, _ := e.Attr(name)
				for _, tok := range strings.Fields(v) {
					tp, _, _ := strings.Cut(tok, ":")
					use(tp, made)
				}
			}
		}
		for c := e.FirstChild(); c != nil; c = c.NextSibling() {
			if c.Kind() == tree.ElementNode {
				stack = append(stack, frame{e: c, shadowed: f.shadowed})
			}
		}
	}
	return u
}

// shadowing returns the record's prefixes that element e or an element
// above it (below the root) declares, given those of e's parent: a use
// of one of them inside e does not resolve to the root. It returns
// above itself, unchanged, when e declares none of them.
func (r *rootRecord) shadowing(e *tree.Node, above map[string]bool) map[string]bool {
	out := above
	e.Declarations(func(prefix, _ string) {
		if !slices.Contains(r.decls, prefix) || out[prefix] {
			return
		}
		if len(out) == len(above) {
			out = maps.Clone(above)
			if out == nil {
				out = map[string]bool{}
			}
		}
		out[prefix] = true
	})
	return out
}

// sameAsInput reports whether attribute name of input element e holds
// the value it held in the input.
func sameAsInput(e *tree.Node, name string) bool {
	orig, had := e.OriginalAttr(name)
	if !had {
		return false
	}
	cur, _ := e.Attr(name)
	return cur == orig
}

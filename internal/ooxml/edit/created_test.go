package edit

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestCreatedNew: read after every step with one cursor, CreatedNew gives
// each element at the step CreatedIn first lists it, also one that was
// out of the tree, inside another created element or recorded in another
// part before; and a caller that starts later gets what CreatedIn lists.
func TestCreatedNew(t *testing.T) {
	w, h, p := para(t, 0)
	r := p.Elements()[0]
	body := p.Parent()
	fragment := func(xml string) *tree.Node {
		n, err := w.Parse(body, []byte(xml), nil)
		if err != nil {
			t.Fatal(err)
		}
		return n[0]
	}
	added := fragment(`<w:p><w:r><w:t>new</w:t></w:r></w:p>`)
	var ins, half *tree.Node
	seen := map[*tree.Node]bool{}
	steps := []func() error{
		func() (err error) {
			ins, err = h.Wrap(r, r, W("ins"), [][2]string{{"w:id", "1"}, {"w:author", "a"}})
			return err
		},
		func() (err error) {
			half, err = h.SplitAt(r, len(r.Children()), nil)
			return err
		},
		func() error { return w.Insert(docPart, Into(body), added, nil) },
		func() error { return body.RemoveChild(added) },
		func() error { return nil },
		func() error { return h.Ensure(nil, W("pPr")) },
		func() error { return h.Unwrap(ins) },
		func() error { return w.Insert(docPart, Before(p), added, nil) },
		func() error { w.record("/word/other.xml", half); return nil },
		// Back in the part, it is new there again.
		func() error { w.record(docPart, half); delete(seen, half); return nil },
	}
	var read Cursor
	counts := make([]int, 0, len(steps))
	for i, step := range steps {
		if err := step(); err != nil {
			t.Fatalf("step %d: %v", i, err)
		}
		list, err := w.CreatedIn(docPart)
		if err != nil {
			t.Fatal(err)
		}
		if !slices.IsSortedFunc(list, func(a, b *tree.Node) int { return w.seq[a] - w.seq[b] }) {
			t.Errorf("step %d: CreatedIn is not in creation order", i)
		}
		var first Cursor
		for name, c := range map[string]*Cursor{"one cursor": &read, "a new cursor": &first} {
			got, err := w.CreatedNew(docPart, c)
			if err != nil {
				t.Fatal(err)
			}
			want := slices.Clone(list)
			if c == &read {
				want = slices.DeleteFunc(want, func(n *tree.Node) bool { return seen[n] })
				for _, n := range want {
					seen[n] = true
				}
				counts = append(counts, len(want))
			}
			slices.SortFunc(got, func(a, b *tree.Node) int { return w.seq[a] - w.seq[b] })
			if got = slices.Compact(got); !slices.Equal(got, want) {
				t.Errorf("step %d, %s: %d elements, want %d", i, name, len(got), len(want))
			}
		}
	}
	// The wrapper; the new paragraph; w:pPr; the split half once the
	// wrapper around it is gone.
	if want := []int{1, 0, 1, 0, 0, 1, 1, 0, 0, 1}; !slices.Equal(counts, want) {
		t.Errorf("new elements by step %v, want %v", counts, want)
	}
}

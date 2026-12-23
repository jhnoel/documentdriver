package tree_test

import (
	"fmt"
	"math/rand"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	oracle "github.com/jhnoel/documentdriver/internal/ooxml/tree/internal/treeoracle"
)

// Checking the names of prefixed attributes costs the same however long
// their namespaces are, equal, or different only at the end.
func TestScalingLongNamespace(t *testing.T) {
	laws.Scales(t, "attributes in long namespaces", func(n int) (func() error, error) {
		var b strings.Builder
		uri := strings.Repeat("u", 100*n)
		fmt.Fprintf(&b, `<r xmlns:p="%s" xmlns:q="%sq">`, uri, uri)
		b.WriteString(strings.Repeat(`<e p:a="" q:a="" p:b="" q:b="" p:c="" q:c=""/>`, n))
		b.WriteString("</r>")
		src := []byte(b.String())
		return func() error { return tree.Check(src) }, nil
	})
}

// Duplicate attributes are found, and reported, as the oracle does, with
// few and many attributes, shadowed prefixes and equal namespaces.
func TestDuplicateAttributesLikeOracle(t *testing.T) {
	r := rand.New(rand.NewSource(1)) //nolint:gosec // G404: test input
	uris := []string{"u", "&#117;", "v", "u ", "http://www.w3.org/XML/1998/namespace", ""}
	prefixes := []string{"p", "q", "r", "xml", "s"}
	faults := 0
	for range 20_000 {
		var b strings.Builder
		b.WriteString(`<a xmlns:p="u" xmlns:q="v" xmlns:r="w">`)
		for range 1 + r.Intn(2) {
			b.WriteString("<b")
			names := map[string]bool{}
			for range r.Intn(4) {
				p := prefixes[r.Intn(len(prefixes))]
				if name := "xmlns:" + p; !names[name] {
					names[name] = true
					uri := uris[r.Intn(3+r.Intn(4))]
					fmt.Fprintf(&b, ` %s="%s"`, name, uri)
				}
			}
			for range r.Intn(14) {
				name := fmt.Sprintf("%s:%c", prefixes[r.Intn(4+r.Intn(2))], 'a'+rune(r.Intn(1+r.Intn(26))))
				if !names[name] {
					names[name] = true
					fmt.Fprintf(&b, ` %s=""`, name)
				}
			}
			b.WriteString(">")
		}
		src := b.String() + strings.Repeat("</b>", strings.Count(b.String(), "<b")) + "</a>"
		_, got := tree.Parse([]byte(src))
		_, want := oracle.Parse([]byte(src))
		if fmt.Sprint(got) != fmt.Sprint(want) {
			t.Fatalf("%s:\n got %v\nwant %v", src, got, want)
		}
		if want != nil && strings.Contains(want.Error(), "duplicate") {
			faults++
		}
	}
	if faults < 100 {
		t.Errorf("only %d inputs have a duplicate attribute", faults)
	}
}

// Reading a tag takes time linear in its attributes.
func TestScalingAttributesOfATag(t *testing.T) {
	laws.TimeScales(t, "attributes of a tag", func(n int) (func() error, error) {
		var b strings.Builder
		b.WriteString("<r")
		for i := range 16 * n {
			fmt.Fprintf(&b, ` a%06d=""`, i)
		}
		src := []byte(b.String() + "/>")
		return func() error { return tree.Check(src) }, nil
	})
}

// A duplicate among many attributes is found, at its place.
func TestDuplicateAmongManyAttributes(t *testing.T) {
	for _, n := range []int{1, 8, 31, 32, 33, 34, 100} {
		var b strings.Builder
		b.WriteString("<r")
		for i := range n {
			fmt.Fprintf(&b, ` a%d=""`, i)
		}
		for _, last := range []string{` a0=""/>`, fmt.Sprintf(` a%d=""/>`, n-1), "/>"} {
			src := []byte(b.String() + last)
			_, got := tree.Parse(src)
			_, want := oracle.Parse(src)
			if fmt.Sprint(got) != fmt.Sprint(want) || (want == nil) != (last == "/>") {
				t.Errorf("%d attributes and %s: %v, want %v", n, last, got, want)
			}
		}
	}
}

// Looking up a prefix does not depend on how many are declared around it,
// and gives what the nodes' own lookup does.
func TestNSStackManyDeclarations(t *testing.T) {
	r := rand.New(rand.NewSource(1)) //nolint:gosec // G404: test input
	for range 200 {
		var b strings.Builder
		open := 0
		for range 1 + r.Intn(40) {
			if open > 0 && r.Intn(3) == 0 {
				b.WriteString("</a>")
				open--
				if open == 0 {
					break
				}
				continue
			}
			b.WriteString("<a")
			from := r.Intn(60)
			for i := range r.Intn(30) {
				fmt.Fprintf(&b, ` xmlns:p%d="u%d"`, from+i, r.Intn(3))
			}
			if r.Intn(3) == 0 {
				fmt.Fprintf(&b, ` xmlns="%s"`, []string{"", "d"}[r.Intn(2)])
			}
			b.WriteString(">")
			open++
		}
		b.WriteString(strings.Repeat("</a>", open))
		doc, err := tree.ParseString(b.String())
		if err != nil {
			t.Fatal(err)
		}
		var st tree.NSStack
		var walk func(n *tree.Node)
		walk = func(n *tree.Node) {
			st.Push(n)
			check := func() {
				for i := -1; i < 90; i++ {
					prefix := ""
					if i >= 0 {
						prefix = fmt.Sprintf("p%d", i)
					}
					got, ok := st.Lookup(prefix)
					if want, wantOK := n.LookupPrefix(prefix); got != want || ok != wantOK {
						t.Fatalf("%s in %s: %q %v, want %q %v", prefix, b.String(), got, ok, want, wantOK)
					}
				}
			}
			check()
			for c := n.FirstChild(); c != nil; c = c.NextSibling() {
				walk(c)
			}
			check()
			st.Pop()
		}
		walk(doc.Root())
	}
}

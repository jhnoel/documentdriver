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

package htmlx

import (
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestScaling: text that ignored tags cut into pieces, and attributes
// that repeated <html> tags add, are merged at a cost in proportion to
// their number.
func TestScaling(t *testing.T) {
	for _, c := range []struct {
		name  string
		opts  Options
		input func(n int) string
	}{
		{"text pieces", Options{}, func(n int) string { return "<p>" + strings.Repeat("ab</b>", 8*n) }},
		{"html attributes", Options{Document: true, Strict: true}, func(n int) string {
			var b strings.Builder
			for i := range n {
				fmt.Fprintf(&b, "<html x%d>", i)
			}
			return b.String()
		}},
	} {
		setup := func(n int) (func() error, error) {
			in := c.input(n)
			return func() error { _, err := ParseHTML(in, c.opts); return err }, nil
		}
		laws.Scales(t, "htmlx "+c.name, setup)
		laws.TimeScales(t, "htmlx "+c.name, setup)
	}
}

// TestMergedPieces: a text node holds every piece merged into it, and an
// attribute keeps the value it had first.
func TestMergedPieces(t *testing.T) {
	n, err := ParseHTML(`<html a="1" b="2"><html b="3" c="4"><html c="5" d="6"><p>x</b>y</b>z<b>q</b>r</i>s</p>t</b>u`, Options{Document: true})
	if err != nil {
		t.Fatal(err)
	}
	if got := fmt.Sprint(n.Attrs); got != "[{a 1} {b 2} {c 4} {d 6}]" {
		t.Errorf("attributes %s", got)
	}
	var texts []string
	var walk func(*Node)
	walk = func(n *Node) {
		if n.Tag == "" {
			texts = append(texts, n.Text)
		}
		for _, k := range n.Kids {
			walk(k)
		}
	}
	walk(n)
	if got := strings.Join(texts, " "); got != "xyz q rs tu" {
		t.Errorf("texts %q", got)
	}
}

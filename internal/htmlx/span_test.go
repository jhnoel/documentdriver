package htmlx

import (
	"fmt"
	"testing"
)

// TestSpans pins Node.Start, Off and End: a nested element, a void
// element, a valueless attribute, an element the parser implies, one
// another tag closes, and input with CRLF (offsets into
// NormalizeNewlines of it).
func TestSpans(t *testing.T) {
	type span struct{ start, off, end int }
	for _, c := range []struct {
		in   string
		opts Options
		want map[string]span // by the element's path of tags
	}{
		{`<ol><li><p id="a">x<b>y</b></p></li></ol>`, Options{}, map[string]span{
			"ol": {0, 4, 41}, "ol/li": {4, 8, 36}, "ol/li/p": {8, 18, 31}, "ol/li/p/b": {19, 22, 27},
		}},
		{`<p>a<br>b<img src="x"></p>`, Options{}, map[string]span{
			"p": {0, 3, 26}, "p/br": {4, 8, 8}, "p/img": {9, 22, 22},
		}},
		{`<p><span data-c="0" hidden></span>z</p>`, Options{}, map[string]span{
			"p": {0, 3, 39}, "p/span": {3, 27, 34},
		}},
		{`<table><td>x</td></table>`, Options{}, map[string]span{
			"table": {0, 7, 25}, "table/tbody": {-1, 11, -1}, "table/tbody/tr": {-1, 11, -1}, "table/tbody/tr/td": {7, 11, 17},
		}},
		{`<p>a<p>b`, Options{}, map[string]span{"p": {0, 3, -1}}},
		{"<p>a\r\nb</p>\r\n<p>c</p>", Options{}, map[string]span{"p": {0, 3, 10}}},
		{`<marker/>`, Options{SelfClosing: map[string]bool{"marker": true}}, map[string]span{"marker": {0, 9, 9}}},
	} {
		root, err := ParseHTML(c.in, c.opts)
		if err != nil {
			t.Fatalf("%q: %v", c.in, err)
		}
		got := map[string]span{}
		var walk func(n *Node, path string)
		walk = func(n *Node, path string) {
			for _, k := range n.Kids {
				if k.Tag == "" {
					continue
				}
				p := k.Tag
				if path != "" {
					p = path + "/" + k.Tag
				}
				if _, seen := got[p]; !seen {
					got[p] = span{k.Start, k.Off, k.End}
				}
				walk(k, p)
			}
		}
		walk(root, "")
		for p, w := range c.want {
			if got[p] != w {
				t.Errorf("%q: %s spans %+v, want %+v", c.in, p, got[p], w)
			}
		}
		norm := NormalizeNewlines(c.in)
		if err := checkSpans(norm, root); err != nil {
			t.Errorf("%q: %v", c.in, err)
		}
	}
}

// checkSpans checks the span invariant of every element of the tree
// parsed from norm (the input as NormalizeNewlines gives it): Start is
// -1 or the offset of a '<' before Off; End is -1 or the offset just
// after a '>', at or after Off.
func checkSpans(norm string, n *Node) error {
	for _, k := range n.Kids {
		if k.Tag == "" {
			continue
		}
		if k.Start != -1 && (k.Start < 0 || k.Start >= k.Off || k.Off > len(norm) || norm[k.Start] != '<') {
			return fmt.Errorf("<%s> Start %d Off %d in %d bytes", k.Tag, k.Start, k.Off, len(norm))
		}
		if k.End != -1 && (k.End < k.Off || k.End > len(norm) || k.End < 1 || norm[k.End-1] != '>') {
			return fmt.Errorf("<%s> End %d Off %d in %d bytes", k.Tag, k.End, k.Off, len(norm))
		}
		if err := checkSpans(norm, k); err != nil {
			return err
		}
	}
	return nil
}

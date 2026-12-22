package splice

import (
	"fmt"
	"math/rand"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// A replacement is refused, with the same words, exactly when it is not
// well formed among every declaration in scope.
func TestReplacementsAmongAllDeclarations(t *testing.T) {
	r := rand.New(rand.NewSource(1)) //nolint:gosec // G404: test input
	pick := func(from ...string) string { return from[r.Intn(len(from))] }
	pieces := []string{"<p:x", "<x", "</p:x>", "</x>", "/>", ">", " p:a=''", " q:a=''", " r:a=\"\"", " a=''", " xml:a=''",
		" xmlns:p='u'", " xmlns:q=\"v\"", " xmlns='w'", " xmlns:s='u'", " s:a=''", "\tq:a='1:2'", "\np:b='p:q'", "'", "<!-- p:q -->",
		"text s:t", ":", "<?p q:r?>", "é:", "<é:x/>", "<p:x/>", "<p:x q:a='' r:a=''/>", "<x xmlns:t='u' t:a='' p:a=''/>", "&lt;"}
	refused := 0
	for range 60_000 {
		var orig strings.Builder
		orig.WriteString("<a")
		for _, p := range []string{":p", ":q", ":r", ":é", "", ":xml"} {
			if r.Intn(3) > 0 {
				uri := pick("u", "v", "&#117;", "&lt;&quot;")
				if p == ":xml" {
					uri = tree.XMLNamespace
				}
				fmt.Fprintf(&orig, ` xmlns%s="%s"`, p, uri)
			}
		}
		orig.WriteString("><b")
		if r.Intn(2) == 0 {
			fmt.Fprintf(&orig, ` xmlns:%s="%s"`, pick("p", "q"), pick("u", "v", "w"))
		}
		orig.WriteString("><c/></b><d/></a>")
		at := strings.Index(orig.String(), pick("<c/>", "<d/>"))
		var repl strings.Builder
		for range 1 + r.Intn(5) {
			repl.WriteString(pick(pieces...))
		}
		p := New(orig.String())
		if err := p.Replace(at, at+4, repl.String()); err != nil {
			t.Fatal(err)
		}
		c := &allChecker{checker: checker{p: New(p.orig)}, at: at, repl: repl.String()}
		if err := tree.ScanString(p.orig, c); err != nil {
			t.Fatal(err)
		}
		want := "<nil>"
		if c.all != nil {
			refused++
			want = fmt.Sprintf("%v: replacement of [%d, %d): %v", ErrReplacement, at, at+4, c.all)
		}
		if got := fmt.Sprint(p.Check()); got != want {
			t.Fatalf("%s in %s:\n got %s\nwant %s", repl.String(), orig.String(), got, want)
		}
	}
	if refused < 1000 || refused > 59_000 {
		t.Errorf("%d replacements refused", refused)
	}
}

// allChecker checks repl with checkReplAll alone, in the scope of the
// element that starts at at, and keeps the result.
type allChecker struct {
	checker
	at   int
	repl string
	all  error
}

// Start opens the frame of n as the checker does.
func (c *allChecker) Start(n *tree.Node) error {
	if s, _, _ := n.Span(); s == c.at {
		c.all = c.checkReplAll(c.repl)
	}
	return c.checker.Start(n)
}

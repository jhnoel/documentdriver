package htmlx

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"math/rand/v2"
	"strconv"
	"strings"
	"testing"
)

// frozenDigest is the digest of frozenResults as the parser gave them
// before its allocations were cut (main at 58b6c1a), over the inputs
// it has with the span branch's two fuzz seeds (batch 3: the results
// of 58b6c1a's inputs unchanged, two inputs added): every tree, offset
// and error since must be the same. Change it only with a parse change
// that is meant, and say so in the commit.
const frozenDigest = "b61384cab078c455c2348d1da7aa43b3a28d5487fc1f584d6222593b95dfff5c"

// attrPieces are fragments that exercise the tag and attribute states:
// names in either case, quoted, unquoted and empty values, character
// references in values, duplicates, CR inside a tag and stray
// characters in names and values.
var attrPieces = []string{
	"<p", "<P", "<span", "<SPAN", "<a", "<td", "<table", "<section", "<image", "<br", "<h1", "<div",
	" id=x", ` ID="1"`, " class='c d'", ` style="color:red;font-size:12pt"`, ` STYLE="TEXT-ALIGN:CENTER"`,
	` href="https://e.com/?a=1&amp;b=2"`, " title=a&amp;b", ` title="&notin;&nbsp&#x41;&#65;&bogus;"`,
	" hidden", " data-ref=\"0001/opaque:1\"", " x", " x=", " =y", ` "q"`, " a<b", " a=b`c", "\r\n", "\r",
	" id=x id=y", " ", "\t", "/", ">", "/>", "é", " é=日", "\x00", "</p>", "</span>", "</a>",
	"</TD>", "</table>", "text", " more text ", "&amp;", "&", "<!-- c -->",
}

// frozenResults returns the parse results the digest covers, one line
// each: the input, the options and fullDump of the tree, or the error.
// The inputs are the fuzz seeds, the docx golden inputs, seeded random
// joins of textPieces and of attrPieces, character references in text
// and attribute values longer than any name, and markup.
func frozenResults(t *testing.T) []string {
	t.Helper()
	inputs := append(parseHTMLSeeds(), goldenInputs(t)...)
	r := rand.New(rand.NewPCG(3, 4))
	for range 3000 {
		inputs = append(inputs, randomInput(r, 1+r.IntN(24)))
	}
	for range 3000 {
		var b strings.Builder
		for range 1 + r.IntN(30) {
			b.WriteString(attrPieces[r.IntN(len(attrPieces))])
		}
		inputs = append(inputs, b.String())
	}
	long := strings.Repeat("x", 40)
	for _, ref := range []string{"&CounterClockwiseContourIntegral;", "&CounterClockwiseContourIntegralx;", "&amp" + long + ";", "&amp" + long, "&" + long + ";", "&" + long} {
		inputs = append(inputs, "<p>"+ref+"y", `<p title="`+ref+`">y`, "<p title="+ref+">y")
	}
	inputs = append(inputs, markup(120))
	optionSets := []Options{
		{},
		{Strict: true},
		{Document: true, Aside: true, SelfClosing: map[string]bool{"section": true}},
		{Document: true, Strict: true},
		markupOptions,
	}
	var out []string
	for _, in := range inputs {
		for i, opts := range optionSets {
			root, err := ParseHTML(in, opts)
			res := fmt.Sprintf("%#v", err)
			if root != nil {
				res = fullDump(root)
			}
			out = append(out, strconv.Quote(in)+" "+strconv.Itoa(i)+"\n"+res)
		}
	}
	return out
}

// fullDump renders a tree with everything ParseHTML sets on a node:
// tag, offset, attributes in order, and text, one node per line.
func fullDump(n *Node) string {
	var b strings.Builder
	var walk func(*Node, int)
	walk = func(n *Node, d int) {
		b.WriteString(strings.Repeat(" ", d))
		if n.Tag == "" {
			fmt.Fprintf(&b, "%d %q\n", n.Off, n.Text)
			return
		}
		fmt.Fprintf(&b, "<%s> %d", n.Tag, n.Off)
		for _, a := range n.Attrs {
			fmt.Fprintf(&b, " %q=%q", a.Name, a.Value)
		}
		if n.Text != "" {
			fmt.Fprintf(&b, " text=%q", n.Text)
		}
		b.WriteByte('\n')
		for _, k := range n.Kids {
			walk(k, d+1)
		}
	}
	walk(n, 0)
	return b.String()
}

// TestFrozenResults holds the parser to its results before the
// allocation cuts (fast against naive: the old parser's output, kept as
// a digest): the same trees, offsets, attributes and errors on every
// input of frozenResults.
func TestFrozenResults(t *testing.T) {
	h := sha256.New()
	for _, line := range frozenResults(t) {
		h.Write([]byte(line))
		h.Write([]byte{0})
	}
	if got := hex.EncodeToString(h.Sum(nil)); got != frozenDigest {
		t.Errorf("parse results digest %s, want %s: a parse result changed", got, frozenDigest)
	}
}

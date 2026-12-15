package htmlx

import (
	"encoding/json"
	"fmt"
	"math/rand/v2"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"unicode/utf8"
)

// The oracle below is the tokenizer's data state as it was before text
// runs became one token: it queues one character token per rune of a run.
// oracleParse drives the unchanged builder with it, so every difference a
// test finds is the text-token change. It lives only in this file.

// oracleStateData is the per-character data state: stateData before
// emitText, kept as the test oracle.
func oracleStateData(t *tokenizer) {
	start := t.pos
	i := start
	for i < len(t.input) {
		b := t.input[i]
		if b == '<' || b == '&' || b == 0 {
			break
		}
		i++
	}
	if i > start {
		for _, r := range t.input[start:i] {
			t.emitChar(r)
		}
		t.pos = i
		return
	}
	t.stateData()
}

// oracleNext is next with oracleStateData in place of the data state.
func oracleNext(t *tokenizer) token {
	for {
		if t.err != nil {
			return token{kind: tokEOF}
		}
		if t.head < len(t.pending) {
			tok := t.pending[t.head]
			t.pending[t.head] = token{}
			t.head++
			if t.head == len(t.pending) {
				t.pending = t.pending[:0]
				t.head = 0
			}
			return tok
		}
		if t.state == sData {
			oracleStateData(t)
		} else {
			t.step()
		}
	}
}

// oracleRun is h5.run over oracleNext: every character reaches the
// builder as its own token.
func oracleRun(b *h5) {
	for !b.failed() {
		t := oracleNext(b.tok)
		b.cur = t
		if d := b.tok.duplicate; d != "" {
			b.fail(&UnsupportedError{Msg: "duplicate HTML attribute " + d + "; write it once"})
			return
		}
		switch t.kind {
		case tokChar:
			b.char(t.r)
			continue
		case tokComment:
			if b.strict {
				b.fail(unsupportedStructure("a comment; nothing stores comments, remove it"))
				return
			}
			continue
		}
		b.flush()
		b.process(t)
		if t.kind == tokEOF {
			break
		}
	}
	b.flush()
	if b.strict && !b.failed() {
		for _, n := range b.stack {
			if !optionalEnd[n.Tag] {
				b.fail(unsupportedStructure("<%s> is not closed", n.Tag))
				break
			}
		}
	}
	if b.root == nil && !b.failed() {
		b.root = &Node{Tag: "html", Start: -1, End: -1}
	}
}

// oracleParse is ParseHTML through oracleRun.
func oracleParse(input string, opts Options) (*Node, error) {
	if !utf8.ValidString(input) {
		return ParseHTML(input, opts)
	}
	b := newBuilder(input, opts)
	oracleRun(b)
	return b.result(input)
}

// streamItem is one token of a tokenizer stream with the tokenizer's
// position after it was returned; runs of character and text tokens are
// one item of kind tokText holding their characters.
type streamItem struct {
	tok token
	pos int
}

// tokenStream tokenizes input without a builder (every tag leaves the
// tokenizer in the data state) through next, and coalesces character and
// text tokens; the last item records the tokenizer's error, if any.
func tokenStream(input string, next func(*tokenizer) token) ([]streamItem, *tokError) {
	t := newTokenizer(input)
	var out []streamItem
	for range 4*len(input) + 8 {
		tok := next(t)
		if tok.kind == tokChar || tok.kind == tokText {
			s := tok.data
			if tok.kind == tokChar {
				s = string(tok.r)
			}
			if n := len(out); n > 0 && out[n-1].tok.kind == tokText {
				out[n-1].tok.data += s
				out[n-1].pos = t.pos
				continue
			}
			tok = token{kind: tokText, data: s}
		}
		out = append(out, streamItem{tok, t.pos})
		if tok.kind == tokEOF {
			break
		}
	}
	return out, t.err
}

// differential fails t when input tokenizes or parses differently through
// the text-token path and the per-character oracle, in each option set a
// caller passes.
func differential(t *testing.T, input string) {
	t.Helper()
	// ParseHTML refuses input that is not UTF-8 before it tokenizes.
	if utf8.ValidString(input) {
		got, gotErr := tokenStream(input, (*tokenizer).next)
		want, wantErr := tokenStream(input, oracleNext)
		if !reflect.DeepEqual(got, want) || !reflect.DeepEqual(gotErr, wantErr) {
			t.Fatalf("tokens of %q:\n got %+v %+v\nwant %+v %+v", input, got, gotErr, want, wantErr)
		}
	}
	for _, opts := range []Options{
		{},
		{Strict: true},
		{Document: true, Aside: true, SelfClosing: map[string]bool{"section": true}},
		{Document: true, Strict: true},
	} {
		gotRoot, gotErr := ParseHTML(input, opts)
		wantRoot, wantErr := oracleParse(input, opts)
		if !reflect.DeepEqual(gotRoot, wantRoot) || fmt.Sprintf("%#v", gotErr) != fmt.Sprintf("%#v", wantErr) {
			t.Fatalf("ParseHTML(%q, %+v):\n got %v %v\nwant %v %v", input, opts, dumpOrNil(gotRoot), gotErr, dumpOrNil(wantRoot), wantErr)
		}
	}
}

// dumpOrNil is Dump of n, or "<nil>" for no tree.
func dumpOrNil(n *Node) string {
	if n == nil {
		return "<nil>"
	}
	return Dump(n)
}

// textPieces are the fragments randomInput joins: text of each kind the
// data state treats apart (ASCII, multibyte, whitespace, NUL, CR and
// CRLF, character references, stray < and &), and the tags whose
// insertion modes treat whitespace and other characters differently
// (document modes before and after body, table sections, raw text).
var textPieces = []string{
	"x", "word ", "é", "日本", "\U0001F600", " ", "\t", "\n", "\f", "\r", "\r\n", "\x00",
	"&amp;", "&", "&#0;", "&#x41;", "&notin", "&nbsp;", "&bogus;", "&#", "<", "</", "< x", "<3", "a<b",
	"<!-- c -->", "<!---->", "<!DOCTYPE html>", "<html>", "</html>", "<head>", "</head>", "<body>", "</body>",
	"<p>", "</p>", "<b>", "</b>", "<i>", "</i>", "<br>", "<br/>", "<span>", "</span>", "<div>", "</div>",
	"<table>", "</table>", "<tr>", "<td>", "</td>", "<tbody>", "<ul>", "<li>",
	"<title>", "</title>", "<style>", "</style>", "<textarea>", "</textarea>", "<pre>", "</pre>",
	"<p title='a&amp;b'>", `<a href="x">`, "</a>", "<section/>", "<aside>", "</aside>",
}

// randomInput joins n pieces of textPieces chosen by r.
func randomInput(r *rand.Rand, n int) string {
	var b strings.Builder
	for range n {
		b.WriteString(textPieces[r.IntN(len(textPieces))])
	}
	return b.String()
}

// goldenInputs are the HTML inputs of the docx golden file, the
// docxdriver test inputs the front end's parse is checked against.
func goldenInputs(t *testing.T) []string {
	t.Helper()
	data, err := os.ReadFile(filepath.Join("..", "docx", "html", "testdata", "golden.json"))
	if err != nil {
		t.Fatal(err)
	}
	var rows []struct {
		Input string `json:"input"`
	}
	if err := json.Unmarshal(data, &rows); err != nil {
		t.Fatal(err)
	}
	out := make([]string, len(rows))
	for i, r := range rows {
		out[i] = r.Input
	}
	return out
}

// TestTextTokensMatchCharacters holds the text-token tokenizer to the
// per-character oracle: the same token stream once characters are
// coalesced, the same position after each token, the same error, and the
// same tree or error from ParseHTML in each option set, on the fuzz
// seeds, the rejection table, the docx golden inputs, every single piece
// and pair of textPieces, and seeded random inputs.
func TestTextTokensMatchCharacters(t *testing.T) {
	inputs := append(parseHTMLSeeds(), goldenInputs(t)...)
	inputs = append(inputs, "<p>a<b>b<p>c", "<table>x</table>", "<p>x<!-->", "<p>\r\n&bogus;", "<p>x\xff</p>", strings.Repeat("<b>", 200)+"x", `<p a="1" a="2">x</p>`)
	inputs = append(inputs, "", strings.Repeat("x", 5000), "<p>"+strings.Repeat("a b\r\n", 1000), "<table>  \n<tr><td>x</td></tr>\t</table>")
	for _, a := range textPieces {
		inputs = append(inputs, a)
		for _, b := range textPieces {
			inputs = append(inputs, a+b, "<p>"+a+b, "<!DOCTYPE html>"+a+b+"x")
		}
	}
	r := rand.New(rand.NewPCG(1, 2))
	for range 3000 {
		inputs = append(inputs, randomInput(r, 1+r.IntN(24)))
	}
	for _, in := range inputs {
		differential(t, in)
	}
}

// TestLongTextOneToken checks that a run of data characters reaches the
// builder as one token, whatever its length: the queue holds one entry
// for 100,000 characters.
func TestLongTextOneToken(t *testing.T) {
	tok := newTokenizer("<p>" + strings.Repeat("x", 100000) + "</p>")
	tok.next() // <p>
	if got := tok.next(); got.kind != tokText || len(got.data) != 100000 {
		t.Fatalf("got kind %d with %d bytes, want one text token of 100000", got.kind, len(got.data))
	}
	if cap(tok.pending) > 4 {
		t.Errorf("pending queue grew to %d tokens", cap(tok.pending))
	}
}

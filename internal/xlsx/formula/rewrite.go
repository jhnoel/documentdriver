package formula

import "strings"

// rewrite returns the text of toks with each token replaced by what f
// returns for it (f gets the token's index and the token). changed is
// false, and text "", when f changed no token; same is false when the
// new text does not lex back into exactly the pieces written, so that
// it would read as another formula (a rewritten prefix that joins the
// token before it, as "Gone:" and "Mar!A" join into the span
// Gone:Mar!A).
func rewrite(toks []Token, f func(i int, t Token) string) (text string, changed, same bool) {
	var b strings.Builder
	// The tokens whose text f changed, with their new length; few in a
	// formula, so the array keeps the common case off the heap.
	var buf [8]outLen
	outs := buf[:0]
	for i, t := range toks {
		out := f(i, t)
		if out != t.Text {
			if !changed {
				changed = true
				last := toks[len(toks)-1]
				b.Grow(last.Pos + len(last.Text) + 8)
				for _, p := range toks[:i] {
					b.WriteString(p.Text)
				}
			}
			outs = append(outs, outLen{i, len(out)})
		}
		if changed {
			b.WriteString(out)
		}
	}
	if !changed {
		return "", false, true
	}
	text = b.String()
	return text, true, lexesAs(text, toks, outs)
}

// outLen is the index of a token rewrite changed and its new length.
type outLen struct{ i, n int }

// lexesAs reports whether Lex splits text into exactly the pieces
// written for toks: each token's own text, or for the tokens in outs
// (in index order) text of the length given. It steps the lexer itself
// rather than calling Lex, so it allocates nothing. The pieces'
// lengths add up to len(text), as rewrite wrote them.
func lexesAs(text string, toks []Token, outs []outLen) bool {
	i := 0
	var names nameEnds
	for k, t := range toks {
		n := len(t.Text)
		if len(outs) > 0 && outs[0].i == k {
			n, outs = outs[0].n, outs[1:]
		}
		if n == 0 { // a token written as "": Lex makes no empty token
			return false
		}
		if _, end := next(text, i, &names); end != i+n {
			return false
		}
		i += n
	}
	return true
}

// spanPrefix writes the prefix for sheet first or the 3-D span
// first:last of a token that follows a ":" token (afterColon) or not.
// After ":" a span quoted as a whole ("x:'Jan:My Sheet'!A1") would read
// back as the span x:'Jan:My Sheet' and swallow the "x:" before it, so
// it is written with each end quoted apart ("x:'Jan':'My Sheet'!A1"),
// which a prefix of at most two names cannot extend; apart asks for that
// form after ":" for a bare span too, for when its first end would join
// the token before it ("A:Jan:Mar!A1" reads as the columns A:JAN, the
// range operator and Mar!A1).
func spanPrefix(first, last string, afterColon, apart bool) string {
	p := SheetPrefix(first, last)
	if afterColon && last != "" && (apart || p[0] == '\'') {
		p = quotedApart(first, last)
	}
	return p
}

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
	var outs []string // every token's output text, once one changed
	for i, t := range toks {
		out := f(i, t)
		if out != t.Text && !changed {
			changed = true
			outs = make([]string, 0, len(toks))
			for _, p := range toks[:i] {
				b.WriteString(p.Text)
				outs = append(outs, p.Text)
			}
		}
		if changed {
			b.WriteString(out)
			outs = append(outs, out)
		}
	}
	if !changed {
		return "", false, true
	}
	text = b.String()
	return text, true, lexesAs(text, outs)
}

// lexesAs reports whether Lex splits text into exactly the token texts
// outs, in order.
func lexesAs(text string, outs []string) bool {
	toks := Lex(text)
	if len(toks) != len(outs) {
		return false
	}
	for i, t := range toks {
		if t.Text != outs[i] {
			return false
		}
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

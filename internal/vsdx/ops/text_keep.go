package ops

import (
	"sort"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/vsdx/text"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// replaceInStored returns the Text element text.replace writes for a
// shape whose shown Text is stored (its own, or its master's when the
// shape shows the master's text and the element can be copied into
// the page, portableText), of which body is the parse: the stored
// element with only the matched spans replaced by with, so its
// markers, its other text nodes and, inside a text or CDATA node that
// changes, the stored bytes around each span (keepRawText, keepCDATA)
// stay as stored: a CR LF, a character reference or an unescaped >
// elsewhere is not rewritten (hunt7 #8). A match that crosses from one
// text node to another drops what lies between them: the cp markers of
// the runs the replace merges into the first (as applyReplace does), tp
// markers, comments and processing instructions; when what follows the
// merged run (a break, a field, the next paragraph) was under the
// dropped cp, that marker goes back where the run ends. It reports
// false, for the caller to emit the whole element, when stored is
// nil, the stored text nodes do not spell body's text, a match crosses
// an element other than a cp or tp marker (a pp marker the next
// paragraph takes, or an unknown element), a put-back marker would cut
// a reference or a CDATA section, or the edited element does not read
// back as applyReplace's body (the final check).
func replaceInStored(stored *tree.Node, body text.Body, matches []replaceMatch, with string) ([]byte, bool) {
	if stored == nil {
		return nil, false
	}
	// The body's text as the stored text nodes hold it (fields are fld
	// elements, outside them), and where each run starts in it.
	var b strings.Builder
	runAt := make([][]int, len(body.Paras))
	for pi, para := range body.Paras {
		if pi > 0 {
			b.WriteByte('\n')
		}
		runAt[pi] = make([]int, len(para.Runs))
		for ri, run := range para.Runs {
			runAt[pi][ri] = b.Len()
			switch {
			case run.Br:
				b.WriteRune('\u2028')
			case run.Field < 0 && run.Ref == "":
				b.WriteString(run.Text)
			}
		}
	}
	if body.Terminated {
		b.WriteByte('\n')
	}
	// pieces are the children of stored in order; the text and CDATA
	// ones carry their decoded text and where it starts in all.
	type piece struct {
		n       *tree.Node
		start   int
		have    string
		want    string
		edits   bool
		dropped bool
		// mark is a cp marker put back into this text node, tail
		// bytes before the end of its new text (keepMark).
		mark []byte
		tail int
	}
	var pieces []piece
	var texts []int
	var all strings.Builder
	for c := range stored.ChildrenSeq() {
		pc := piece{n: c, start: all.Len()}
		if c.Kind() == tree.TextNode || c.Kind() == tree.CDataNode {
			pc.have, pc.want = c.Data(), c.Data()
			texts = append(texts, len(pieces))
			all.WriteString(pc.have)
		}
		pieces = append(pieces, pc)
	}
	if all.String() != b.String() {
		return nil, false
	}
	// holding returns the index in pieces of the text node holding
	// the byte at offset at of all.
	holding := func(at int) (int, bool) {
		k := sort.Search(len(texts), func(k int) bool {
			p := &pieces[texts[k]]
			return p.start+len(p.have) > at
		})
		if k == len(texts) {
			return 0, false
		}
		return texts[k], true
	}
	// Apply the matches from the last, so earlier offsets hold: a
	// later match never starts in a node an earlier one ends before.
	for k := len(matches) - 1; k >= 0; k-- {
		m := matches[k]
		from := runAt[m.para][m.ks] + m.os
		to := runAt[m.para][m.ke] + m.oe
		i, ok1 := holding(from)
		j, ok2 := holding(to - 1)
		if !ok1 || !ok2 || j < i {
			return nil, false
		}
		for x := i + 1; x < j; x++ {
			if !droppable(pieces[x].n) {
				return nil, false
			}
		}
		// A match that merges runs drops the cp marker of the run it
		// ends in; what follows that run in the stored text (a
		// break, a field, the next paragraph) keeps that run's
		// format by the marker put back where the run ends.
		if m.ks != m.ke && needsMark(body, m) {
			var mark *tree.Node
			for x := j - 1; x > i && mark == nil; x-- {
				if pieces[x].n.Kind() == tree.ElementNode && pieces[x].n.Local() == vsd.ElemCharMark {
					mark = pieces[x].n
				}
			}
			end := runAt[m.para][m.ke] + len(body.Paras[m.para].Runs[m.ke].Text)
			if k+1 < len(matches) {
				next := matches[k+1]
				if runAt[next.para][next.ks]+next.os < end {
					return nil, false
				}
			}
			q, ok := holding(end - 1)
			if mark == nil || !ok || pieces[q].mark != nil {
				return nil, false
			}
			pieces[q].mark, pieces[q].tail = mark.Bytes(), len(pieces[q].want)-(end-pieces[q].start)
		}
		first, last := &pieces[i], &pieces[j]
		a, z := from-first.start, to-last.start
		if i == j {
			first.want = first.want[:a] + with + first.want[z:]
		} else {
			first.want = first.want[:a] + with
			last.want = last.want[z:]
			last.edits = true
			for x := i + 1; x < j; x++ {
				pieces[x].dropped = true
			}
		}
		first.edits = true
	}
	out := append([]byte(nil), stored.StartTag()...)
	for _, pc := range pieces {
		var b string
		switch {
		case pc.dropped:
			continue
		case !pc.edits:
			b = string(pc.n.Bytes())
		case pc.n.Kind() == tree.CDataNode:
			b = keepCDATA(pc.n.RawString(), pc.have, pc.want)
		default:
			b = keepRawText(pc.n.RawString(), pc.have, pc.want, xmlscan.EscapeText(pc.want))
		}
		if pc.mark != nil {
			var ok bool
			if b, ok = keepMark(b, pc.want, pc.mark, pc.tail, pc.n.Kind() == tree.CDataNode); !ok {
				return nil, false
			}
		}
		out = append(out, b...)
	}
	out = append(out, stored.EndTag()...)
	// The check: the edited element reads as the emitted one would
	// (the same paragraphs, runs and markers), else it is left to the
	// emitted form.
	nodes, err := tree.ParseFragment(out, map[string]string{stored.Prefix(): stored.Space()})
	if err != nil || len(nodes) != 1 {
		return nil, false
	}
	got, _ := text.Parse(nodes[0])
	if !sameBody(storedForm(got), storedForm(applyReplace(body, matches, with))) {
		return nil, false
	}
	return out, true
}

// needsMark reports whether the run after the run match m ends in,
// in body order (in its paragraph or the next one), is under that
// run's cp while the run m starts in is under another: dropping the
// marker of the end run would move that run's format too.
func needsMark(body text.Body, m replaceMatch) bool {
	runs := body.Paras[m.para].Runs
	cp := runs[m.ke].CP
	if runs[m.ks].CP == cp {
		return false
	}
	if m.ke+1 < len(runs) {
		return runs[m.ke+1].CP == cp
	}
	for _, p := range body.Paras[m.para+1:] {
		if len(p.Runs) > 0 {
			return p.Runs[0].CP == cp
		}
	}
	return false
}

// keepMark returns b, the stored bytes of a text node (a CDATA
// section when cdata) decoding to want, with mark inserted where tail
// bytes of want remain after it; a cut that falls inside a reference,
// or inside a CDATA section, reports false.
func keepMark(b, want string, mark []byte, tail int, cdata bool) (string, bool) {
	if tail == 0 {
		return b + string(mark), true
	}
	if cdata {
		return "", false
	}
	cut, ok := rawCut(b, want, len(want)-tail)
	if !ok {
		return "", false
	}
	return b[:cut] + string(mark) + b[cut:], true
}

// storedForm returns body as a Text element holding it reads back:
// without empty text runs (they store nothing), and with a last
// paragraph left with no runs dropped and the body marked terminated
// (its line feed is what stays of it).
func storedForm(body text.Body) text.Body {
	out := text.Body{Terminated: body.Terminated, Paras: make([]text.Para, 0, len(body.Paras))}
	for _, p := range body.Paras {
		q := text.Para{PP: p.PP}
		for _, r := range p.Runs {
			if !r.Br && r.Field < 0 && r.Ref == "" && r.Text == "" {
				continue
			}
			q.Runs = append(q.Runs, r)
		}
		out.Paras = append(out.Paras, q)
	}
	if n := len(out.Paras); n > 0 && len(out.Paras[n-1].Runs) == 0 && !out.Terminated {
		out.Paras = out.Paras[:n-1]
		out.Terminated = n > 1
	}
	return out
}

// droppable reports whether n, lying inside a match that crosses text
// nodes, can go with the replaced text: a text or CDATA node, a
// comment, a processing instruction, or a cp or tp marker of the Visio
// main namespace.
func droppable(n *tree.Node) bool {
	switch n.Kind() {
	case tree.TextNode, tree.CDataNode, tree.CommentNode, tree.PINode:
		return true
	case tree.ElementNode:
		return vsd.IsMain(n.Space()) && (n.Local() == vsd.ElemCharMark || n.Local() == vsd.ElemTabMark)
	}
	return false
}

// portableText reports whether eff, a master shape's Text, can be
// copied as stored into page shape node: it is in node's namespace,
// and neither it nor any element in it has a prefixed name or an
// attribute in a namespace other than xml's (which the page part
// might not declare), nor declares a namespace.
func portableText(eff, node *tree.Node) bool {
	if eff.Space() != node.Space() {
		return false
	}
	ok := true
	eff.Walk(func(n *tree.Node) bool {
		if !ok || n.Kind() != tree.ElementNode {
			return ok
		}
		if n.Prefix() != "" {
			ok = false
			return false
		}
		for name := range n.AttrNamesSeq() {
			if name == "xmlns" || (strings.Contains(name, ":") && !strings.HasPrefix(name, "xml:")) {
				ok = false
				return false
			}
		}
		return true
	})
	return ok
}

// keepCDATA returns the bytes of a CDATA node, stored as raw, whose
// text have becomes want: the common start and end of have and want
// stay in CDATA sections as stored, and only the text between them is
// written as escaped text. The section's own delimiters are cut from
// raw (whose content is have) and reused around each kept part.
func keepCDATA(raw, have, want string) string {
	if have == want {
		return raw
	}
	p, s := commonEnds(have, want)
	open := len(raw) - len(have) - 3
	opener, closer := raw[:open], raw[len(raw)-3:]
	var b strings.Builder
	if p > 0 {
		b.WriteString(raw[:open+p] + closer)
	}
	b.WriteString(xmlscan.EscapeText(want[p : len(want)-s]))
	if s > 0 {
		b.WriteString(opener + raw[open+len(have)-s:])
	}
	return b.String()
}

// keepRawText returns the bytes of a text node whose stored bytes raw
// decode to have and whose new decoded text is want: the stored bytes
// of the longest common start and end of have and want are kept, and
// only the text between them is escaped anew (xmlscan.EscapeText).
// When a cut cannot be placed on a boundary of raw (inside a
// reference), it returns fallback, the node as emitted.
func keepRawText(raw, have, want, fallback string) string {
	if have == want {
		return raw
	}
	p, s := commonEnds(have, want)
	start, ok := rawCut(raw, have, p)
	if !ok {
		return fallback
	}
	end, ok := rawCut(raw, have, len(have)-s)
	if !ok || end < start {
		return fallback
	}
	return raw[:start] + xmlscan.EscapeText(want[p:len(want)-s]) + raw[end:]
}

// commonEnds returns the lengths p and s of the longest common start
// and end of have and want, not overlapping in either and each ending
// on a rune boundary of both.
func commonEnds(have, want string) (p, s int) {
	for p < len(have) && p < len(want) && have[p] == want[p] {
		p++
	}
	for p > 0 && ((p < len(have) && !utf8.RuneStart(have[p])) || (p < len(want) && !utf8.RuneStart(want[p]))) {
		p--
	}
	for s < len(have)-p && s < len(want)-p && have[len(have)-1-s] == want[len(want)-1-s] {
		s++
	}
	for s > 0 && !utf8.RuneStart(have[len(have)-s]) {
		s--
	}
	return p, s
}

// rawCut returns the offset in raw (stored text bytes decoding to
// have) at which the decoded text splits as have[:at] and have[at:]:
// raw[:cut] decodes to the first and raw[cut:] to the second. It
// searches for the shortest prefix decoding to at least at bytes and
// checks the few offsets after it (a reference or CR LF is at most a
// dozen bytes), and reports false when none splits exactly.
func rawCut(raw, have string, at int) (int, bool) {
	if at == 0 {
		return 0, xmlscan.DecodeText(raw) == have
	}
	if at == len(have) {
		return len(raw), xmlscan.DecodeText(raw) == have
	}
	lo := sort.Search(len(raw)+1, func(l int) bool {
		return len(xmlscan.DecodeText(raw[:l])) >= at
	})
	for l := lo; l <= len(raw) && l <= lo+12; l++ {
		if xmlscan.DecodeText(raw[:l]) == have[:at] && xmlscan.DecodeText(raw[l:]) == have[at:] {
			return l, true
		}
	}
	return 0, false
}

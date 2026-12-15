package ops

import (
	"sort"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/vsdx/text"
)

// replaceInStored returns the Text element text.replace writes for a
// shape whose own stored Text is stored, of which body is the parse:
// the stored element with only the matched spans replaced by with,
// so its markers, its other text nodes and, inside a text node that
// changes, the stored bytes around each span (keepRawText) stay as
// stored: a CR LF, a character reference or an unescaped > elsewhere
// is not rewritten (hunt7 #8). It reports false, for the caller to
// emit the whole element, when stored is nil (the shape shows its
// master's text), a match covers two runs (the replace merges them),
// a match crosses from one text node to the next or lies in a CDATA
// section, or the stored text nodes do not spell body's text.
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
				b.WriteRune(' ')
			case run.Field < 0 && run.Ref == "":
				b.WriteString(run.Text)
			}
		}
	}
	if body.Terminated {
		b.WriteByte('\n')
	}
	type node struct {
		n     *tree.Node
		start int
		have  string
		want  string
		edits bool
	}
	var nodes []node
	var all strings.Builder
	for c := range stored.ChildrenSeq() {
		if c.Kind() == tree.TextNode || c.Kind() == tree.CDataNode {
			nodes = append(nodes, node{n: c, start: all.Len(), have: c.Data()})
			all.WriteString(c.Data())
		}
	}
	if all.String() != b.String() {
		return nil, false
	}
	for i := range nodes {
		nodes[i].want = nodes[i].have
	}
	// Apply the matches from the last, so earlier offsets hold.
	for k := len(matches) - 1; k >= 0; k-- {
		m := matches[k]
		if m.ks != m.ke {
			return nil, false
		}
		from := runAt[m.para][m.ks] + m.os
		to := runAt[m.para][m.ke] + m.oe
		i := sort.Search(len(nodes), func(i int) bool { return nodes[i].start+len(nodes[i].have) > from })
		if i == len(nodes) || to > nodes[i].start+len(nodes[i].have) || nodes[i].n.Kind() != tree.TextNode {
			return nil, false
		}
		nd := &nodes[i]
		a, z := from-nd.start, to-nd.start
		nd.want = nd.want[:a] + with + nd.want[z:]
		nd.edits = true
	}
	out := append([]byte(nil), stored.StartTag()...)
	j := 0
	for c := range stored.ChildrenSeq() {
		if j < len(nodes) && nodes[j].n == c {
			nd := nodes[j]
			j++
			if nd.edits {
				out = append(out, keepRawText(c.RawString(), nd.have, nd.want, xmlscan.EscapeText(nd.want))...)
				continue
			}
		}
		out = append(out, c.Bytes()...)
	}
	return append(out, stored.EndTag()...), true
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
	p := 0
	for p < len(have) && p < len(want) && have[p] == want[p] {
		p++
	}
	for p > 0 && ((p < len(have) && !utf8.RuneStart(have[p])) || (p < len(want) && !utf8.RuneStart(want[p]))) {
		p--
	}
	s := 0
	for s < len(have)-p && s < len(want)-p && have[len(have)-1-s] == want[len(want)-1-s] {
		s++
	}
	for s > 0 && !utf8.RuneStart(have[len(have)-s]) {
		s--
	}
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

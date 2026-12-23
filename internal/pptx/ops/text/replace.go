package text

import (
	"bytes"
	"errors"
	"fmt"
	"sort"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// Errors from text.replace.
var (
	// ErrNoMatch: the text was not found.
	ErrNoMatch = errors.New("text not found")
	// ErrManyMatches: the text was found more than once and all was not
	// set.
	ErrManyMatches = errors.New("text found more than once; give occurrence, or all to replace every one")
	// ErrCrossing: a match crosses a paragraph or line break, an
	// equation, a field, or content in mc:AlternateContent, which a
	// replacement in one run cannot keep.
	ErrCrossing = errors.New("match cannot be replaced in place")
)

// segment kinds in the searched text.
const (
	segRun = iota
	segBreak
	segPara
	segEq
)

// seg maps a byte range of the searched text to its source.
type seg struct {
	kind  int
	start int // byte offset in the searched text
	para  int // paragraph index
	item  int // item index in the paragraph (segRun, segBreak)
	n     int // length in bytes
}

// match is one occurrence, as (item, byte offset) of its first byte and
// of the byte after its last, within one paragraph.
type match struct {
	para           int
	ks, os, ke, oe int
}

// Replace returns the bytes for the range from body's first a:p to its
// last with every match of find replaced by with (all set), or the one
// match (all unset), and the number of matches. The text replacing a
// match goes in the run where the match starts, keeping that run's
// formatting; runs a match spans into are merged into it, keeping what
// follows the match in the last one. A line feed in with (or a carriage
// return and line feed) is a line break, a:br, which splits that run.
// Everything else keeps its bytes.
//
// It fails when find is empty, is not found, is found more than once
// without all or occurrence (which picks one match, counting from 1), or a match crosses a paragraph break, a line break, an
// equation (U+FFFC in the searched text), a field (a:fld, whose text
// PowerPoint regenerates) or content in mc:AlternateContent.
func Replace(body *tree.Node, find, with string, all bool, occurrence int) ([]byte, int, error) {
	if find == "" {
		return nil, 0, errors.New("empty find")
	}
	if i := xmlscan.InvalidCharAt(with); i >= 0 {
		return nil, 0, fmt.Errorf("character %U cannot be stored in XML", runeAt(with, i))
	}
	var paras []*tree.Node
	for _, c := range body.Elements() {
		if derive.Is(c, derive.DML, "p") {
			paras = append(paras, c)
		}
	}
	its := make([][]item, len(paras))
	eqs := placeholders(body)
	for pi, p := range paras {
		its[pi] = items(p, nil, eqs)
	}
	s, segs := searched(its, func(t string) string { return t })
	var ms []match
	for from := 0; from <= len(s); {
		i := strings.Index(s[from:], find)
		if i < 0 {
			break
		}
		a, z := from+i, from+i+len(find)
		m, err := locate(segs, its, a, z)
		if err != nil {
			return nil, 0, err
		}
		ms = append(ms, m)
		from = z
	}
	switch {
	case len(ms) == 0:
		return nil, 0, fmt.Errorf("%w: %q", ErrNoMatch, find)
	case occurrence > len(ms):
		return nil, len(ms), &OccurrenceError{Find: find, Matches: len(ms), Want: occurrence}
	case occurrence > 0:
		ms = ms[occurrence-1 : occurrence]
	case len(ms) > 1 && !all:
		return nil, len(ms), &ManyError{Find: find, Matches: len(ms)}
	}
	found := len(ms)
	byPara := map[int][]match{}
	for _, m := range ms {
		byPara[m.para] = append(byPara[m.para], m)
	}
	var out bytes.Buffer
	first, last := -1, -1
	kids := body.Children()
	for i, c := range kids {
		if derive.Is(c, derive.DML, "p") {
			if first < 0 {
				first = i
			}
			last = i
		}
	}
	pi := 0
	for _, c := range kids[first : last+1] {
		if !derive.Is(c, derive.DML, "p") {
			out.Write(c.Raw())
			continue
		}
		if m := byPara[pi]; m != nil {
			replacePara(&out, c, its[pi], m, with)
		} else {
			out.Write(c.Bytes())
		}
		pi++
	}
	return out.Bytes(), found, nil
}

// searched returns the text text.replace searches in paragraphs its, each
// run's text through fold, and the source of its bytes: a line feed
// between paragraphs, a vertical tab for a line break.
func searched(its [][]item, fold func(string) string) (string, []seg) {
	var sb strings.Builder
	var segs []seg
	for pi := range its {
		if pi > 0 {
			segs = append(segs, seg{kind: segPara, start: sb.Len(), para: pi, n: 1})
			sb.WriteByte('\n')
		}
		for k, it := range its[pi] {
			if it.run.Br {
				segs = append(segs, seg{kind: segBreak, start: sb.Len(), para: pi, item: k, n: 1})
				sb.WriteByte('\v')
				continue
			}
			if it.run.eq() {
				// U+FFFC, as in docx's selectable text: text either side
				// of an equation is not adjacent.
				segs = append(segs, seg{kind: segEq, start: sb.Len(), para: pi, item: k, n: len(string(objChar))})
				sb.WriteRune(objChar)
				continue
			}
			t := ""
			if it.text != nil {
				t = fold(it.text.Text())
			}
			segs = append(segs, seg{kind: segRun, start: sb.Len(), para: pi, item: k, n: len(t)})
			sb.WriteString(t)
		}
	}
	return sb.String(), segs
}

// ManyError is ErrManyMatches with the number of matches.
type ManyError struct {
	Find    string
	Matches int
}

// Error says how often the text occurs.
func (e *ManyError) Error() string {
	return fmt.Sprintf("%v: %q occurs %d times", ErrManyMatches, e.Find, e.Matches)
}

// Unwrap returns ErrManyMatches.
func (e *ManyError) Unwrap() error { return ErrManyMatches }

// OccurrenceError is ErrNoMatch for an occurrence past the last match.
type OccurrenceError struct {
	Find          string
	Matches, Want int
}

// Error says how often the text occurs and which occurrence was asked for.
func (e *OccurrenceError) Error() string {
	times := "times"
	if e.Matches == 1 {
		times = "time"
	}
	return fmt.Sprintf("%q occurs %d %s, so there is no occurrence %d", e.Find, e.Matches, times, e.Want)
}

// Unwrap returns ErrNoMatch.
func (e *OccurrenceError) Unwrap() error { return ErrNoMatch }

// locate maps the byte range [a, z) of the searched text to one
// paragraph's items, failing when it crosses what a replacement cannot.
func locate(segs []seg, its [][]item, a, z int) (match, error) {
	k := sort.Search(len(segs), func(i int) bool { return segs[i].start+segs[i].n > a })
	m := match{para: -1}
	for ; k < len(segs) && segs[k].start < z; k++ {
		sg := segs[k]
		if sg.n == 0 {
			continue // an empty run inside the match: merged away
		}
		switch sg.refused(its) {
		case RefusedParagraphBreak:
			return m, fmt.Errorf("%w: it crosses a paragraph break", ErrCrossing)
		case RefusedLineBreak:
			return m, fmt.Errorf("%w: it crosses a line break", ErrCrossing)
		case RefusedEquation:
			return m, fmt.Errorf("%w: it crosses an equation", ErrCrossing)
		case RefusedAlternateContent:
			return m, fmt.Errorf("%w: it touches content in mc:AlternateContent", ErrCrossing)
		case RefusedField:
			typ, _ := its[sg.para][sg.item].el.Attr("type")
			return m, fmt.Errorf("%w: it touches a field (a:fld type %q), whose text PowerPoint regenerates; select only text beside it", ErrCrossing, typ)
		}
		if m.para < 0 {
			m.para, m.ks, m.os = sg.para, sg.item, a-sg.start
		}
		m.ke, m.oe = sg.item, min(z, sg.start+sg.n)-sg.start
	}
	return m, nil
}

// replacePara writes paragraph p with the matches ms, in document order,
// replaced.
func replacePara(out *bytes.Buffer, p *tree.Node, its []item, ms []match, with string) {
	texts := make([]string, len(its))
	for i, it := range its {
		if it.text != nil {
			texts[i] = it.text.Text()
		}
	}
	withLines := strings.Split(strings.ReplaceAll(with, "\r\n", "\n"), "\n")
	changed := map[int][]string{} // the lines of a run rewritten
	removed := map[int]bool{}
	for j := 0; j < len(ms); {
		// The run the match starts in takes the text up to the next match
		// that starts in another run than this one ends in.
		run := ms[j].ks
		var lines []string
		var b strings.Builder
		b.WriteString(texts[run][:ms[j].os])
		for {
			m := ms[j]
			for i, s := range withLines {
				if i > 0 {
					lines = append(lines, b.String())
					b.Reset()
				}
				b.WriteString(s)
			}
			for k := m.ks + 1; k <= m.ke; k++ {
				removed[k] = true
			}
			j++
			if j == len(ms) || ms[j].ks != m.ke {
				b.WriteString(texts[m.ke][m.oe:])
				break
			}
			b.WriteString(texts[m.ke][m.oe:ms[j].os])
		}
		changed[run] = append(lines, b.String())
	}
	idx := map[*tree.Node]int{}
	for i, it := range its {
		idx[it.el] = i
	}
	out.Write(p.StartTag())
	for _, c := range p.Children() {
		i, isItem := idx[c]
		switch {
		case !isItem:
			out.Write(c.Raw())
		case removed[i]:
		case changed[i] != nil:
			writeRunLines(out, c, its[i].text, changed[i])
		default:
			out.Write(c.Bytes())
		}
	}
	out.Write(p.EndTag())
}

// writeRunLines writes run r, whose a:t is t, once for each of lines, with
// that line as its text, and a line break with the run's a:rPr (a:br)
// between two lines. An empty line of several needs no run.
func writeRunLines(out *bytes.Buffer, r, t *tree.Node, lines []string) {
	for i, s := range lines {
		if i > 0 {
			writeBreak(out, r)
		}
		if s != "" || len(lines) == 1 {
			writeRunText(out, r, t, s)
		}
	}
}

// writeBreak writes a line break with the formatting of run r: its a:rPr,
// and the namespaces r declares, which that may use.
func writeBreak(out *bytes.Buffer, r *tree.Node) {
	var ns []tree.Attribute
	for _, a := range r.Attrs() {
		if a.Name == "xmlns" || strings.HasPrefix(a.Name, "xmlns:") {
			ns = append(ns, a)
		}
	}
	var rpr []byte
	if n := derive.Child(r, derive.DML, "rPr"); n != nil {
		rpr = n.Raw()
	}
	writeElem(out, strings.TrimSuffix(r.Name(), "r")+"br", ns, rpr)
}

// writeRunText writes run r with the text of its a:t t replaced.
func writeRunText(out *bytes.Buffer, r, t *tree.Node, s string) {
	out.Write(r.StartTag())
	for _, c := range r.Children() {
		if c != t {
			out.Write(c.Raw())
			continue
		}
		writeElem(out, t.Name(), t.Attrs(), tree.EscapeText(s))
	}
	out.Write(r.EndTag())
}

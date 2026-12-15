package apply

import (
	stdhtml "html"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// insertFormatFiles is how many corpus documents
// TestInsertFormatCorpus edits, in walk order.
const insertFormatFiles = 150

// insertFormatWord is the text TestInsertFormatCorpus inserts.
const insertFormatWord = "Qzxv"

// markupToken matches a tag of read's markup (end mark, name,
// attributes) or the text between tags.
var markupToken = regexp.MustCompile(`<(/?)([a-z][a-z0-9]*)([^>]*)>|[^<]+`)

// structural matches the attributes of read's markup that mark a tab or
// a break, not formatting.
var structural = regexp.MustCompile(` data-(?:tab|break)="[^"]*"`)

// shownChar is a character of read's markup of a paragraph with the
// formatting read shows on it: the elements around it but the paragraph,
// links and revisions, with their attributes. odd is set inside a
// placeholder (an element with a data-ref or data-field) or a tracked
// insertion, where text inserted beside it takes no formatting from it;
// deleted inside a tracked deletion.
type shownChar struct {
	r            rune
	format       string
	odd, deleted bool
}

// shownChars lists the characters of el, read's markup of one paragraph,
// with the formatting read shows on each.
func shownChars(el string) []shownChar {
	type open struct{ name, attrs string }
	var stack []open
	var out []shownChar
	for _, m := range markupToken.FindAllStringSubmatch(el, -1) {
		if m[2] == "" {
			text := stdhtml.UnescapeString(m[0])
			var format strings.Builder
			c := shownChar{}
			for i, o := range stack {
				switch {
				case i == 0:
				case o.name == "del":
					c.deleted = true
				case o.name == "ins":
					c.odd = true
				case o.name == "a", o.name == "":
				default:
					if strings.Contains(o.attrs, "data-ref=") || strings.Contains(o.attrs, "data-field=") {
						c.odd = true
					}
					format.WriteString("<" + o.name + o.attrs + ">")
				}
			}
			c.format = format.String()
			for _, r := range text {
				c.r = r
				out = append(out, c)
			}
			continue
		}
		name, attrs := m[2], structural.ReplaceAllString(strings.TrimSuffix(m[3], "/"), "")
		switch {
		case m[1] == "/":
			if n := len(stack); n > 0 {
				stack = stack[:n-1]
			}
		case name == "br" || name == "img" || strings.HasSuffix(m[3], "/"):
		case name == "span" && strings.TrimSpace(attrs) == "":
			// A tab's or break's own span: no formatting.
			stack = append(stack, open{"", ""})
		default:
			stack = append(stack, open{name, attrs})
		}
	}
	return out
}

// insertFormatCase is one insertion point TestInsertFormatCorpus tries
// in every paragraph: its operation for the paragraph's characters
// (ok false when it has none to try), and whether the formatting to
// match is the character after the new text (else the one before).
type insertFormatCase struct {
	name  string
	op    func(id string, cs []shownChar) (string, bool)
	after bool
}

// insertFormatCases insert at a paragraph's start, after its middle
// character and at its end.
var insertFormatCases = []insertFormatCase{
	{"start", func(id string, _ []shownChar) (string, bool) {
		return `{"op":"text.insert","at":"` + id + `","position":"before","with":"` + insertFormatWord + `"}`, true
	}, true},
	{"middle", func(id string, cs []shownChar) (string, bool) {
		var live []shownChar
		for _, c := range cs {
			if !c.deleted {
				live = append(live, c)
			}
		}
		m := len(live) / 2
		if m >= len(live) || live[m].odd {
			return "", false
		}
		n := 0
		for _, c := range live[:m+1] {
			if c.r == live[m].r {
				n++
			}
		}
		return `{"op":"text.insert","at":"` + id + `","position":"after","select":` + jsonString(string(live[m].r)) +
			`,"occurrence":` + strconv.Itoa(n) + `,"with":"` + insertFormatWord + `"}`, true
	}, false},
	{"end", func(id string, _ []shownChar) (string, bool) {
		return `{"op":"text.insert","at":"` + id + `","position":"after","with":"` + insertFormatWord + `"}`, true
	}, false},
}

// insertFormatCounts is what TestInsertFormatCorpus found for one
// insertion point on one document: paragraphs tried, applied, compared
// (the new text found with a neighbour to compare), and the mismatches,
// each "id: new format != neighbour format".
type insertFormatCounts struct {
	Tried, Applied, Compared int
	Mismatch                 []string
}

// TestInsertFormatCorpus (DOCX_CORPUS) inserts a word with text.insert
// at the start, after the middle character and at the end of every
// paragraph of the first corpus documents, directly, one plan per
// document and point (dropping the operations refused for their
// target): the formatting read shows on the new word must be the one it
// shows on the text before it, or after it at the paragraph's start,
// unless that text is a placeholder's or a tracked insertion's. It
// counts the comparisons; a mismatch fails.
func TestInsertFormatCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	paths = paths[:min(len(paths), insertFormatFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *[3]insertFormatCounts) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: the corpus the caller named
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return // not a document read takes (an encrypted file)
		}
		_, els := paragraphElements(readMarkup(t, f.Path))
		ids := markupIDs(t, f.Path)
		for k, c := range insertFormatCases {
			ops := map[string]string{}
			var sent []string
			for _, id := range ids {
				cs := shownChars(els[id])
				if slices.ContainsFunc(cs, func(c shownChar) bool { return strings.ContainsRune(insertFormatWord, c.r) }) {
					continue
				}
				if op, ok := c.op(id, cs); ok && len(cs) > 0 {
					ops[id] = op
					sent = append(sent, id)
				}
			}
			o[k].Tried = len(sent)
			out, changed, _ := applyOpsDropping(t, f.Path, laws.Direct, sent, func(id string) string { return ops[id] }, true)
			if out == "" {
				continue
			}
			o[k].Applied = len(changed)
			_, after := paragraphElements(readMarkup(t, out))
			for _, id := range sent {
				if !changed[id] {
					continue
				}
				cs := shownChars(after[id])
				var text strings.Builder
				for _, ch := range cs {
					text.WriteRune(ch.r)
				}
				at := strings.Index(text.String(), insertFormatWord)
				if at < 0 {
					t.Errorf("%s %s: %q not in %s", c.name, id, insertFormatWord, after[id])
					continue
				}
				at = len([]rune(text.String()[:at]))
				word := cs[at]
				step, i := -1, at-1
				if c.after {
					step, i = 1, at+len(insertFormatWord)
				}
				for i >= 0 && i < len(cs) && cs[i].deleted {
					i += step
				}
				if i < 0 || i >= len(cs) || cs[i].odd || word.odd {
					continue
				}
				o[k].Compared++
				if word.format != cs[i].format {
					o[k].Mismatch = append(o[k].Mismatch, id+": "+word.format+" != "+cs[i].format)
					t.Errorf("%s %s: new text %q, beside %q\n%s", c.name, id, word.format, cs[i].format, after[id])
				}
			}
		}
	})
	for k, c := range insertFormatCases {
		var n insertFormatCounts
		for _, r := range results {
			v := r.Value[k]
			n.Tried += v.Tried
			n.Applied += v.Applied
			n.Compared += v.Compared
			for _, m := range v.Mismatch {
				n.Mismatch = append(n.Mismatch, r.Name+" "+m)
			}
		}
		t.Logf("%s: %d documents, %d paragraphs tried, %d applied, %d compared, %d mismatched", c.name, len(results), n.Tried, n.Applied, n.Compared, len(n.Mismatch))
		for _, m := range n.Mismatch {
			t.Logf("  %s", m)
		}
	}
}

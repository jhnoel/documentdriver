package singlebinary

import (
	"fmt"
	"regexp"
	"sort"
	"strings"
	"testing"
)

// rewrite is one intended difference: how the new program's output is
// put back into the old one's words. find matches new text and old
// replaces it ("$f" is the format, "${1}" a group); only the streams and cases that
// still differ after the rewrites before it reach it.
type rewrite struct {
	kind string
	find func(format string) *regexp.Regexp
	old  string
}

// lit is a find for text in which %f stands for the format.
func lit(text string) func(string) *regexp.Regexp {
	return func(f string) *regexp.Regexp {
		return regexp.MustCompile(regexp.QuoteMeta(strings.ReplaceAll(text, "%f", f)))
	}
}

// pattern is lit for a regular expression.
func pattern(text string) func(string) *regexp.Regexp {
	return func(f string) *regexp.Regexp {
		return regexp.MustCompile(strings.ReplaceAll(text, "%f", f))
	}
}

// rewrites are the intended differences of design section 5 and the
// message wording of section 8, in the order they are taken out. Nothing
// else may differ.
var rewrites = []rewrite{
	{"format key, compact", pattern(`\A\{"format":"%f",`), `{`},
	{"format key, --pretty", pattern(`\A\{\n  "format": "%f",\n`), "{\n"},
	{"--version object", pattern(`\A\{"tool":"documentdriver","version":"9\.9\.9","contract":1,"formats":\["docx","pptx","vsdx","xlsx"\]\}\n\z`),
		`{"tool":"$f","version":"9.9.9","contract":1}` + "\n"},
	{"command spelling", pattern(`documentdriver (docx|pptx|xlsx|vsdx) `), "${1} "},
	{"usage message names the command in words", pattern(`("code":"usage",(?:"path":"[^"]*",)?"message":")%f [a-z]+: `), "${1}"},
	{"usage message: the format has no such command", pattern(`("code":"usage","message":")%f has no command ([^"]*)"`), `${1}unknown command \"${2}\""`},
	{"detail: what the package states it is instead", pattern(`,"detail":"the package states its main part is an? [A-Za-z -]+ \((?:docx|pptx|xlsx|vsdx)\)"`), ""},
	{"field text without a format's name (pptx slide.add layout)", lit("A slide layout as read lists it,"), "A slide layout as pptx read lists it,"},
	{"field text without a format's name (vsdx text_block)", lit("only behind the letters and opaque (help render)."), "only behind the letters and opaque (vsdx help render)."},
}

// normalise takes the intended differences out of the new program's
// text, counting how often each was found, and returns the old wording.
func normalise(format, text string, counts map[string]int) string {
	for _, r := range rewrites {
		re := r.find(format)
		n := len(re.FindAllStringIndex(text, -1))
		if n == 0 {
			continue
		}
		counts[r.kind] += n
		text = re.ReplaceAllString(text, strings.ReplaceAll(r.old, "$f", format))
	}
	return text
}

// firstDifference describes where a and b part, with some text of each.
func firstDifference(a, b string) string {
	i := 0
	for i < len(a) && i < len(b) && a[i] == b[i] {
		i++
	}
	from := max(0, i-60)
	cut := func(s string) string { return s[min(from, len(s)):min(len(s), i+160)] }
	return fmt.Sprintf("at byte %d:\n    old %q\n    new %q", i, cut(a), cut(b))
}

// table renders counts as lines, largest first.
func table(counts map[string]int) string {
	keys := make([]string, 0, len(counts))
	for k := range counts {
		keys = append(keys, k)
	}
	sort.Slice(keys, func(i, j int) bool {
		if counts[keys[i]] != counts[keys[j]] {
			return counts[keys[i]] > counts[keys[j]]
		}
		return keys[i] < keys[j]
	})
	var b strings.Builder
	for _, k := range keys {
		fmt.Fprintf(&b, "  %8d  %s\n", counts[k], k)
	}
	return b.String()
}

// TestNormalise: the rewrites take out what they name and nothing else,
// so an unintended difference cannot hide behind them.
func TestNormalise(t *testing.T) {
	for _, c := range []struct{ in, want string }{
		{`{"format":"docx","base":"x"}`, `{"base":"x"}`},
		{"{\n  \"format\": \"docx\",\n  \"base\": 1}", "{\n  \"base\": 1}"},
		{`{"format":"xlsx","base":"x"}`, `{"format":"xlsx","base":"x"}`},
		{`{"base":"x","format":"docx"}`, `{"base":"x","format":"docx"}`},
		{"run `documentdriver docx help ops`", "run `docx help ops`"},
		{"run `documentdriver xlsx help ops`", "run `xlsx help ops`"},
		{`{"errors":[{"code":"usage","path":"--x","message":"docx read: unknown flag --x"}]}`, `{"errors":[{"code":"usage","path":"--x","message":"unknown flag --x"}]}`},
		{`{"errors":[{"code":"io","message":"docx read: x"}]}`, `{"errors":[{"code":"io","message":"docx read: x"}]}`},
	} {
		if got := normalise("docx", c.in, map[string]int{}); got != c.want {
			t.Errorf("normalise(%q) = %q, want %q", c.in, got, c.want)
		}
	}
}

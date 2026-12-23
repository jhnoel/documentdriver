package cli

import (
	"cmp"
	"fmt"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// nearMost is how many names a hint suggests, and nearLongest the longest
// name one is looked for.
const (
	nearMost    = 6
	nearLongest = 64
)

// How alike two words are, in thousandths: the same; the same thing by
// another name, or spelt almost the same; one that may stand for the other.
const (
	wordSame = 1000
	wordNear = 750
	wordWeak = 500
)

// synonyms are words that name the same thing or act in one format or
// another, and related those that may. They only choose what a hint
// suggests: no name is taken for another.
var (
	synonyms = [][]string{
		{"add", "insert", "create", "new"},
		{"remove", "delete"},
		{"copy", "clone", "duplicate"},
		{"resolve", "resolved", "done", "status"},
		{"shape", "connector", "picture", "box", "object"},
		{"data", "property", "prop"},
		{"range", "cell"},
		{"size", "resize", "orientation", "setup", "set"},
		{"style", "format"},
		{"move", "reorder", "order"},
		{"change", "replace"},
		{"cf", "cond", "conditional"},
		{"note", "speaker"},
		{"view", "show", "open", "read", "render"},
	}
	related = [][]string{{"add", "set"}, {"style", "format", "set"}, {"change", "replace", "set"}}
)

// Near returns the names that someone who wrote name may have meant, the
// most like it first, and with the best every one that is about as near.
// Names are compared word by word: a word counts for more the fewer names
// have it, and may be part of a longer one.
func Near(name string, names []string) []string {
	if len(name) > nearLongest {
		return nil
	}
	asked := words(name)
	split := make([][]string, len(names))
	count := map[string]int{}
	for i, n := range names {
		split[i] = words(n)
		for _, w := range split[i] {
			count[w]++
		}
	}
	weight := func(w string) int { return 2520 / (count[w] + 4) }
	type candidate struct {
		name string
		// score is how much of both names is in the other one, covered how
		// much of the name asked for is in this one, in thousandths.
		score, covered, distance int
	}
	var all []candidate
	// best has the highest score, and covered is the most of any.
	best, covered := candidate{}, 0
	for i, n := range names {
		total, held, inThis := 0, 0, 0
		for _, w := range split[i] {
			most := 0
			for _, a := range asked {
				of, _ := alike(a, w)
				most = max(most, of)
			}
			total += weight(w)
			held += weight(w) * most
		}
		askedTotal := 0
		for _, a := range asked {
			most, parts := 0, 0
			for _, w := range split[i] {
				whole, part := alike(a, w)
				if part == whole {
					most = max(most, part)
				} else {
					parts += part
				}
			}
			askedTotal += weight(a)
			inThis += weight(a) * max(most, min(parts, wordSame))
		}
		if askedTotal == 0 || inThis == 0 {
			continue
		}
		c := candidate{n, (held + inThis) / (total + askedTotal), inThis / askedTotal, distance(name, n)}
		if c.score > best.score || c.score == best.score && c.covered > best.covered {
			best = c
		}
		covered = max(covered, c.covered)
		all = append(all, c)
	}
	// About as near are those with almost the best one's score, and those
	// with as much of the name asked for, of which nothing says which was
	// meant.
	like := func(c candidate) bool {
		return best.score >= 300 && (c.score*100 >= best.score*85 || c.score*100 >= best.score*70 && c.covered >= best.covered)
	}
	if len(asked) == 1 {
		like = func(c candidate) bool { return covered >= wordWeak && c.covered*100 >= covered*85 }
	}
	all = slices.DeleteFunc(all, func(c candidate) bool { return !like(c) })
	slices.SortFunc(all, func(a, b candidate) int {
		return cmp.Or(b.score-a.score, a.distance-b.distance, strings.Compare(a.name, b.name))
	})
	var found []string
	for _, c := range all[:min(len(all), nearMost)] {
		found = append(found, c.name)
	}
	return found
}

// words returns the words of a name in lower case, without the s of a
// plural: they end at a dot, a line, a blank or before a capital letter.
func words(name string) []string {
	var found []string
	start := 0
	end := func(i int) {
		if w := ascii.Lower(name[start:i]); w != "" {
			if len(w) > 3 && w[len(w)-1] == 's' && w[len(w)-2] != 's' && w[len(w)-2] != 'u' {
				w = w[:len(w)-1]
			}
			found = append(found, w)
		}
	}
	for i := range len(name) {
		switch c := name[i]; {
		case strings.IndexByte("._- ", c) >= 0:
			end(i)
			start = i + 1
		case 'A' <= c && c <= 'Z' && i > start && 'a' <= name[i-1] && name[i-1] <= 'z':
			end(i)
			start = i
		}
	}
	end(len(name))
	return found
}

// alike says how much a word that was asked for and the word w of a name
// are the same: of w, and of the word asked for, which may hold more.
func alike(asked, w string) (of, ofAsked int) {
	both := func(sets [][]string) bool {
		return slices.ContainsFunc(sets, func(s []string) bool { return slices.Contains(s, asked) && slices.Contains(s, w) })
	}
	switch {
	case asked == w:
		return wordSame, wordSame
	case both(synonyms):
		return wordNear, wordNear
	case both(related):
		return wordWeak, wordWeak
	case slices.ContainsFunc(synonyms, func(s []string) bool { return slices.Contains(s, asked) }):
		return 0, 0
	case len(w) >= 4 && strings.Contains(asked, w):
		return wordSame, wordSame * len(w) / len(asked)
	case len(asked) >= 3 && strings.HasPrefix(w, asked):
		return wordSame, wordSame
	case asked != "" && w != "" && asked[0] == w[0] && distance(asked, w) <= min(len(asked), len(w))/4:
		return wordNear, wordNear
	}
	return 0, 0
}

// distance is how many bytes to add, remove or change to make b of a.
func distance(a, b string) int {
	row := make([]int, len(b)+1)
	for j := range row {
		row[j] = j
	}
	for i := range len(a) {
		diagonal := row[0]
		row[0] = i + 1
		for j := range len(b) {
			d := diagonal
			if a[i] != b[j] {
				d = 1 + min(diagonal, row[j], row[j+1])
			}
			diagonal, row[j+1] = row[j+1], d
		}
	}
	return row[len(b)]
}

// didYouMean asks about the names near to name, "" when there are none.
func didYouMean(name string, names []string) string {
	near := Near(name, names)
	if len(near) == 0 {
		return ""
	}
	last := len(near) - 1
	list := near[last]
	if last > 0 {
		list = strings.Join(near[:last], ", ") + " or " + list
	}
	return "did you mean " + list + "? "
}

// opsHint is the hint for a name that is no operation of the format tool:
// the near ones, and where all are listed.
func opsHint(tool, name string, names []string) string {
	return didYouMean(name, names) + listHint(tool)
}

// listHint says where the operations of the format tool are listed.
func listHint(tool string) string { return "run `" + Spell(tool, "help ops") + "` for the list" }

// fieldHint is the hint for a help topic that is a field of a plan: the
// first operations that have it and how many more, "" when none has.
func fieldHint(tool, name string, docs []OpDoc) string {
	var with []string
	for _, d := range docs {
		if hasField(d.Fields, name) {
			with = append(with, d.Name)
		}
	}
	if len(with) == 0 {
		return ""
	}
	of := strings.Join(with[:min(len(with), 3)], ", ")
	if more := len(with) - 3; more > 0 {
		of += fmt.Sprintf(" and %d more", more)
	}
	return name + " is a field of " + of + ": run `" + Spell(tool, "help <operation>") + "`"
}

// nearField is the first field of an operation whose name has the words of
// name (`from_glue` for glue or fromGlue), "" for none.
func nearField(name string, docs []OpDoc) string {
	asked := words(name)
	for _, d := range docs {
		for _, f := range d.Fields {
			of := words(f.Name)
			missing := slices.ContainsFunc(asked, func(w string) bool { return !slices.Contains(of, w) })
			if len(asked) != 0 && !missing || strings.Join(of, "") == ascii.Lower(name) {
				return f.Name
			}
		}
	}
	return ""
}

// hasField reports whether name is one of the fields or a field of their
// objects, by its path (`line.color`) or by its own name (`color`).
func hasField(fields []FieldDoc, name string) bool {
	return slices.ContainsFunc(fields, func(f FieldDoc) bool {
		return f.Name == name || f.Name[strings.LastIndexByte(f.Name, '.')+1:] == name || hasField(f.Fields, name)
	})
}

// near is didYouMean for a fault of a plan. Only the first ones ask: a
// plan may have any number of them.
func (d *Decoder) near(name string, names []string) string {
	if len(d.errs) >= 100 {
		return ""
	}
	return didYouMean(name, names)
}

// FieldsHint is the hint for a name that is no field of an object: the
// near ones, and all that the object has.
func (d *Decoder) FieldsHint(name string, fields ...string) string {
	return d.near(name, fields) + "fields: " + strings.Join(fields, ", ")
}

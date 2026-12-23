package cli

import (
	"slices"
	"strings"
)

// nearMost is how many names a hint suggests, and nearLongest the longest
// name one is looked for.
const (
	nearMost    = 6
	nearLongest = 64
)

// Near returns the operations of names that someone who wrote name may have
// meant, the most like it first: those on the same thing (comment.* for
// comment.resolve, and row.* for rows.insert); or else those spelt almost
// the same; or else those that do the same to another thing (object.add
// for shape.add).
func Near(name string, names []string) []string {
	if len(name) > nearLongest {
		return nil
	}
	thing, verb, _ := strings.Cut(name, ".")
	thing = strings.TrimSuffix(thing, "s")
	for _, like := range []func(n string) bool{
		func(n string) bool { t, _, _ := strings.Cut(n, "."); return t == thing },
		func(n string) bool {
			most := len(name) / 4
			return max(len(name)-len(n), len(n)-len(name)) <= most && distance(name, n) <= most
		},
		func(n string) bool { _, v, _ := strings.Cut(n, "."); return v == verb },
	} {
		var found []string
		for _, n := range names {
			if like(n) {
				found = append(found, n)
			}
		}
		if len(found) != 0 {
			slices.SortStableFunc(found, func(a, b string) int { return distance(name, a) - distance(name, b) })
			return found[:min(len(found), nearMost)]
		}
	}
	return nil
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

// opsHint is the hint for a name that is no operation of the format tool:
// the near ones, and where all are listed.
func opsHint(tool, name string, names []string) string {
	hint := "run `" + Spell(tool, "help ops") + "` for the list"
	near := Near(name, names)
	if len(near) == 0 {
		return hint
	}
	last := len(near) - 1
	list := near[last]
	if last > 0 {
		list = strings.Join(near[:last], ", ") + " or " + list
	}
	return "did you mean " + list + "? " + hint
}

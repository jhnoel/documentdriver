package cli

import (
	"strconv"
	"strings"
)

// existMost is how many addresses a hint lists.
const existMost = 20

// Exist is the hint of an address that is not in a file: the addresses of
// that kind (kind is a plural, "pages") that are, the first existMost of
// them and how many there are.
func Exist(kind string, ids []string) string {
	switch n := len(ids); {
	case n == 0:
		return "the file has no " + kind
	case n > existMost:
		return kind + " of the file: " + strings.Join(ids[:existMost], ", ") + ", ... (" + strconv.Itoa(n) + " in all)"
	default:
		return kind + " of the file: " + strings.Join(ids, ", ")
	}
}

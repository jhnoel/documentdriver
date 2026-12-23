package show

import "encoding/json"

// isNumber reports whether s is a number as JSON writes one, so that the
// stored text can stand in a view as it is: 075000, +3, .5, Inf and 0x10
// are not.
func isNumber(s string) bool {
	return s != "" && (s[0] == '-' || s[0] >= '0' && s[0] <= '9') && json.Valid([]byte(s))
}

package formula

import "unicode/utf8"

// maxGroupText bounds the characters DecideShared reads for one shared
// group: the length of the master's text times the number of members,
// each of which reads the whole text.
const maxGroupText = 50_000_000

// shortText is a length whose groups are never refused: such a formula
// may fill a whole column.
const shortText = 255

// checkGroupSize refuses (*Refusal) shared group g when its text over its
// members cells is longer than maxGroupText and more than shortText in each.
func checkGroupSize(g Group, members int) error {
	n := utf8.RuneCountInString(g.Text)
	if n <= shortText || n <= maxGroupText/members {
		return nil
	}
	return refuse(0, "the shared formula at %s has %d characters in each of %d cells, more than 50,000,000 in all", g.Master, n, members)
}

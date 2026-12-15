// Package xmlchartest holds the characters every check of text bound
// for XML is tested on, so that each caller of xmlscan.InvalidCharAt
// and xmlscan.IsXMLChar (the tokenizer, the tree's setters, the
// formats' field and HTML checks, the read and render filters) is held
// to one set: a check with its own copy of the class fails its row.
package xmlchartest

// Row is one character and whether XML 1.0 can store it.
type Row struct {
	R  rune
	OK bool
}

// Rows returns every C0 control (tab, line feed and carriage return
// stored, the rest refused), U+FFFE and U+FFFF (refused), and stored
// characters at the edges of the class: U+0020, DEL, NEL (U+0085),
// U+D7FF, U+E000, U+FFFD, and astral U+10000, U+1F600 and U+10FFFF.
func Rows() []Row {
	var rows []Row
	for r := range rune(0x20) {
		rows = append(rows, Row{r, r == '\t' || r == '\n' || r == '\r'})
	}
	rows = append(rows, Row{0xFFFE, false}, Row{0xFFFF, false})
	for _, r := range []rune{0x20, 0x7F, 0x85, 0xD7FF, 0xE000, 0xFFFD, 0x10000, 0x1F600, 0x10FFFF} {
		rows = append(rows, Row{r, true})
	}
	return rows
}

// Text returns r between two letters, so that a check is seen to find
// the character inside a string, not only at its ends.
func Text(r rune) string { return "a" + string(r) + "b" }

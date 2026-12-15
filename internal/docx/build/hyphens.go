package build

import (
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// HyphenChars are the characters read shows for Word's hyphen elements:
// U+00AD for a w:softHyphen (an optional hyphen) and U+2011 for a
// w:noBreakHyphen, as the selectable text counts them.
const HyphenChars = "\u00ad\u2011"

// HyphenElement returns the run content element Word stores for hyphen
// character r (one of HyphenChars), and whether r is one: Word never
// keeps these characters inside a w:t.
func HyphenElement(r rune) (string, bool) {
	switch r {
	case '\u00ad':
		return `<w:softHyphen/>`, true
	case '\u2011':
		return `<w:noBreakHyphen/>`, true
	}
	return "", false
}

// addText places text as the content of run, at its end: a w:t for each
// stretch of characters and, for each of HyphenChars, the element Word
// stores for it (HyphenElement).
func (b *builder) addText(run *tree.Node, text string) error {
	for text != "" {
		i := strings.IndexAny(text, HyphenChars)
		if i < 0 {
			i = len(text)
		}
		var frags []string
		if i > 0 {
			frags = append(frags, textElement(text[:i]))
		}
		text = text[i:]
		if text != "" {
			r, n := utf8.DecodeRuneInString(text)
			e, _ := HyphenElement(r)
			frags = append(frags, e)
			text = text[n:]
		}
		for _, f := range frags {
			n, err := b.elem(run, f)
			if err != nil {
				return err
			}
			if err := b.h.PlaceAt(run, n, nil); err != nil {
				return err
			}
		}
	}
	return nil
}

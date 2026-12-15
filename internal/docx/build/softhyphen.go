package build

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// softHyphen is the character read shows for a w:softHyphen (an
// optional hyphen): U+00AD, as the selectable text counts it.
const softHyphen = "\u00ad"

// addText places text as the content of run, at its end: a w:t for each
// stretch of characters and a w:softHyphen for each U+00AD, as Word
// stores an optional hyphen (never the character inside a w:t).
func (b *builder) addText(run *tree.Node, text string) error {
	for {
		s, rest, found := strings.Cut(text, softHyphen)
		frags := []string{}
		if s != "" {
			frags = append(frags, textElement(s))
		}
		if found {
			frags = append(frags, `<w:softHyphen/>`)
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
		if !found {
			return nil
		}
		text = rest
	}
}

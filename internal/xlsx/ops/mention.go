package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// mayMention is the prefilter of the reference scans: whether xml, markup
// as stored, holds one of names, ignoring case, with its character
// references decoded.
func mayMention(xml string, names ...string) bool {
	folded := casefold.Simple(xmlscan.DecodeText(xml))
	for _, n := range names {
		if strings.Contains(folded, casefold.Simple(n)) {
			return true
		}
	}
	return false
}

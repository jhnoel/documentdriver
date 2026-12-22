package sheet

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// thresholdText returns the val attribute of t, a start tag of xml, when
// t is a cfvo (a threshold of a colour scale, data bar or icon set) whose
// val can hold a formula: any type but min and max, and a val with more
// than the characters of a plain number.
func thresholdText(xml string, t xmlscan.Token) (xmlscan.Attr, bool) {
	if t.Local(xml) != "cfvo" {
		return xmlscan.Attr{}, false
	}
	if a, ok := xmlscan.FindAttr(xml, t, "type"); ok {
		if typ := a.Value(xml); typ == "min" || typ == "max" {
			return xmlscan.Attr{}, false
		}
	}
	a, ok := xmlscan.FindAttr(xml, t, "val")
	return a, ok && strings.Trim(a.Value(xml), "0123456789.,+-% ") != ""
}

// EscapeFormula returns text escaped to replace the formula text that
// FormulaTexts gave at xml[start:]: as element text after a tag, comment
// or CDATA section and in place of a CDATA section, else as the value of
// the attribute whose quote is before it.
func EscapeFormula(xml string, start int, text string) string {
	if before := xml[start-1]; before != '>' && xml[start] != '<' {
		return xmlscan.EscapeAttr(text, before)
	}
	return xmlscan.EscapeText(text)
}

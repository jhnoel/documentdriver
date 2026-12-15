package sheet

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// ExtLstFormulas walks an extLst element's markup (xml) and passes the
// text of every element whose local name is f, decoded (a CDATA
// section's content as it is), to fn; where fn returns other text, an
// edit replacing that text node with it escaped is returned. fn's error
// stops the walk and is returned. Errors: markup xmlscan cannot lex and
// unbalanced tags.
func ExtLstFormulas(xml string, fn func(text string) (string, error)) ([]xmlscan.Edit, error) {
	var edits []xmlscan.Edit
	var stack []string // element names, for balance
	inF := 0           // depth of the innermost open f element, 0 for none
	for i := 0; i < len(xml); {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return nil, err
		}
		switch t.Kind {
		case xmlscan.StartTag:
			stack = append(stack, t.Name(xml))
			if t.Local(xml) == "f" {
				inF = len(stack)
			}
		case xmlscan.EndTag:
			if len(stack) == 0 || stack[len(stack)-1] != t.Name(xml) {
				return nil, fmt.Errorf("extLst: mismatched tag")
			}
			if inF == len(stack) {
				inF = 0
			}
			stack = stack[:len(stack)-1]
		case xmlscan.Text, xmlscan.CData:
			if inF != 0 && inF == len(stack) {
				text := xml[t.Start:t.End]
				if t.Kind == xmlscan.CData {
					text = text[9 : len(text)-3]
				} else {
					text = xmlscan.DecodeText(text)
				}
				changed, err := fn(text)
				if err != nil {
					return nil, err
				}
				if changed != text {
					edits = append(edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: xmlscan.EscapeText(changed)})
				}
			}
		}
		i = t.End
	}
	if len(stack) != 0 {
		return nil, fmt.Errorf("extLst: unclosed element")
	}
	return edits, nil
}

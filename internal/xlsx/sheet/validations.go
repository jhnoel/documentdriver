package sheet

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Data validation: the worksheet's <dataValidations> element (main
// namespace, CT_DataValidations) read on xmlscan, and the sqref lists of
// the x14 validations an extension list holds (read-only).

// Validation is one <dataValidation> of a <dataValidations> element,
// its attributes decoded (CT_DataValidation, ECMA-376 Part 1
// §18.3.1.32). An absent or empty attribute is "" (false for the
// booleans, whose schema default is false).
type Validation struct {
	// Start and End are the element's byte span in the xml read; Tag is
	// its start tag.
	Start, End int
	Tag        xmlscan.Token
	// Sqref is the sqref attribute as decoded; Areas is it parsed
	// (formula.ParseSqref, each range's bounds, whole rows and columns
	// as the grid's), AreasOK whether every item parsed.
	Sqref   string
	Areas   []Box
	AreasOK bool
	// Type, Operator and ErrorStyle are the enumerated attributes as
	// stored.
	Type, Operator, ErrorStyle string
	// The boolean attributes (sml.IsTrue).
	AllowBlank, ShowDropDown, ShowInputMessage, ShowErrorMessage bool
	// The text attributes.
	PromptTitle, Prompt, ErrorTitle, Error string
	// Formula1 and Formula2 are the formula1 and formula2 children's
	// texts as stored (decoded, CDATA unwrapped); "" when absent or
	// empty.
	Formula1, Formula2 string
	// Opaque is true when the element has a child other than formula1
	// and formula2 (an mc:AlternateContent holding an x12ac:list, for
	// one), or one of them twice or holding markup: content the tool
	// does not model.
	Opaque bool
}

// Box is a rectangle of cells, 1-based and inclusive, R1 <= R2 and
// C1 <= C2.
type Box struct{ R1, C1, R2, C2 int }

// Meets reports whether b and o share a cell.
func (b Box) Meets(o Box) bool {
	return b.R1 <= o.R2 && o.R1 <= b.R2 && b.C1 <= o.C2 && o.C1 <= b.C2
}

// Inside reports whether every cell of b is in o.
func (b Box) Inside(o Box) bool {
	return b.R1 >= o.R1 && b.R2 <= o.R2 && b.C1 >= o.C1 && b.C2 <= o.C2
}

// SqrefBoxes parses an ST_Sqref value (formula.ParseSqref) into the
// bounds of its ranges, in order; false when an item does not parse or
// the list is empty.
func SqrefBoxes(sqref string) ([]Box, bool) {
	rs, ok := formula.ParseSqref(sqref)
	if !ok {
		return nil, false
	}
	out := make([]Box, len(rs))
	for i, r := range rs {
		r1, c1, r2, c2 := r.Bounds()
		out[i] = Box{r1, c1, r2, c2}
	}
	return out, true
}

// ValidationList is a <dataValidations> element read by
// ReadValidations: its root start tag, where its content ends (the
// start of its end tag; Root.End for a self-closing one) and its
// validations in order.
type ValidationList struct {
	Root       xmlscan.Token
	ContentEnd int
	Items      []Validation
}

// ReadValidations reads xml, one <dataValidations> element (any
// prefix) as edit.Sheet.Element gives it. Spans are offsets into xml.
// Errors: xml that is not one element xmlscan can lex, a root other
// than dataValidations, a child other than dataValidation, text other
// than whitespace, a dataValidation without sqref. A child of a
// dataValidation the tool does not model is not an error (Opaque).
func ReadValidations(xml string) (ValidationList, error) {
	var list ValidationList
	if xml == "" {
		return list, errors.New("sheet: empty dataValidations element")
	}
	root, err := xmlscan.Next(xml, 0)
	if err != nil {
		return list, err
	}
	if !root.IsElement() || root.Local(xml) != "dataValidations" {
		return list, errors.New("sheet: not a dataValidations element")
	}
	list.Root, list.ContentEnd = root, root.End
	if root.Kind == xmlscan.EmptyTag {
		if root.End != len(xml) {
			return ValidationList{}, errors.New("sheet: trailing content after dataValidations")
		}
		return list, nil
	}
	for i := root.End; ; {
		if i >= len(xml) {
			return ValidationList{}, errors.New("sheet: unclosed dataValidations element")
		}
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return ValidationList{}, err
		}
		switch t.Kind {
		case xmlscan.Comment, xmlscan.PI:
			i = t.End
		case xmlscan.Text:
			if strings.TrimSpace(xml[t.Start:t.End]) != "" {
				return ValidationList{}, errors.New("sheet: unexpected dataValidations content")
			}
			i = t.End
		case xmlscan.EndTag:
			if t.Name(xml) != root.Name(xml) || t.End != len(xml) {
				return ValidationList{}, errors.New("sheet: mismatched or trailing dataValidations end")
			}
			list.ContentEnd = t.Start
			return list, nil
		case xmlscan.StartTag, xmlscan.EmptyTag:
			if t.Local(xml) != "dataValidation" {
				return ValidationList{}, fmt.Errorf("sheet: unexpected dataValidations child %q", t.Name(xml))
			}
			v, err := validationOf(xml, t)
			if err != nil {
				return ValidationList{}, err
			}
			list.Items = append(list.Items, v)
			i = v.End
		default:
			return ValidationList{}, errors.New("sheet: unexpected dataValidations content")
		}
	}
}

// validationOf reads the dataValidation element whose start tag is t:
// its attributes and its formula children. It is part of
// ReadValidations.
func validationOf(xml string, t xmlscan.Token) (Validation, error) {
	v := Validation{Start: t.Start, End: t.End, Tag: t}
	sq, ok := xmlscan.FindAttr(xml, t, "sqref")
	if !ok {
		return Validation{}, errors.New("sheet: dataValidation without sqref")
	}
	v.Sqref = sq.Value(xml)
	v.Areas, v.AreasOK = SqrefBoxes(v.Sqref)
	for a := range xmlscan.Attrs(xml, t) {
		val := a.Value(xml)
		switch a.Name(xml) {
		case "type":
			v.Type = val
		case "operator":
			v.Operator = val
		case "errorStyle":
			v.ErrorStyle = val
		case "allowBlank":
			v.AllowBlank = sml.IsTrue(val)
		case "showDropDown":
			v.ShowDropDown = sml.IsTrue(val)
		case "showInputMessage":
			v.ShowInputMessage = sml.IsTrue(val)
		case "showErrorMessage":
			v.ShowErrorMessage = sml.IsTrue(val)
		case "promptTitle":
			v.PromptTitle = val
		case "prompt":
			v.Prompt = val
		case "errorTitle":
			v.ErrorTitle = val
		case "error":
			v.Error = val
		}
	}
	if t.Kind == xmlscan.EmptyTag {
		return v, nil
	}
	_, end, err := xmlscan.ElementEnd(xml, t)
	if err != nil {
		return Validation{}, err
	}
	v.End = end
	seen := map[string]bool{}
	for i := t.End; i < end; {
		c, err := xmlscan.Next(xml, i)
		if err != nil {
			return Validation{}, err
		}
		switch c.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			local := c.Local(xml)
			cend := c.End
			if c.Kind == xmlscan.StartTag {
				if _, cend, err = xmlscan.ElementEnd(xml, c); err != nil {
					return Validation{}, err
				}
			}
			text, plain := elementText(xml, c, cend)
			switch {
			case (local == "formula1" || local == "formula2") && plain && !seen[local]:
				seen[local] = true
				if local == "formula1" {
					v.Formula1 = text
				} else {
					v.Formula2 = text
				}
			default:
				v.Opaque = true
			}
			i = cend
		case xmlscan.EndTag:
			i = c.End // the dataValidation's own end tag
		case xmlscan.Text:
			if strings.TrimSpace(xml[c.Start:c.End]) != "" {
				v.Opaque = true
			}
			i = c.End
		default:
			i = c.End
		}
	}
	return v, nil
}

// elementText returns the character data of the element whose start tag
// is t and which ends at end (text decoded, CDATA unwrapped, comments
// skipped), and whether it holds nothing but character data.
func elementText(xml string, t xmlscan.Token, end int) (string, bool) {
	if t.Kind == xmlscan.EmptyTag {
		return "", true
	}
	var b strings.Builder
	for i := t.End; i < end; {
		c, err := xmlscan.Next(xml, i)
		if err != nil {
			return "", false
		}
		switch c.Kind {
		case xmlscan.Text:
			b.WriteString(xmlscan.DecodeText(xml[c.Start:c.End]))
		case xmlscan.CData:
			b.WriteString(cdataBody(xml, c))
		case xmlscan.Comment, xmlscan.PI:
		case xmlscan.EndTag:
			if c.End == end {
				return b.String(), true
			}
			return "", false
		default:
			return "", false
		}
		i = c.End
	}
	return b.String(), true
}

// X14ValidationSqrefs returns the sqref texts (decoded, as stored) of
// the data validations of a worksheet's extension list xml (an extLst
// element as edit.Sheet.Element gives it): each dataValidation inside a
// dataValidations element of an ext, its sqref child's text (Excel 2010
// stores cross-sheet list sources there, x14:dataValidation with
// xm:sqref). Names are matched by local name. A validation without a
// sqref child is "". Errors: bytes xmlscan cannot lex.
func X14ValidationSqrefs(xml string) ([]string, error) {
	return x14Sqrefs(xml, "dataValidations", "dataValidation")
}

// x14Sqrefs returns the sqref texts (decoded, as stored) of each member
// element inside a container element of an ext of extension list xml:
// the text of the member's sqref child ("" when it has none). Names are
// matched by local name. Errors: bytes xmlscan cannot lex.
func x14Sqrefs(xml, container, member string) ([]string, error) {
	var out []string
	var stack []string
	var text strings.Builder
	inSqref := false
	for i := 0; i < len(xml); {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return nil, err
		}
		i = t.End
		switch t.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			local := t.Local(xml)
			n := len(stack)
			if local == member && n >= 2 && stack[n-1] == container && stack[n-2] == "ext" {
				out = append(out, "")
			}
			if t.Kind == xmlscan.StartTag {
				stack = append(stack, local)
				if local == "sqref" && n >= 1 && stack[n-1] == member && len(out) > 0 {
					inSqref = true
					text.Reset()
				}
			}
		case xmlscan.EndTag:
			if len(stack) == 0 || stack[len(stack)-1] != t.Local(xml) {
				return nil, errors.New("sheet: mismatched extLst end tag")
			}
			if inSqref && stack[len(stack)-1] == "sqref" {
				out[len(out)-1] = text.String()
				inSqref = false
			}
			stack = stack[:len(stack)-1]
		case xmlscan.Text:
			if inSqref {
				text.WriteString(xmlscan.DecodeText(xml[t.Start:t.End]))
			}
		case xmlscan.CData:
			if inSqref {
				text.WriteString(cdataBody(xml, t))
			}
		}
	}
	return out, nil
}

// MaxListFormula is the longest formula1 text ListFormula writes for a
// list of items, quotes included. Excel's data validation source box
// takes at most 255 characters; Apache POI's test file
// DataValidationListTooLong.xlsx (corpus, a 259-character list) is the
// over-long case. Kept at 255 for the stored text, which is the
// conservative side of the box's limit.
const MaxListFormula = 255

// ListFormula returns items as the formula1 text Excel stores for a
// list typed into the validation's source box: one string constant of
// the items joined by commas, `"Male,Female"` (Excel's own form: corpus
// apache-poi/test-data/spreadsheet/63934.xlsx, written by Microsoft
// Excel 16, stores formula1 `"Male,Female"`). False when there is no
// item, an item is empty or holds a comma, a double quote, a control
// character or a character XML cannot hold, or the text passes
// MaxListFormula.
func ListFormula(items []string) (string, bool) {
	if len(items) == 0 {
		return "", false
	}
	for _, it := range items {
		if !listItem(it) {
			return "", false
		}
	}
	s := `"` + strings.Join(items, ",") + `"`
	if len(s) > MaxListFormula {
		return "", false
	}
	return s, true
}

// ListItems is ListFormula's inverse: the items of a stored formula1
// that ListFormula writes exactly, false for any other text.
func ListItems(stored string) ([]string, bool) {
	if len(stored) < 2 || stored[0] != '"' || stored[len(stored)-1] != '"' {
		return nil, false
	}
	items := strings.Split(stored[1:len(stored)-1], ",")
	if s, ok := ListFormula(items); !ok || s != stored {
		return nil, false
	}
	return items, true
}

// listItem reports whether s can be an item of ListFormula: non-empty,
// no comma or double quote, no control character, XML characters only.
func listItem(s string) bool {
	if s == "" || strings.ContainsAny(s, `,"`) || !xmlscan.ValidChars(s) {
		return false
	}
	for _, r := range s {
		if r < 0x20 || (r >= 0x7f && r < 0xa0) {
			return false
		}
	}
	return true
}

// ValidationSpans returns the byte spans in the scanned text of the
// worksheet's top-level dataValidations elements (one in a valid
// sheet) and of its extLst elements, in document order. With
// StopAfterBand, only those before the band's end are listed.
func (ix *Index) ValidationSpans() (validations, extLsts [][2]int) {
	return ix.validations, ix.extLsts
}

// The schema types of a dataValidation's enumerated attributes.
const (
	TypeEnum       = "x:ST_DataValidationType"
	OperatorEnum   = "x:ST_DataValidationOperator"
	ErrorStyleEnum = "x:ST_DataValidationErrorStyle"
)

// ShownEnum returns stored, a value of schema enumeration typ, as read
// shows it and a plan writes it (cli.Snake: "textLength" is
// "text_length"); false when stored is not one of typ's values.
func ShownEnum(typ, stored string) (string, bool) {
	if slices.Contains(schema.Enum(typ), stored) {
		return cli.Snake(stored), true
	}
	return "", false
}

// StoredEnum is ShownEnum's inverse: the value of typ whose shown form
// is shown; false when none is.
func StoredEnum(typ, shown string) (string, bool) {
	for _, v := range schema.Enum(typ) {
		if cli.Snake(v) == shown {
			return v, true
		}
	}
	return "", false
}

// ShownEnums returns every value of typ as ShownEnum shows it, in the
// schema's order.
func ShownEnums(typ string) []string {
	vs := schema.Enum(typ)
	out := make([]string, len(vs))
	for i, v := range vs {
		out[i] = cli.Snake(v)
	}
	return out
}

// cdataBody returns the content of CDATA section t of xml: the bytes
// between its 9-byte opening and 3-byte closing delimiters, as
// FormulaTexts reads them.
func cdataBody(xml string, t xmlscan.Token) string { return xml[t.Start+9 : t.End-3] }

// SqrefText is areas as a sqref attribute stores them: space-separated,
// without "$", a lone cell without ":" ("A1:A10 C1").
func SqrefText(areas []Box) string {
	var b strings.Builder
	for i, a := range areas {
		if i > 0 {
			b.WriteByte(' ')
		}
		b.WriteString(formula.ColumnName(a.C1) + strconv.Itoa(a.R1))
		if a.R1 != a.R2 || a.C1 != a.C2 {
			b.WriteString(":" + formula.ColumnName(a.C2) + strconv.Itoa(a.R2))
		}
	}
	return b.String()
}

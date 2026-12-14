package sheet

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Conditional formatting: the worksheet's <conditionalFormatting>
// elements (main namespace, CT_ConditionalFormatting, ECMA-376 Part 1
// §18.3.1.18) and their <cfRule> children (CT_CfRule, §18.3.1.10), read
// on xmlscan, and the sqref lists of the x14 conditional formats an
// extension list holds (read-only).

// The schema types of a cfRule's enumerated attributes.
const (
	CFTypeEnum     = "x:ST_CfType"
	CFOperatorEnum = "x:ST_ConditionalFormattingOperator"
)

// CFBlock is one <conditionalFormatting> element: its byte span in the
// xml read, its start tag, its sqref decoded and parsed (as
// Validation's), its pivot flag and its rules in order. Opaque is true
// when it holds a child other than cfRule (an extLst) or text other
// than whitespace: content the tool does not model.
type CFBlock struct {
	Start, End int
	Tag        xmlscan.Token
	Sqref      string
	Areas      []Box
	AreasOK    bool
	Pivot      bool
	Opaque     bool
	Rules      []CFRule
}

// CFRule is one <cfRule>, its attributes decoded. An absent string
// attribute is ""; an absent boolean is its schema default (false, but
// aboveAverage true); Has* say whether an integer attribute is stored,
// and Bad that one of them does not parse (the rule's value cannot be
// derived).
type CFRule struct {
	// Start and End are the element's byte span; Tag is its start tag.
	Start, End int
	Tag        xmlscan.Token
	// Type, Operator, Text and TimePeriod are as stored.
	Type, Operator, Text, TimePeriod string
	// Priority, DxfID, Rank and StdDev are the integer attributes.
	Priority, DxfID, Rank, StdDev             int
	HasPriority, HasDxf, HasRank, HasStdDev   bool
	StopIfTrue, AboveAverage, Percent, Bottom bool
	EqualAverage                              bool
	Bad                                       bool
	// Formulas are the formula children's texts as stored (decoded,
	// CDATA unwrapped), in order.
	Formulas []string
	// Visual is the local name of a colorScale, dataBar or iconSet
	// child ("" for none).
	Visual string
	// Opaque is true when the rule holds a child other than formula and
	// its visual child (an extLst linking an x14 rule, for one), a
	// formula holding markup, or a second visual child.
	Opaque bool
}

// ReadConditionalFormats reads xml, a run of <conditionalFormatting>
// elements (any prefix) with only whitespace and comments between them,
// as edit.Sheet.Element gives them or one span the Index recorded.
// Spans are offsets into xml. "" is no block. Errors: xml xmlscan cannot
// lex, an element other than conditionalFormatting, text other than
// whitespace between them, a block without sqref, a cfRule without
// type. A child the tool does not model is not an error (Opaque).
func ReadConditionalFormats(xml string) ([]CFBlock, error) {
	var out []CFBlock
	for i := 0; i < len(xml); {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return nil, err
		}
		switch t.Kind {
		case xmlscan.Comment, xmlscan.PI:
			i = t.End
		case xmlscan.Text:
			if strings.TrimSpace(xml[t.Start:t.End]) != "" {
				return nil, errors.New("sheet: text between conditionalFormatting elements")
			}
			i = t.End
		case xmlscan.StartTag, xmlscan.EmptyTag:
			if t.Local(xml) != "conditionalFormatting" {
				return nil, fmt.Errorf("sheet: unexpected element %q among conditionalFormatting", t.Name(xml))
			}
			b, err := cfBlockOf(xml, t)
			if err != nil {
				return nil, err
			}
			out = append(out, b)
			i = b.End
		default:
			return nil, errors.New("sheet: unexpected conditionalFormatting content")
		}
	}
	return out, nil
}

// cfBlockOf reads the conditionalFormatting element whose start tag is
// t. It is part of ReadConditionalFormats.
func cfBlockOf(xml string, t xmlscan.Token) (CFBlock, error) {
	b := CFBlock{Start: t.Start, End: t.End, Tag: t}
	sq, ok := xmlscan.FindAttr(xml, t, "sqref")
	if !ok {
		return CFBlock{}, errors.New("sheet: conditionalFormatting without sqref")
	}
	b.Sqref = sq.Value(xml)
	b.Areas, b.AreasOK = SqrefBoxes(b.Sqref)
	if p, ok := xmlscan.FindAttr(xml, t, "pivot"); ok {
		b.Pivot = sml.IsTrue(p.Value(xml))
	}
	if t.Kind == xmlscan.EmptyTag {
		return b, nil
	}
	_, end, err := xmlscan.ElementEnd(xml, t)
	if err != nil {
		return CFBlock{}, err
	}
	b.End = end
	for i := t.End; i < end; {
		c, err := xmlscan.Next(xml, i)
		if err != nil {
			return CFBlock{}, err
		}
		switch c.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			if c.Local(xml) != "cfRule" {
				b.Opaque = true
				cend := c.End
				if c.Kind == xmlscan.StartTag {
					if _, cend, err = xmlscan.ElementEnd(xml, c); err != nil {
						return CFBlock{}, err
					}
				}
				i = cend
				continue
			}
			r, err := cfRuleOf(xml, c)
			if err != nil {
				return CFBlock{}, err
			}
			b.Rules = append(b.Rules, r)
			i = r.End
		case xmlscan.Text:
			if strings.TrimSpace(xml[c.Start:c.End]) != "" {
				b.Opaque = true
			}
			i = c.End
		default:
			i = c.End // comments, and the block's own end tag
		}
	}
	return b, nil
}

// cfRuleOf reads the cfRule element whose start tag is t: its
// attributes, its formula texts and its visual child.
func cfRuleOf(xml string, t xmlscan.Token) (CFRule, error) {
	r := CFRule{Start: t.Start, End: t.End, Tag: t, AboveAverage: true}
	if _, ok := xmlscan.FindAttr(xml, t, "type"); !ok {
		return CFRule{}, errors.New("sheet: cfRule without type")
	}
	num := func(v string, dst *int, has *bool) {
		n, err := strconv.ParseInt(strings.TrimSpace(v), 10, 32)
		if err != nil {
			r.Bad = true
			return
		}
		*dst, *has = int(n), true
	}
	for a := range xmlscan.Attrs(xml, t) {
		val := a.Value(xml)
		switch a.Name(xml) {
		case "type":
			r.Type = val
		case "operator":
			r.Operator = val
		case "text":
			r.Text = val
		case "timePeriod":
			r.TimePeriod = val
		case "priority":
			num(val, &r.Priority, &r.HasPriority)
		case "dxfId":
			num(val, &r.DxfID, &r.HasDxf)
		case "rank":
			num(val, &r.Rank, &r.HasRank)
		case "stdDev":
			num(val, &r.StdDev, &r.HasStdDev)
		case "stopIfTrue":
			r.StopIfTrue = sml.IsTrue(val)
		case "aboveAverage":
			r.AboveAverage = sml.IsTrue(val)
		case "percent":
			r.Percent = sml.IsTrue(val)
		case "bottom":
			r.Bottom = sml.IsTrue(val)
		case "equalAverage":
			r.EqualAverage = sml.IsTrue(val)
		}
	}
	if t.Kind == xmlscan.EmptyTag {
		return r, nil
	}
	_, end, err := xmlscan.ElementEnd(xml, t)
	if err != nil {
		return CFRule{}, err
	}
	r.End = end
	for i := t.End; i < end; {
		c, err := xmlscan.Next(xml, i)
		if err != nil {
			return CFRule{}, err
		}
		switch c.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			local := c.Local(xml)
			cend := c.End
			if c.Kind == xmlscan.StartTag {
				if _, cend, err = xmlscan.ElementEnd(xml, c); err != nil {
					return CFRule{}, err
				}
			}
			switch local {
			case "formula":
				text, plain := elementText(xml, c, cend)
				if !plain {
					r.Opaque = true
				}
				r.Formulas = append(r.Formulas, text)
			case "colorScale", "dataBar", "iconSet":
				if r.Visual != "" {
					r.Opaque = true
				}
				r.Visual = local
			default:
				r.Opaque = true
			}
			i = cend
		case xmlscan.Text:
			if strings.TrimSpace(xml[c.Start:c.End]) != "" {
				r.Opaque = true
			}
			i = c.End
		default:
			i = c.End
		}
	}
	return r, nil
}

// ConditionalFormatSpans returns the byte spans in the scanned text of
// the worksheet's top-level conditionalFormatting elements, in document
// order. With StopAfterBand, only those before the band's end are
// listed.
func (ix *Index) ConditionalFormatSpans() [][2]int { return ix.condFormats }

// X14ConditionalFormatSqrefs returns the sqref texts (decoded, as
// stored) of the conditional formats of a worksheet's extension list
// xml (an extLst element as edit.Sheet.Element gives it): each
// conditionalFormatting inside a conditionalFormattings element of an
// ext, its sqref child's text (Excel 2010 stores data bars with
// negative values and text rules whose text is a reference there,
// x14:conditionalFormatting with xm:sqref). A block without a sqref
// child is "". Errors: bytes xmlscan cannot lex.
func X14ConditionalFormatSqrefs(xml string) ([]string, error) {
	return x14Sqrefs(xml, "conditionalFormattings", "conditionalFormatting")
}

// TextRuleOperator is the operator attribute Excel stores with each
// text rule type and the blank rules (none): containsText with
// containsText, notContainsText with notContains, beginsWith and
// endsWith with their own names (corpus: libreoffice-core
// sc/qa/unit/data/xlsx/tdf166413.xlsx and apache-poi
// ConditionalFormattingSamples.xlsx, both written by Microsoft Excel).
var TextRuleOperator = map[string]string{
	"containsText": "containsText", "notContainsText": "notContains",
	"beginsWith": "beginsWith", "endsWith": "endsWith",
}

// RuleFormula returns the formula text Excel stores for a rule of type
// typ (a text rule with text, or containsBlanks or notContainsBlanks)
// whose range's top-left cell is (row, col), relative to that cell as
// Excel writes it; false for another type. The forms, each from an
// Excel-written corpus file:
//   - containsText: NOT(ISERROR(SEARCH("Grain",B3))) (apache-poi
//     ConditionalFormattingSamples.xlsx, sheet2, B3:B23);
//   - notContainsText: ISERROR(SEARCH("""ABC""",A2)), beginsWith:
//     LEFT(A3,LEN("""ABC"""))="""ABC""", endsWith:
//     RIGHT(A4,LEN("""ABC"""))="""ABC""" (libreoffice-core
//     tdf166413.xlsx: text "ABC" with its quotes, doubled in the
//     string constant);
//   - notContainsBlanks: LEN(TRIM(D8))>0 (libreoffice-core
//     tdf134769.xlsx, sqref "G17:K17 D8:K8": the top-left cell of the
//     areas' bounds, not of the first area); containsBlanks:
//     LEN(TRIM(A1))=0, its negation (ClosedXML's CFIsBlank.xlsx; no
//     Excel-written containsBlanks rule is in the corpus).
func RuleFormula(typ, text string, row, col int) (string, bool) {
	cell := formulaCell(row, col)
	lit := `"` + strings.ReplaceAll(text, `"`, `""`) + `"`
	switch typ {
	case "containsText":
		return "NOT(ISERROR(SEARCH(" + lit + "," + cell + ")))", true
	case "notContainsText":
		return "ISERROR(SEARCH(" + lit + "," + cell + "))", true
	case "beginsWith":
		return "LEFT(" + cell + ",LEN(" + lit + "))=" + lit, true
	case "endsWith":
		return "RIGHT(" + cell + ",LEN(" + lit + "))=" + lit, true
	case "containsBlanks":
		return "LEN(TRIM(" + cell + "))=0", true
	case "notContainsBlanks":
		return "LEN(TRIM(" + cell + "))>0", true
	}
	return "", false
}

// formulaCell is the relative A1 reference of (row, col).
func formulaCell(row, col int) string {
	return formula.ColumnName(col) + strconv.Itoa(row)
}

// TopLeft returns the top-left cell of the bounds of areas (the
// smallest row and the smallest column of any area), the cell a
// conditional format's formulas are relative to; (1, 1) for none.
func TopLeft(areas []Box) (row, col int) {
	if len(areas) == 0 {
		return 1, 1
	}
	row, col = areas[0].R1, areas[0].C1
	for _, a := range areas[1:] {
		row, col = min(row, a.R1), min(col, a.C1)
	}
	return row, col
}

// RuleView is a cfRule as read shows it and a plan writes it, without
// its dxf: Type, and Operator for a cellIs rule, in snake_case
// (ShownEnum); Formulas "=" and formula.Display of each stored text
// (cellIs and expression rules); Text (the text rules); Rank, Percent
// and Bottom (top10); AboveAverage (false only: nil is the schema's
// true), EqualAverage and StdDev (aboveAverage); StopIfTrue; Priority.
// HasDxf and DxfID are the rule's dxfId. Two rules that show the same
// view and dxf are the same rule to an agent.
type RuleView struct {
	Type         string
	Priority     int
	Operator     string
	Formulas     []string
	Text         string
	Rank, StdDev *int
	Percent      bool
	Bottom       bool
	AboveAverage *bool
	EqualAverage bool
	StopIfTrue   bool
	HasDxf       bool
	DxfID        int
}

// WritableRuleTypes are the cfRule types a plan writes (stored form).
// The others (colorScale, dataBar, iconSet, timePeriod, containsErrors,
// notContainsErrors) are read-only: read shows their type and priority
// only.
var WritableRuleTypes = []string{
	"cellIs", "expression", "containsText", "notContainsText", "beginsWith", "endsWith",
	"containsBlanks", "notContainsBlanks", "top10", "aboveAverage", "duplicateValues", "uniqueValues",
}

// ShowRule returns r, a rule of a block whose areas' top-left cell is
// (row, col) (TopLeft), as read shows it. ok is false when the rule
// cannot be shown at all: its type or a cellIs operator is not a schema
// value, it has no priority, or an integer attribute does not parse.
// readOnly is a reason, "" when a plan can write the rule as shown;
// otherwise the rule is shown in part (a read-only type: its type,
// priority, dxf and stopIfTrue) or in full but holds what the tool does
// not model (markup, or a text or blank rule whose stored formula or
// operator is not the one Excel writes for it).
func ShowRule(r CFRule, row, col int) (v RuleView, readOnly string, ok bool) {
	typ, ok := ShownEnum(CFTypeEnum, r.Type)
	if !ok || r.Bad || !r.HasPriority {
		return RuleView{}, "", false
	}
	v = RuleView{Type: typ, Priority: r.Priority, StopIfTrue: r.StopIfTrue, HasDxf: r.HasDxf, DxfID: r.DxfID}
	if !slices.Contains(WritableRuleTypes, r.Type) {
		return v, "the settings of a rule of type " + typ + " are not shown; it is read-only", true
	}
	if r.Opaque || r.Visual != "" {
		readOnly = "the rule holds markup the tool does not model (such as an extension-list link); it is read-only"
	}
	formulas := func() {
		for _, f := range r.Formulas {
			v.Formulas = append(v.Formulas, "="+formula.Display(f))
		}
	}
	switch r.Type {
	case "cellIs":
		if r.Operator != "" {
			if v.Operator, ok = ShownEnum(CFOperatorEnum, r.Operator); !ok {
				return RuleView{}, "", false
			}
		}
		formulas()
	case "expression":
		formulas()
	case "containsText", "notContainsText", "beginsWith", "endsWith", "containsBlanks", "notContainsBlanks":
		v.Text = r.Text
		want, _ := RuleFormula(r.Type, r.Text, row, col)
		if len(r.Formulas) != 1 || r.Formulas[0] != want || r.Operator != TextRuleOperator[r.Type] {
			if readOnly == "" {
				readOnly = "the rule's stored formula or operator is not the one Excel writes for its text and range; it is read-only"
			}
		}
	case "top10":
		if r.HasRank {
			v.Rank = &r.Rank
		}
		v.Percent, v.Bottom = r.Percent, r.Bottom
	case "aboveAverage":
		if !r.AboveAverage {
			v.AboveAverage = new(bool)
		}
		v.EqualAverage = r.EqualAverage
		if r.HasStdDev {
			v.StdDev = &r.StdDev
		}
	}
	return v, readOnly, true
}

// SameRuleView reports whether a and b show the same rule, priorities
// and dxfs aside.
func SameRuleView(a, b RuleView) bool {
	eqInt := func(x, y *int) bool { return (x == nil) == (y == nil) && (x == nil || *x == *y) }
	eqBool := func(x, y *bool) bool { return (x == nil) == (y == nil) && (x == nil || *x == *y) }
	return a.Type == b.Type && a.Operator == b.Operator && slices.Equal(a.Formulas, b.Formulas) && a.Text == b.Text &&
		eqInt(a.Rank, b.Rank) && eqInt(a.StdDev, b.StdDev) && a.Percent == b.Percent && a.Bottom == b.Bottom &&
		eqBool(a.AboveAverage, b.AboveAverage) && a.EqualAverage == b.EqualAverage && a.StopIfTrue == b.StopIfTrue
}

// X14RulePriorities returns the priority of every cfRule element of a
// worksheet's extension list xml that has one that parses (x14 rules
// share the sheet's priorities with the main ones). Errors: bytes
// xmlscan cannot lex.
func X14RulePriorities(xml string) ([]int, error) {
	var out []int
	for i := 0; i < len(xml); {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return nil, err
		}
		i = t.End
		if !t.IsElement() || t.Local(xml) != "cfRule" {
			continue
		}
		if a, ok := xmlscan.FindAttr(xml, t, "priority"); ok {
			if n, err := strconv.ParseInt(strings.TrimSpace(a.Value(xml)), 10, 32); err == nil {
				out = append(out, int(n))
			}
		}
	}
	return out, nil
}

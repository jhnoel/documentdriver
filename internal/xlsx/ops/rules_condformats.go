package ops

import (
	"math"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// range.set_conditional_format's and range.delete_conditional_format's
// rules. The enumerations are the generated SpreadsheetML schema's
// (ST_CfType, ST_ConditionalFormattingOperator, ST_BorderStyle); types
// and operators in snake_case (sheet.ShownEnums).

// writableTypes are sheet.WritableRuleTypes in snake_case.
var writableTypes = func() []string {
	out := make([]string, len(sheet.WritableRuleTypes))
	for i, t := range sheet.WritableRuleTypes {
		out[i] = cli.Snake(t)
	}
	return out
}()

// cellOperators are the ST_ConditionalFormattingOperator values a
// cell_is rule takes (snake_case): all but the text rules' own.
var cellOperators = func() []string {
	var out []string
	for _, op := range schema.Enum(sheet.CFOperatorEnum) {
		if !slices.Contains(textOperators(), op) {
			out = append(out, cli.Snake(op))
		}
	}
	return out
}()

// textOperators returns the operators the text rules store
// (sheet.TextRuleOperator's values).
func textOperators() []string {
	var out []string
	for _, op := range sheet.TextRuleOperator {
		out = append(out, op)
	}
	return out
}

// The messages of the rules checked in part without the document and
// in part by Run (unkeptBounds, unkeptPriorities).
const (
	msgCondFormulaCount = "a cell_is rule takes one formula (two for between and not_between), an expression rule one; other types take none"
	msgCondFormula      = "each formula must be = and a valid formula"
	msgCondPriority     = "a priority must be 1 to 2147483647 and given to one rule only"
)

// maxCondFormulas is the most formula children CT_CfRule holds, from
// the generated schema's content model (3).
var maxCondFormulas = func() int {
	m, _ := schema.ContentModel("x:CT_CfRule")
	for _, c := range m.Children {
		if c.Local == "formula" {
			return c.Max
		}
	}
	return 0
}()

// textTypes are the rule types that take text.
var textTypes = []string{"contains_text", "not_contains_text", "begins_with", "ends_with"}

// anyRule reports whether bad holds for one of o's rules.
func anyRule(o *RangeSetConditionalFormat, bad func(r *CondRule) bool) bool {
	for i := range o.Rules {
		if bad(&o.Rules[i]) {
			return true
		}
	}
	return false
}

// formulaCount is the number of formulas a rule of type typ with
// operator op takes.
func formulaCount(typ string, op *string) int {
	switch typ {
	case "cell_is":
		if op != nil && (*op == "between" || *op == "not_between") {
			return 2
		}
		return 1
	case "expression":
		return 1
	}
	return 0
}

// setCondFormatRules are range.set_conditional_format's rules.
var setCondFormatRules = []Rule{
	rule("at's areas must not overlap", "at",
		func(o *RangeSetConditionalFormat) bool { return overlapping(o.At.Areas) },
		`{"op":"range.set_conditional_format","at":"Budget!A1:A10 A5","rules":[{"type":"duplicate_values"}]}`),
	rule("give one rule or more (range.delete_conditional_format removes a conditional format)", "rules",
		func(o *RangeSetConditionalFormat) bool { return len(o.Rules) == 0 },
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[]}`),
	rule("a rule's type must be one of "+strings.Join(writableTypes, ", ")+" (color_scale, data_bar, icon_set, time_period, contains_errors and not_contains_errors are read-only)", "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool { return !slices.Contains(writableTypes, r.Type) })
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"data_bar"}]}`),
	rule("a cell_is rule takes operator, one of "+strings.Join(cellOperators, ", ")+"; other types take none", "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool {
				if r.Type == "cell_is" {
					return r.Operator == nil || !slices.Contains(cellOperators, *r.Operator)
				}
				return r.Operator != nil
			})
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"cell_is","operator":"greaterThan","formulas":["=1"]}]}`),
	// The formula count and each formula's validity are checked here as
	// far as read can show a stored rule (up to the schema's three
	// formulas, each = and its text); the rest when the rule is not kept
	// as stored (unkeptBounds), so a stored rule read shows with more
	// formulas, or an empty one, is taken back.
	rule(msgCondFormulaCount, "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool {
				n := len(r.Formulas)
				return n > maxCondFormulas || (n > 0 && formulaCount(r.Type, r.Operator) == 0)
			})
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"duplicate_values","formulas":["=1"]}]}`),
	rule(msgCondFormula, "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool {
				return slices.ContainsFunc(r.Formulas, func(f string) bool { return !strings.HasPrefix(f, "=") })
			})
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"expression","formulas":["A1>0"]}]}`),
	rule("contains_text, not_contains_text, begins_with and ends_with take text: 1 to 255 characters without control characters; other types take none", "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool {
				if slices.Contains(textTypes, r.Type) {
					return r.Text == nil || !validationText(*r.Text) || len([]rune(*r.Text)) > 255 || strings.ContainsAny(*r.Text, "\t\n\r")
				}
				return r.Text != nil
			})
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"contains_text"}]}`),
	rule("a top10 rule takes rank, 1 to 1000 (with percent, 1 to 100); rank, percent and bottom go with top10 only", "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool {
				if r.Type != "top10" {
					return r.Rank != nil || r.Percent != nil || r.Bottom != nil
				}
				limit := 1000
				if derefBool(r.Percent) {
					limit = 100
				}
				return r.Rank == nil || *r.Rank < 1 || *r.Rank > limit
			})
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"top10","rank":0}]}`),
	rule("above_average, equal_average and std_dev (1 to 3) go with above_average only", "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool {
				if r.Type != "above_average" {
					return r.AboveAverage != nil || r.EqualAverage != nil || r.StdDev != nil
				}
				return r.StdDev != nil && (*r.StdDev < 1 || *r.StdDev > 3)
			})
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"above_average","std_dev":4}]}`),
	// A priority given twice is refused when the rules giving it do
	// not keep their replaced rules' (unkeptPriorities): a block read
	// shows with rules sharing a priority is taken back.
	rule(msgCondPriority, "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool { return r.Priority != nil && (*r.Priority < 1 || *r.Priority > math.MaxInt32) })
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"unique_values","priority":0}]}`),
	rule("a dxf sets bold, italic, underline, color, fill or border; colours are six hex digits, RRGGBB; border is a line style other than none ("+strings.Join(schema.Enum("x:ST_BorderStyle")[1:], ", ")+"), and border_color comes with it", "rules",
		func(o *RangeSetConditionalFormat) bool {
			return anyRule(o, func(r *CondRule) bool { return r.Dxf != nil && !r.Dxf.valid() })
		},
		`{"op":"range.set_conditional_format","at":"Budget!A1","rules":[{"type":"duplicate_values","dxf":{"fill":"red"}}]}`),
}

// valid reports whether d is a differential format the tool writes:
// one field set or more, colours RRGGBB, border a line style other than
// none, border_color only with border.
func (d *CondDxf) valid() bool {
	if d.Bold == nil && d.Italic == nil && d.Underline == nil && d.Color == nil && d.Fill == nil && d.Border == nil {
		return false
	}
	for _, c := range []*string{d.Color, d.Fill, d.BorderColor} {
		if c != nil && !isRGB(*c) {
			return false
		}
	}
	if d.Border != nil && (*d.Border == "none" || !slices.Contains(schema.Enum("x:ST_BorderStyle"), *d.Border)) {
		return false
	}
	return d.BorderColor == nil || d.Border != nil
}

// deleteCondFormatRules are range.delete_conditional_format's rules.
var deleteCondFormatRules = []Rule{
	rule("at's areas must not overlap", "at",
		func(o *RangeDeleteConditionalFormat) bool { return overlapping(o.At.Areas) },
		`{"op":"range.delete_conditional_format","at":"Budget!A1:B2 B2"}`),
}

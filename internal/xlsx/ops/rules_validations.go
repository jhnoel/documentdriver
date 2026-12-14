package ops

import (
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// range.set_validation's and range.delete_validation's rules. The
// enumerations are the generated SpreadsheetML schema's
// (ST_DataValidationType, ST_DataValidationOperator,
// ST_DataValidationErrorStyle), in snake_case (sheet.ShownEnums).
var setValidationRules = []Rule{
	rule("at's areas must not overlap", "at",
		func(o *RangeSetValidation) bool { return overlapping(o.At.Areas) },
		`{"op":"range.set_validation","at":"Budget!A1:A10 A5","type":"whole","operator":"greater_than","formula1":"=0"}`),
	rule("type must be one of "+strings.Join(sheet.ShownEnums(sheet.TypeEnum), ", "), "type",
		func(o *RangeSetValidation) bool { return !slices.Contains(sheet.ShownEnums(sheet.TypeEnum), o.Type) },
		`{"op":"range.set_validation","at":"Budget!A1","type":"textLength","formula1":"=5"}`),
	rule("operator must be one of "+strings.Join(sheet.ShownEnums(sheet.OperatorEnum), ", "), "operator",
		func(o *RangeSetValidation) bool {
			return o.Operator != nil && !slices.Contains(sheet.ShownEnums(sheet.OperatorEnum), *o.Operator)
		},
		`{"op":"range.set_validation","at":"Budget!A1","type":"whole","operator":"greaterThan","formula1":"=0"}`),
	rule("error.style must be one of "+strings.Join(sheet.ShownEnums(sheet.ErrorStyleEnum), ", "), "error",
		func(o *RangeSetValidation) bool {
			return o.Error != nil && o.Error.Style != nil && !slices.Contains(sheet.ShownEnums(sheet.ErrorStyleEnum), *o.Error.Style)
		},
		`{"op":"range.set_validation","at":"Budget!A1","type":"list","items":["Yes","No"],"error":{"style":"fatal"}}`),
	rule("type none takes no formula1, formula2 or items", "formula1",
		func(o *RangeSetValidation) bool {
			return o.Type == "none" && (o.Formula1 != nil || o.Formula2 != nil || o.Items != nil)
		},
		`{"op":"range.set_validation","at":"Budget!A1","type":"none","formula1":"=1"}`),
	rule("items go with type list, instead of formula1", "items",
		func(o *RangeSetValidation) bool { return o.Items != nil && (o.Type != "list" || o.Formula1 != nil) },
		`{"op":"range.set_validation","at":"Budget!A1","type":"whole","items":["1","2"]}`),
	rule("items must be 1 or more non-empty texts without a comma, a double quote or a control character, at most 253 characters with the commas", "items",
		func(o *RangeSetValidation) bool {
			_, ok := sheet.ListFormula(o.Items)
			return o.Items != nil && !ok
		},
		`{"op":"range.set_validation","at":"Budget!A1","type":"list","items":["a,b"]}`),
	rule("give formula1 (or, for a list, items) for every type but none", "formula1",
		func(o *RangeSetValidation) bool { return o.Type != "none" && o.Formula1 == nil && o.Items == nil },
		`{"op":"range.set_validation","at":"Budget!A1","type":"decimal","operator":"less_than"}`),
	rule("formula1 must be a formula: = and a valid formula", "formula1",
		func(o *RangeSetValidation) bool { return o.Formula1 != nil && !validRefersTo(*o.Formula1) },
		`{"op":"range.set_validation","at":"Budget!A1","type":"list","formula1":"Yes,No"}`),
	rule("formula2 must be a formula: = and a valid formula", "formula2",
		func(o *RangeSetValidation) bool { return o.Formula2 != nil && !validRefersTo(*o.Formula2) },
		`{"op":"range.set_validation","at":"Budget!A1","type":"whole","formula1":"=1","formula2":"10"}`),
	rule("between and not_between (the default operator) take formula2, the upper bound, for whole, decimal, date, time and text_length", "formula2",
		func(o *RangeSetValidation) bool { return o.Formula2 == nil && needsFormula2(o.Type, o.Operator) },
		`{"op":"range.set_validation","at":"Budget!A1","type":"whole","formula1":"=1"}`),
	rule("prompt.title and prompt.text must be non-empty texts without control characters other than tab and line breaks; leave them out for none", "prompt",
		func(o *RangeSetValidation) bool {
			return o.Prompt != nil && (o.Prompt.Title != nil && !validationText(*o.Prompt.Title) || o.Prompt.Text != nil && !validationText(*o.Prompt.Text))
		},
		`{"op":"range.set_validation","at":"Budget!A1","type":"none","prompt":{"title":""}}`),
	rule("error.title and error.text must be non-empty texts without control characters other than tab and line breaks; leave them out for none", "error",
		func(o *RangeSetValidation) bool {
			return o.Error != nil && (o.Error.Title != nil && !validationText(*o.Error.Title) || o.Error.Text != nil && !validationText(*o.Error.Text))
		},
		`{"op":"range.set_validation","at":"Budget!A1","type":"none","error":{"text":"\u0007"}}`),
}

// deleteValidationRules are range.delete_validation's rules.
var deleteValidationRules = []Rule{
	rule("at's areas must not overlap", "at",
		func(o *RangeDeleteValidation) bool { return overlapping(o.At.Areas) },
		`{"op":"range.delete_validation","at":"Budget!A1:B2 B2"}`),
}

// needsFormula2 reports whether a validation of type typ with operator
// op (nil: between, the schema default) compares against two bounds.
func needsFormula2(typ string, op *string) bool {
	switch typ {
	case "whole", "decimal", "date", "time", "text_length":
		return op == nil || *op == "between" || *op == "not_between"
	}
	return false
}

// overlapping reports whether two of areas share a cell.
func overlapping(areas []sheet.Box) bool {
	for i, a := range areas {
		for _, b := range areas[i+1:] {
			if a.Meets(b) {
				return true
			}
		}
	}
	return false
}

// validationText reports whether s is a non-empty attribute text with
// only characters XML 1.0 holds and no control character but tab, line
// feed and carriage return (an input message may have several lines).
func validationText(s string) bool {
	if s == "" || !xmlscan.ValidChars(s) {
		return false
	}
	for _, r := range s {
		if r < 0x20 && r != '\t' && r != '\n' && r != '\r' || r >= 0x7f && r < 0xa0 {
			return false
		}
	}
	return true
}

package ops

import "github.com/jhnoel/documentdriver/internal/xlsx/sheet"

// RangeDeleteConditionalFormat is range.delete_conditional_format.
type RangeDeleteConditionalFormat struct {
	At SqrefAddress `json:"at" doc:"The cells whose conditional formats go: Budget!A1:D10, or several areas with the sheet once, Budget!B2:B20 D2."`
}

// opRangeDeleteConditionalFormat is range.delete_conditional_format's
// entry in the operation table.
var opRangeDeleteConditionalFormat = OpDef{
	Name: "range.delete_conditional_format", New: func() Spec { return &RangeDeleteConditionalFormat{} },
	Summary: "Removes the conditional formats of one or more areas of a sheet. Cell values and cell formats are not changed; a range without conditional formats is left as it is.",
	Rules:   deleteCondFormatRules,
	Refuses: []string{
		"a range that cuts a conditional format (one that covers cells inside and outside it)",
		"a range with cells of an extension-list (x14) conditional format, which is read-only",
		"a pivot table's conditional format",
	},
}

// Run removes every conditional format whose areas lie inside at's
// (CondFormatsInside; read-only rules and markup the tool does not model
// go too); one crossing at, a pivot table's, or cells of an
// extension-list (x14) conditional format in at are operation_failed,
// and a range with none inside is a no-op. The dxfs entries the rules
// named stay (other formats may name them). Changed: each area.
func (o *RangeDeleteConditionalFormat) Run(env *Env) error {
	a := o.At
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	if err := x14CheckOf(s, a.Areas, sheet.X14ConditionalFormatSqrefs, "conditional format"); err != nil {
		return err
	}
	xml, blocks, err := sheetCondFormats(s)
	if err != nil {
		return err
	}
	inside, err := CondFormatsInside(blocks, s.Name(), a.Areas, true)
	if err != nil || len(inside) == 0 {
		return err
	}
	out, err := SpliceCondFormats(xml, blocks, inside, "")
	if err != nil {
		return err
	}
	if err := s.SetElement("conditionalFormatting", out); err != nil {
		return err
	}
	changedAreas(env, a)
	return nil
}

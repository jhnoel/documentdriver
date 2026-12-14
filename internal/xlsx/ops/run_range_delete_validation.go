package ops

// RangeDeleteValidation is range.delete_validation.
type RangeDeleteValidation struct {
	At SqrefAddress `json:"at" doc:"The cells whose data validations go: Budget!A1:D10, or several areas with the sheet once, Budget!A2:A10 C2."`
}

// opRangeDeleteValidation is range.delete_validation's entry in the operation table.
var opRangeDeleteValidation = OpDef{
	Name: "range.delete_validation", New: func() Spec { return &RangeDeleteValidation{} },
	Summary: "Removes the data validations of one or more areas of a sheet. The cells' values are not changed; a range without validations is left as it is.",
	Rules:   deleteValidationRules,
	Refuses: []string{
		"a range that cuts a data validation (one that covers cells inside and outside it)",
		"a range with cells of an extension-list (x14) data validation, which is read-only",
	},
}

// Run removes every data validation whose areas lie inside at's
// (ValidationsInside; one holding markup the tool does not model goes
// too), count kept right and an emptied element removed; one crossing
// at, or cells of an extension-list (x14) validation in at, is
// operation_failed, and a range with none inside is a no-op. Changed:
// each area.
func (o *RangeDeleteValidation) Run(env *Env) error {
	a := o.At
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	if err := x14Check(s, a.Areas); err != nil {
		return err
	}
	xml, list, err := sheetValidations(s)
	if err != nil {
		return err
	}
	inside, err := ValidationsInside(list.Items, s.Name(), a.Areas, true)
	if err != nil || len(inside) == 0 {
		return err
	}
	out, err := SpliceValidations(xml, list, inside, "", "")
	if err != nil {
		return err
	}
	if err := s.SetElement("dataValidations", out); err != nil {
		return err
	}
	changedAreas(env, a)
	return nil
}

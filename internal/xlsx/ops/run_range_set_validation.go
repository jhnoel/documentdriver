package ops

import (
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// RangeSetValidation is range.set_validation. Its fields are those of
// an entry of read's validations.
type RangeSetValidation struct {
	At               SqrefAddress     `json:"at" doc:"The cells the validation covers: Budget!A2:A10, or several areas with the sheet once, Budget!A2:A10 C2 (as read lists it in validations)."`
	Type             string           `json:"type" doc:"none (any value, for an input message only), whole, decimal, list, date, time, text_length or custom."`
	Operator         *string          `json:"operator" doc:"For whole, decimal, date, time and text_length: between (the default when left out), not_between, equal, not_equal, less_than, less_than_or_equal, greater_than or greater_than_or_equal."`
	Formula1         *string          `json:"formula1" chars:"xml" doc:"= and a formula: the bound (=0, =Budget!$E$1), a list's source range (=$E$1:$E$4), or custom's test (=A2>B2). References are relative to the first cell of at."`
	Formula2         *string          `json:"formula2" chars:"xml" doc:"= and a formula: the upper bound, for between and not_between."`
	Items            []string         `json:"items" plan:"optional" doc:"For a list, its choices, instead of formula1: [\"Yes\",\"No\"], stored as Excel stores a typed list."`
	AllowBlank       *bool            `json:"allow_blank" doc:"true: an empty cell passes (Excel's Ignore blank). Left out: false."`
	ShowDropDown     *bool            `json:"show_drop_down" doc:"true HIDES a list's in-cell drop-down arrow (OOXML's showDropDown is inverted). Left out: false, the arrow is shown."`
	ShowInputMessage *bool            `json:"show_input_message" doc:"true: the prompt is shown when the cell is selected. Left out: false."`
	ShowErrorMessage *bool            `json:"show_error_message" doc:"true: an entry that fails is refused with the error alert. Left out: false, and Excel then accepts any entry."`
	Prompt           *ValidationInput `json:"prompt" doc:"The input message: {\"title\":..., \"text\":...}."`
	Error            *ValidationError `json:"error" doc:"The error alert: {\"style\": stop, warning or information, \"title\":..., \"text\":...}."`
}

// ValidationInput is a data validation's input message.
type ValidationInput struct {
	Title *string `json:"title" doc:"The message's title."`
	Text  *string `json:"text" short:"any" doc:"The message."`
}

// ValidationError is a data validation's error alert.
type ValidationError struct {
	Style *string `json:"style" doc:"stop (the default when left out), warning or information."`
	Title *string `json:"title" doc:"The alert's title."`
	Text  *string `json:"text" short:"any" doc:"The alert's message."`
}

// opRangeSetValidation is range.set_validation's entry in the operation table.
var opRangeSetValidation = OpDef{
	Name: "range.set_validation", New: func() Spec { return &RangeSetValidation{} },
	Summary: "Sets the data validation of one or more areas of a sheet, replacing the validations inside them. The cells' values are not changed or checked.",
	Rules:   setValidationRules,
	Refuses: []string{
		"a range that cuts a data validation (one that covers cells inside and outside it)",
		"a range with cells of an extension-list (x14) data validation, which is read-only",
		"replacing a data validation that holds markup the tool does not model",
	},
}

// Run writes one <dataValidation sqref=at> to the sheet's
// dataValidations element (created where the schema puts it, count kept
// right), replacing every validation whose areas lie inside at's
// (ValidationsInside); one crossing at is operation_failed. Writing the
// validation read shows (one validation with at's areas and the same
// values, SameValidation) is a no-op. A formula equal, as read shows it,
// to the stored formula of the validation at at's areas keeps its
// stored text; another is stored through formula.Store. When the one
// validation inside has at's areas, the attributes it has that a plan
// does not set (imeMode, xr:uid) are kept. Cells of an extension-list
// (x14) validation in at are operation_failed. Changed: each area.
func (o *RangeSetValidation) Run(env *Env) error {
	a := o.At
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	xml, list, err := sheetValidations(s)
	if err != nil {
		return err
	}
	inside, err := ValidationsInside(list.Items, s.Name(), a.Areas, false)
	if err != nil {
		return err
	}
	var old *sheet.Validation
	for _, i := range inside {
		if slices.Equal(list.Items[i].Areas, a.Areas) {
			old = &list.Items[i]
			break
		}
	}
	spec, err := o.spec(old)
	if err != nil {
		return err
	}
	if old != nil && len(inside) == 1 && SameValidation(*old, a.Areas, spec) {
		return nil
	}
	if err := x14Check(s, a.Areas); err != nil {
		return err
	}
	oldText, oldTag := "", list.Root
	oldTag.End = 0
	if old != nil {
		oldText, oldTag = xml, old.Tag
	}
	elem, err := ValidationElement(s.Prefix(), spec, oldText, oldTag, false)
	if err != nil {
		return err
	}
	wrapped, err := ValidationElement(s.Prefix(), spec, oldText, oldTag, true)
	if err != nil {
		return err
	}
	out, err := SpliceValidations(xml, list, inside, elem, wrapped)
	if err != nil {
		return err
	}
	if err := s.SetElement("dataValidations", out); err != nil {
		return err
	}
	changedAreas(env, a)
	return nil
}

// spec converts o to the stored values: enumerations through
// sheet.StoredEnum, items through sheet.ListFormula, and each formula
// that is not old's as read shows it through formula.Store (old nil:
// every one). A formula that does not store is invalid_operation at
// its field (the rules already validate it).
func (o *RangeSetValidation) spec(old *sheet.Validation) (ValidationSpec, error) {
	spec := ValidationSpec{Sqref: sheet.SqrefText(o.At.Areas)}
	spec.Type, _ = sheet.StoredEnum(sheet.TypeEnum, o.Type)
	if o.Operator != nil {
		spec.Operator, _ = sheet.StoredEnum(sheet.OperatorEnum, *o.Operator)
	}
	spec.AllowBlank, spec.ShowDropDown = derefBool(o.AllowBlank), derefBool(o.ShowDropDown)
	spec.ShowInputMessage, spec.ShowErrorMessage = derefBool(o.ShowInputMessage), derefBool(o.ShowErrorMessage)
	if o.Prompt != nil {
		spec.PromptTitle, spec.Prompt = deref(o.Prompt.Title), deref(o.Prompt.Text)
	}
	if o.Error != nil {
		if o.Error.Style != nil {
			spec.ErrorStyle, _ = sheet.StoredEnum(sheet.ErrorStyleEnum, *o.Error.Style)
		}
		spec.ErrorTitle, spec.Error = deref(o.Error.Title), deref(o.Error.Text)
	}
	var was1, was2 string
	if old != nil {
		was1, was2 = old.Formula1, old.Formula2
	}
	var err error
	if o.Items != nil {
		spec.Formula1, _ = sheet.ListFormula(o.Items)
	} else if spec.Formula1, err = storeValidationFormula(o.Formula1, was1, "formula1"); err != nil {
		return ValidationSpec{}, err
	}
	if spec.Formula2, err = storeValidationFormula(o.Formula2, was2, "formula2"); err != nil {
		return ValidationSpec{}, err
	}
	return spec, nil
}

// storeValidationFormula returns the stored text of formula f ("=" and
// a formula; nil is ""): was, the stored text it replaces, when f is
// "=" and formula.Display of it (a formula read showed is kept as it
// is, even one Store would write differently), else formula.Store of
// f's body.
func storeValidationFormula(f *string, was, field string) (string, error) {
	if f == nil {
		return "", nil
	}
	if was != "" && *f == "="+formula.Display(was) {
		return was, nil
	}
	body, ok := strings.CutPrefix(*f, "=")
	if !ok || body == "" {
		return "", Refuse(cli.CodeInvalidOperation, field, "%s must be = and a formula", field)
	}
	stored, err := formula.Store(body)
	if err == nil {
		err = formula.Validate(stored)
	}
	if err != nil {
		return "", Refuse(cli.CodeInvalidOperation, field, "%s cannot be stored: %v", field, err)
	}
	return stored, nil
}

// sheetValidations returns s's dataValidations element as it stands
// ("" for none) and its validations. One that sheet.ReadValidations
// cannot read (two elements, a child other than dataValidation, a
// validation without sqref) makes the op's target unreadable.
func sheetValidations(s *edit.Sheet) (string, sheet.ValidationList, error) {
	xml, ok, err := s.Element("dataValidations")
	if err != nil {
		return "", sheet.ValidationList{}, FromEdit(err, "at")
	}
	if !ok || xml == "" {
		return "", sheet.ValidationList{}, nil
	}
	list, err := sheet.ReadValidations(xml)
	if err != nil {
		return "", sheet.ValidationList{}, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " data validations cannot be edited safely", Detail: err.Error()}
	}
	return xml, list, nil
}

// x14Check refuses at when an extension-list (x14) data validation of
// s has a cell in it (X14Meets).
func x14Check(s *edit.Sheet, at []sheet.Box) error {
	return x14CheckOf(s, at, sheet.X14ValidationSqrefs, "data validation")
}

// x14CheckOf refuses at when an extension-list (x14) entry of s that
// sqrefs lists (sheet.X14ValidationSqrefs,
// sheet.X14ConditionalFormatSqrefs) has a cell in it (X14Meets; what
// names the entries). An extension list that cannot be lexed makes the
// target unreadable.
func x14CheckOf(s *edit.Sheet, at []sheet.Box, sqrefs func(string) ([]string, error), what string) error {
	ext, ok, err := s.Element("extLst")
	if err != nil {
		return FromEdit(err, "at")
	}
	if !ok || ext == "" {
		return nil
	}
	list, err := sqrefs(ext)
	if err != nil {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " extension list cannot be read", Detail: err.Error()}
	}
	return X14Meets(list, s.Name(), at, what)
}

// changedAreas reports each area of a as changed.
func changedAreas(env *Env, a SqrefAddress) {
	for _, b := range a.Areas {
		env.ChangedRange(a.Sheet, b.R1, b.C1, b.R2, b.C2)
	}
}

// derefBool returns *p, or false for nil.
func derefBool(p *bool) bool { return p != nil && *p }

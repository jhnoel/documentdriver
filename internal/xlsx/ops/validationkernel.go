package ops

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The data validation kernel: pure over a <dataValidations> element's
// bytes and its sheet.ReadValidations list.

// ValidationSpec is one <dataValidation> to write, every value in its
// stored form: Sqref the space-separated areas, Type, Operator and
// ErrorStyle schema values, the texts as they go in the attributes and
// Formula1 and Formula2 the stored formula texts. "" and false leave an
// attribute or child out.
type ValidationSpec struct {
	Sqref, Type, Operator, ErrorStyle                            string
	AllowBlank, ShowDropDown, ShowInputMessage, ShowErrorMessage bool
	PromptTitle, Prompt, ErrorTitle, Error                       string
	Formula1, Formula2                                           string
}

// modeledValidationAttrs are the dataValidation attributes a
// ValidationSpec writes; ValidationElement copies every other attribute
// of the element it replaces (imeMode, xr:uid, a namespace
// declaration).
var modeledValidationAttrs = map[string]bool{
	"type": true, "errorStyle": true, "operator": true, "allowBlank": true, "showDropDown": true,
	"showInputMessage": true, "showErrorMessage": true, "errorTitle": true, "error": true,
	"promptTitle": true, "prompt": true, "sqref": true,
}

// ValidationElement returns spec as a <dataValidation> element in the
// sheet's element prefix p ("" or "x:"): its attributes in
// CT_DataValidation's order (type, errorStyle, operator, allowBlank,
// showDropDown, showInputMessage, showErrorMessage, errorTitle, error,
// promptTitle, prompt, sqref; booleans as "1", as Excel writes them),
// then, when old is a dataValidation start tag (old[tag.Start:tag.End]
// the element it replaces; tag.End 0 for none), each attribute of old a
// spec does not model, as stored; then formula1 and formula2. With
// wrap, the element is returned inside a new
// <p:dataValidations count="1"> of its own.
func ValidationElement(p string, spec ValidationSpec, old string, tag xmlscan.Token, wrap bool) (string, error) {
	var w splice.Writer
	if wrap {
		w.Start(p + "dataValidations")
		w.Attr("count", "1")
	}
	w.Start(p + "dataValidation")
	for _, a := range [][2]string{{"type", spec.Type}, {"errorStyle", spec.ErrorStyle}, {"operator", spec.Operator}} {
		if a[1] != "" {
			w.Attr(a[0], a[1])
		}
	}
	for _, a := range []struct {
		name string
		on   bool
	}{{"allowBlank", spec.AllowBlank}, {"showDropDown", spec.ShowDropDown}, {"showInputMessage", spec.ShowInputMessage}, {"showErrorMessage", spec.ShowErrorMessage}} {
		if a.on {
			w.Attr(a.name, "1")
		}
	}
	for _, a := range [][2]string{{"errorTitle", spec.ErrorTitle}, {"error", spec.Error}, {"promptTitle", spec.PromptTitle}, {"prompt", spec.Prompt}} {
		if a[1] != "" {
			w.Attr(a[0], a[1])
		}
	}
	w.Attr("sqref", spec.Sqref)
	if tag.End > 0 {
		for a := range xmlscan.Attrs(old, tag) {
			if name := a.Name(old); !modeledValidationAttrs[name] {
				w.Attr(name, a.Value(old))
			}
		}
	}
	for _, f := range [][2]string{{"formula1", spec.Formula1}, {"formula2", spec.Formula2}} {
		if f[1] != "" {
			w.Start(p + f[0])
			w.Text(f[1])
			w.End()
		}
	}
	w.End()
	if wrap {
		w.End()
	}
	return w.String()
}

// SameValidation reports whether v, as stored, is spec: the same areas
// in the same order, type (absent is "none", the schema default),
// operator, error style, booleans, texts and stored formula texts.
// Attributes a spec does not model are not compared.
func SameValidation(v sheet.Validation, areas []sheet.Box, spec ValidationSpec) bool {
	typ := v.Type
	if typ == "" {
		typ = "none"
	}
	return slices.Equal(v.Areas, areas) && typ == spec.Type && v.Operator == spec.Operator && v.ErrorStyle == spec.ErrorStyle &&
		v.AllowBlank == spec.AllowBlank && v.ShowDropDown == spec.ShowDropDown &&
		v.ShowInputMessage == spec.ShowInputMessage && v.ShowErrorMessage == spec.ShowErrorMessage &&
		v.PromptTitle == spec.PromptTitle && v.Prompt == spec.Prompt && v.ErrorTitle == spec.ErrorTitle && v.Error == spec.Error &&
		v.Formula1 == spec.Formula1 && v.Formula2 == spec.Formula2
}

// ValidationsInside returns the indexes of the validations of items
// that lie inside at (each of a validation's areas inside one of at's
// areas), in order. One with a cell in at that does not lie inside it
// is a Rejection (operation_failed at at, detail its range): the tool
// does not cut a validation's range. With opaqueOK false, one inside
// at that holds markup the tool does not model (Validation.Opaque) is
// a Rejection too: replacing it would lose that markup. A validation
// whose sqref does not parse is left alone (a defect the input had;
// contract section 10). Cost: areas of items times areas of at.
func ValidationsInside(items []sheet.Validation, sheetName string, at []sheet.Box, opaqueOK bool) ([]int, error) {
	var in []int
	for i, v := range items {
		if !v.AreasOK || !boxesMeet(v.Areas, at) {
			continue
		}
		detail := sqrefText(sheetName, v.Areas)
		if !boxesInside(v.Areas, at) {
			return nil, &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the range cuts a data validation: give a range that holds all of its cells, or none of them", Detail: detail}
		}
		if v.Opaque && !opaqueOK {
			return nil, &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "a data validation inside the range holds markup the tool does not model (such as an x12ac:list); it can be deleted but not replaced", Detail: detail}
		}
		in = append(in, i)
	}
	return in, nil
}

// X14Meets checks the sqref texts of a sheet's extension-list (x14)
// data validations or conditional formats (what names them in the
// message: "data validation") against at: one with a cell in at, or
// one whose sqref does not parse (its cells are unknown), is a
// Rejection (operation_failed at at): the tool reads and writes no
// extension-list entry, so it does not write over one.
func X14Meets(sqrefs []string, sheetName string, at []sheet.Box, what string) error {
	for _, sq := range sqrefs {
		boxes, ok := sheet.SqrefBoxes(sq)
		if ok && !boxesMeet(boxes, at) {
			continue
		}
		detail := model.SheetID(sheetName)
		if ok {
			detail = sqrefText(sheetName, boxes)
		}
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "an extension-list (x14) " + what + " covers cells of the range; the tool does not write over it", Detail: detail}
	}
	return nil
}

// SpliceValidations returns the <dataValidations> element xml (as
// edit.Sheet.Element gives it, "" for none; list its
// sheet.ReadValidations) with the validations at the indexes remove
// taken out and add (a <dataValidation> element, "" for none) put in:
// where the first removed one was, or after the last one when none is
// removed. Its count attribute, when it has one, is the number left.
// When xml is "" or a self-closing element (which holds nothing), the
// result is wrapped (add inside a dataValidations element of its own,
// ValidationElement with wrap). The result is
// "" when no validation is left; the bytes of every other validation
// and the element's other attributes are kept.
func SpliceValidations(xml string, list sheet.ValidationList, remove []int, add, wrapped string) (string, error) {
	n := len(list.Items) - len(remove)
	if add != "" {
		n++
	}
	if n == 0 {
		return "", nil
	}
	root := list.Root
	if xml == "" || root.Kind == xmlscan.EmptyTag {
		return wrapped, nil
	}
	tag := xml[root.Start:root.End]
	if _, ok := xmlscan.FindAttr(xml, root, "count"); ok {
		t, err := xmlscan.EditTag(xml, root, xmlscan.AttrEdit{Name: "count", Value: strconv.Itoa(n)})
		if err != nil {
			return "", err
		}
		tag = t
	}
	edits := make([]xmlscan.Edit, 0, len(remove)+2)
	edits = append(edits, xmlscan.Edit{Start: root.Start, End: root.End, Text: tag})
	for k, i := range remove {
		text := ""
		if k == 0 {
			text, add = add, ""
		}
		edits = append(edits, xmlscan.Edit{Start: list.Items[i].Start, End: list.Items[i].End, Text: text})
	}
	if add != "" {
		edits = append(edits, xmlscan.Edit{Start: list.ContentEnd, End: list.ContentEnd, Text: add})
	}
	return xmlscan.Apply(xml, edits)
}

// boxesMeet reports whether any box of a shares a cell with any box of
// b.
func boxesMeet(a, b []sheet.Box) bool {
	for _, x := range a {
		for _, y := range b {
			if x.Meets(y) {
				return true
			}
		}
	}
	return false
}

// boxesInside reports whether each box of a lies inside one box of b.
func boxesInside(a, b []sheet.Box) bool {
	for _, x := range a {
		ok := false
		for _, y := range b {
			if x.Inside(y) {
				ok = true
				break
			}
		}
		if !ok {
			return false
		}
	}
	return true
}

// sqrefText is areas on sheetName in the address form read shows: the
// first sheet-qualified, the others after a space ("Budget!A1:A10 C1").
func sqrefText(sheetName string, areas []sheet.Box) string {
	return formula.SheetPrefix(sheetName, "") + sheet.SqrefText(areas)
}

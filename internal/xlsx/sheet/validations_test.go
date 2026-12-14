package sheet

import (
	"slices"
	"testing"
)

// TestReadValidations: spans, decoded attributes, formulas (text,
// entity, CDATA), several areas, an unparsed sqref, and the markup the
// tool does not model (an mc:AlternateContent holding an x12ac:list, as
// LibreOffice's tdf90104.xlsx in the corpus stores it).
func TestReadValidations(t *testing.T) {
	v1 := `<dataValidation type="list" allowBlank="1" showInputMessage="true" showErrorMessage="0" promptTitle="Pick" prompt="a &amp; b" sqref="A2:a10 C2" xr:uid="{X}"><formula1>"Male,Female"</formula1></dataValidation>`
	v2 := `<x:dataValidation type="whole" operator="between" errorStyle="warning" errorTitle="T" error="E" showDropDown="1" sqref="B1"><x:formula1><![CDATA[1<2]]></x:formula1><x:formula2>E1&amp;"x"</x:formula2></x:dataValidation>`
	v3 := `<dataValidation sqref="nope"/>`
	v4 := `<dataValidation type="list" sqref="D1"><mc:AlternateContent><mc:Choice Requires="x12ac"><x12ac:list>1,"2,3"</x12ac:list></mc:Choice><mc:Fallback><formula1>"1,2,3"</formula1></mc:Fallback></mc:AlternateContent></dataValidation>`
	xml := `<dataValidations count="4"><!-- c -->` + v1 + "\n" + v2 + v3 + v4 + `</dataValidations>`
	list, err := ReadValidations(xml)
	if err != nil {
		t.Fatal(err)
	}
	if xml[list.ContentEnd:] != "</dataValidations>" || len(list.Items) != 4 || xml[list.Root.Start:list.Root.End] != `<dataValidations count="4">` {
		t.Fatalf("list %+v", list)
	}
	for i, span := range []string{v1, v2, v3, v4} {
		if v := list.Items[i]; xml[v.Start:v.End] != span {
			t.Errorf("item %d span %q", i, xml[v.Start:v.End])
		}
	}
	a, b := list.Items[0], list.Items[1]
	if a.Type != "list" || !a.AllowBlank || !a.ShowInputMessage || a.ShowErrorMessage || a.PromptTitle != "Pick" || a.Prompt != "a & b" ||
		a.Formula1 != `"Male,Female"` || a.Formula2 != "" || a.Opaque || !a.AreasOK ||
		!slices.Equal(a.Areas, []Box{{2, 1, 10, 1}, {2, 3, 2, 3}}) {
		t.Errorf("v1 %+v", a)
	}
	if b.Type != "whole" || b.Operator != "between" || b.ErrorStyle != "warning" || b.ErrorTitle != "T" || b.Error != "E" || !b.ShowDropDown ||
		b.Formula1 != "1<2" || b.Formula2 != `E1&"x"` || b.Opaque {
		t.Errorf("v2 %+v", b)
	}
	if list.Items[2].AreasOK || list.Items[2].Sqref != "nope" {
		t.Errorf("v3 %+v", list.Items[2])
	}
	if !list.Items[3].Opaque || list.Items[3].Formula1 != "" {
		t.Errorf("v4 %+v", list.Items[3])
	}

	empty, err := ReadValidations(`<dataValidations count="0"/>`)
	if err != nil || len(empty.Items) != 0 || empty.ContentEnd != empty.Root.End {
		t.Errorf("empty %+v %v", empty, err)
	}
	for _, bad := range []string{``, `<hyperlinks/>`, `<dataValidations><hyperlink/></dataValidations>`, `<dataValidations><dataValidation type="list"/></dataValidations>`,
		`<dataValidations/><dataValidations/>`, `<dataValidations>`, `<dataValidations>x</dataValidations>`} {
		if _, err := ReadValidations(bad); err == nil {
			t.Errorf("%q: read", bad)
		}
	}
}

// TestX14ValidationSqrefs: the sqref of each x14 validation of an
// extension list, as Excel 2010 stores a list from another sheet
// (corpus: ClosedXML's ValidationWithSheetReference.xlsx), and nothing
// from other extensions.
func TestX14ValidationSqrefs(t *testing.T) {
	ext := `<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
		`<x14:dataValidations count="2" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">` +
		`<x14:dataValidation type="list"><x14:formula1><xm:f>Other!$A$1:$A$4</xm:f></x14:formula1><xm:sqref>A2 B3:B4</xm:sqref></x14:dataValidation>` +
		`<x14:dataValidation type="list"><x14:formula1><xm:f>Other!$A$1</xm:f></x14:formula1></x14:dataValidation>` +
		`</x14:dataValidations></ext><ext uri="{05C60535-1F16-4fd2-B633-F4F36F0B64E0}"><x14:sparklineGroups><x14:sparklineGroup><xm:sqref>Z1</xm:sqref></x14:sparklineGroup></x14:sparklineGroups></ext></extLst>`
	got, err := X14ValidationSqrefs(ext)
	if err != nil || !slices.Equal(got, []string{"A2 B3:B4", ""}) {
		t.Errorf("sqrefs %q %v", got, err)
	}
	if _, err := X14ValidationSqrefs(`<extLst></ext>`); err == nil {
		t.Error("mismatched end read")
	}
}

// TestListFormula: the typed-list form, and its inverse refusing what
// it would not write.
func TestListFormula(t *testing.T) {
	for _, c := range []struct {
		items []string
		want  string
		ok    bool
	}{
		{[]string{"Male", "Female"}, `"Male,Female"`, true},
		{[]string{"a b", "é"}, `"a b,é"`, true},
		{nil, "", false},
		{[]string{""}, "", false},
		{[]string{"a,b"}, "", false},
		{[]string{`a"b`}, "", false},
		{[]string{"a\nb"}, "", false},
		{[]string{string(make([]byte, 254))}, "", false},
	} {
		got, ok := ListFormula(c.items)
		if got != c.want || ok != c.ok {
			t.Errorf("%q: %q %v", c.items, got, ok)
		}
	}
	long := make([]byte, MaxListFormula-2)
	for i := range long {
		long[i] = 'x'
	}
	if _, ok := ListFormula([]string{string(long)}); !ok {
		t.Error("a list of exactly the limit refused")
	}
	if _, ok := ListFormula([]string{string(long) + "x"}); ok {
		t.Error("a list past the limit written")
	}
	for stored, want := range map[string][]string{`"Male,Female"`: {"Male", "Female"}, `"a"`: {"a"}, `"a,,b"`: nil, `"a""b"`: nil, `$A$1:$A$3`: nil, `"`: nil, `"a" & "b"`: nil} {
		got, ok := ListItems(stored)
		if !slices.Equal(got, want) || ok != (want != nil) {
			t.Errorf("%s: %q %v", stored, got, ok)
		}
	}
}

// TestShownEnum: schema enumerations in snake_case both ways, and a
// value outside the schema refused.
func TestShownEnum(t *testing.T) {
	if s, ok := ShownEnum(TypeEnum, "textLength"); s != "text_length" || !ok {
		t.Errorf("textLength: %q %v", s, ok)
	}
	if s, ok := StoredEnum(OperatorEnum, "greater_than_or_equal"); s != "greaterThanOrEqual" || !ok {
		t.Errorf("greater_than_or_equal: %q %v", s, ok)
	}
	if _, ok := ShownEnum(TypeEnum, "text_length"); ok {
		t.Error("a snake value read as stored")
	}
	if _, ok := StoredEnum(ErrorStyleEnum, "fatal"); ok {
		t.Error("fatal stored")
	}
	if got := ShownEnums(TypeEnum); !slices.Equal(got, []string{"none", "whole", "decimal", "list", "date", "time", "text_length", "custom"}) {
		t.Errorf("types %q", got)
	}
}

// TestScanValidationSpans: Scan records the spans of the
// dataValidations and extLst elements, after a band the reader
// stopped.
func TestScanValidationSpans(t *testing.T) {
	dv := `<dataValidations count="1"><dataValidation sqref="A1"/></dataValidations>`
	ext := `<extLst><ext uri="u"/></extLst>`
	src := `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>` +
		dv + `<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>` + ext + `</worksheet>`
	ix, err := Scan(src, ScanOptions{From: 1, To: 1, Row: func(*Row) error { return ErrStopRows }})
	if err != nil {
		t.Fatal(err)
	}
	vs, es := ix.ValidationSpans()
	if len(vs) != 1 || src[vs[0][0]:vs[0][1]] != dv || len(es) != 1 || src[es[0][0]:es[0][1]] != ext {
		t.Errorf("spans %v %v", vs, es)
	}
	if got := SqrefText([]Box{{1, 1, 10, 1}, {2, 3, 2, 3}}); got != "A1:A10 C2" {
		t.Errorf("SqrefText %q", got)
	}
}

// FuzzReadValidations: ReadValidations and X14ValidationSqrefs never
// panic, and every span ReadValidations returns is inside its input.
func FuzzReadValidations(f *testing.F) {
	f.Add(`<dataValidations count="1"><dataValidation type="list" sqref="A1 B2:C3"><formula1>"a,b"</formula1></dataValidation></dataValidations>`)
	f.Add(`<dataValidations><dataValidation sqref="A1"><formula1><![CDATA[1]]></formula1><formula2>x</formula2><y/></dataValidation></dataValidations>`)
	f.Add(`<extLst><ext><x14:dataValidations><x14:dataValidation><xm:sqref>A1</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>`)
	f.Fuzz(func(t *testing.T, xml string) {
		if list, err := ReadValidations(xml); err == nil {
			for _, v := range list.Items {
				if v.Start < 0 || v.End > len(xml) || v.Start >= v.End {
					t.Fatalf("span %d..%d of %d", v.Start, v.End, len(xml))
				}
			}
		}
		if _, err := X14ValidationSqrefs(xml); err != nil {
			return // only a panic fails
		}
	})
}

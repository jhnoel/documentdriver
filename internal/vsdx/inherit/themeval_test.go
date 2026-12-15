package inherit

import "testing"

// TestParseThemeVal checks the THEMEVAL formula forms the corpus
// stores (qs-box.vsdx styles 7 and 8, 60973.vsdx master 5) and the
// ones that are not one whole THEMEVAL call.
func TestParseThemeVal(t *testing.T) {
	for _, tc := range []struct {
		f    string
		want themeVal
		ok   bool
	}{
		{`THEMEVAL()`, themeVal{}, true},
		{`THEMEVAL("FillColor")`, themeVal{name: "FillColor"}, true},
		{`THEMEVAL("LineColor",RGB(0,0,0))`, themeVal{name: "LineColor", def: "RGB(0,0,0)", hasDefault: true}, true},
		{`THEMEVAL("LineWeight",0.24PT)`, themeVal{name: "LineWeight", def: "0.24PT", hasDefault: true}, true},
		{`THEMEVAL("ConnectorColor",0)`, themeVal{name: "ConnectorColor", def: "0", hasDefault: true}, true},
		{`THEMEVAL(3)`, themeVal{}, false},
		{`THEMEVAL("A",1)+THEMEVAL("B",2)`, themeVal{}, false},
		{`THEMEVAL("A",1))`, themeVal{}, false},
		{`THEMEVAL("A",)`, themeVal{}, false},
		{`THEMEVAL("")`, themeVal{}, false},
		{`THEMEGUARD(THEMEVAL("BackgroundColor")+1)`, themeVal{}, false},
		{`IF(A,THEMEVAL(),1)`, themeVal{}, false},
		{`Inh`, themeVal{}, false},
	} {
		got, ok := parseThemeVal(tc.f)
		if ok != tc.ok || got != tc.want {
			t.Errorf("parseThemeVal(%s) = %+v, %v; want %+v, %v", tc.f, got, ok, tc.want, tc.ok)
		}
	}
}

// TestThemeDefault checks the defaults evaluated for a shape with No
// Theme against the values Visio cached for them (qs-box.vsdx style 7
// LineColor RGB(0,0,0) V #000000, LineWeight 0.24PT V
// 0.003333333333333333, FillBkgnd 15 V 15); anything other than RGB
// literals and numbers with a unit of the closed list is not derived.
func TestThemeDefault(t *testing.T) {
	for _, tc := range []struct{ def, want string }{
		{"RGB(0,0,0)", "#000000"},
		{"RGB(255,128,1)", "#FF8001"},
		{"0.24PT", "0.003333333333333333"},
		{"0DT", "0"},
		{"0.01DT", "0.01"},
		{"15", "15"},
		{"-1.5MM", "-0.05905511811023622"},
		{"1XX", ""},
		{"RGB(256,0,0)", ""},
		{"RGB(0,0)", ""},
		{"Width*2", ""},
		{`"0.7 pt."`, ""},
	} {
		got, err := themeDefault(tc.def)
		if tc.want == "" {
			if err == nil {
				t.Errorf("themeDefault(%s) = %q, want an error", tc.def, got)
			}
			continue
		}
		if err != nil || !themeSame(got, tc.want) {
			t.Errorf("themeDefault(%s) = %q, %v; want %q", tc.def, got, err, tc.want)
		}
	}
}

// TestFontDefault checks a Character Font cell's THEMEVAL default: a
// face name in quotes is the face; a number (60973.vsdx s7
// THEMEVAL("LatinFont",21), cached "Arial") is a face index, not
// derived.
func TestFontDefault(t *testing.T) {
	if got, err := fontDefault(`"Arial"`); err != nil || got != "Arial" {
		t.Errorf(`fontDefault("Arial") = %q, %v; want Arial`, got, err)
	}
	for _, def := range []string{"21", "4", `"A"B"`, `"`} {
		if got, err := fontDefault(def); err == nil {
			t.Errorf("fontDefault(%s) = %q, want an error", def, got)
		}
	}
}

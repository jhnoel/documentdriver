package plangen

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// field returns a FieldDoc of the test tables.
func field(name, typ string, required bool, fields ...cli.FieldDoc) cli.FieldDoc {
	return cli.FieldDoc{Name: name, Type: typ, Required: required, Fields: fields}
}

// render returns the module of a format with one operation, op, that
// takes fields.
func render(op string, fields ...cli.FieldDoc) (string, error) {
	return module(tables.Format{Name: "docx", Ops: []cli.OpDoc{{Name: op, Fields: fields}}})
}

// squash returns s with every run of white space as one space, so a
// signature compares whatever its line breaks.
func squash(s string) string { return strings.Join(strings.Fields(s), " ") }

// TestTypeWords covers the table of docs/python-sdk-design.md, section
// 4, and words that are not in it.
func TestTypeWords(t *testing.T) {
	enum := []string{"a", "b"}
	for _, c := range []struct {
		word string
		enum []string
		want string // "" for an error
	}{
		{"string", nil, "str"},
		{"address", nil, "str"},
		{"boolean", nil, "bool"},
		{"integer", nil, "int"},
		{"number", nil, "float"},
		{"points", nil, "float"},
		{"string", enum, `Literal["a", "b"]`},
		{"list of string", enum, `Sequence[Literal["a", "b"]]`},
		{"before|after", nil, `Literal["before", "after"]`},
		{"before|after", []string{"before", "after"}, `Literal["before", "after"]`},
		{"default|first|even", nil, `Literal["default", "first", "even"]`},
		{"open|resolved", nil, `Literal["open", "resolved"]`},
		{"workbook|sheet:Name", nil, "str"},
		{"address or list of addresses", nil, "Union[str, Sequence[str]]"},
		{"html, or a list of html", nil, "Union[str, Sequence[str]]"},
		{"value", nil, "Json"},
		{"rows of values", nil, "Sequence[Sequence[Json]]"},
		{"object", nil, "Json"},
		{`object|"none"`, nil, `Union[Literal["none"], Mapping[str, Json]]`},
		{"list of string", nil, "Sequence[str]"},
		{"list of address", nil, "Sequence[str]"},
		{"list of number", nil, "Sequence[float]"},
		{"list of points", nil, "Sequence[float]"},
		{"list of object", nil, "Sequence[Json]"},
		{"list of 2 numbers", nil, "Sequence[float]"},
		{"list of 4 numbers", nil, "Sequence[float]"},
		{"list of 4 points", nil, "Sequence[float]"},
		{"list of list of 2 numbers", nil, "Sequence[Sequence[float]]"},
		{"list of list of number", nil, "Sequence[Sequence[float]]"},
		{"list of list of string", nil, "Sequence[Sequence[str]]"},

		{"colour", nil, ""},
		{"", nil, ""},
		{"list of colour", nil, ""},
		{"string|number", nil, ""},
		{"integer", enum, ""},
		{"value", enum, ""},
	} {
		got, err := newGenerator().fieldType("x.y", cli.FieldDoc{Name: "f", Type: c.word, Enum: c.enum})
		if (err != nil) != (c.want == "") || got != c.want {
			t.Errorf("type %q, allowed values %v: %q, %v; want %q", c.word, c.enum, got, err, c.want)
		}
	}
}

// TestTypedDict covers how an object's keys are split between the
// functional form and the class, for each mix of required, optional and
// optional reserved-word keys.
func TestTypedDict(t *testing.T) {
	required, optional, reserved := field("o.with", "string", true), field("o.all", "boolean", false), field("o.and", "integer", false)
	const (
		requiredKeys = `TypedDict("%", { "with": str, })`
		reservedKeys = `TypedDict("%", { "and": int, }, total=False)`
		body         = " all: bool"
	)
	keys := func(form, name string) string { return name + " = " + strings.Replace(form, "%", name, 1) }
	class := func(bases string) string { return "class XYO(" + bases + ", total=False):" }
	for name, c := range map[string]struct {
		fields []cli.FieldDoc
		want   []string
		absent []string
	}{
		"required": {[]cli.FieldDoc{required}, []string{keys(requiredKeys, "XYO")}, []string{"class XYO", "_XYO"}},
		"optional": {[]cli.FieldDoc{optional}, []string{class("TypedDict"), body}, []string{"_XYO"}},
		"reserved": {[]cli.FieldDoc{reserved}, []string{keys(reservedKeys, "XYO")}, []string{"class XYO", "_XYO"}},
		"required, optional": {[]cli.FieldDoc{required, optional},
			[]string{keys(requiredKeys, "_XYORequired"), class("_XYORequired"), body}, []string{"_XYOReserved"}},
		"required, reserved": {[]cli.FieldDoc{required, reserved},
			[]string{keys(requiredKeys, "_XYORequired"), keys(reservedKeys, "_XYOReserved"), class("_XYORequired, _XYOReserved")}, []string{body}},
		"optional, reserved": {[]cli.FieldDoc{optional, reserved},
			[]string{keys(reservedKeys, "_XYOReserved"), class("_XYOReserved"), body}, []string{"_XYORequired"}},
		"required, optional, reserved": {[]cli.FieldDoc{required, optional, reserved},
			[]string{keys(requiredKeys, "_XYORequired"), keys(reservedKeys, "_XYOReserved"), class("_XYORequired, _XYOReserved"), body}, nil},
	} {
		text, err := render("x.y", field("o", "object", true, c.fields...))
		if err != nil {
			t.Errorf("%s: %v", name, err)
			continue
		}
		text = squash(text)
		for _, want := range append(c.want, `__all__ = ["Plan", "XYO"]`, "o: XYO") {
			if !strings.Contains(text, want) {
				t.Errorf("%s: no %s in\n%s", name, want, text)
			}
		}
		for _, absent := range c.absent {
			if strings.Contains(text, absent) {
				t.Errorf("%s: %s is in\n%s", name, absent, text)
			}
		}
	}
}

// TestNestedTypedDict covers an object in a list of objects: it is
// defined before the one that holds it, and named by its path.
func TestNestedTypedDict(t *testing.T) {
	text, err := render("x.y", field("rules", "list of object", true,
		field("rules[].dxf", "object", false, field("rules[].dxf.bold", "boolean", false))))
	if err != nil {
		t.Fatal(err)
	}
	inner, outer := strings.Index(text, "class XYRulesDxf(TypedDict"), strings.Index(text, "class XYRules(TypedDict")
	if inner < 0 || outer < inner || !strings.Contains(text, "    dxf: XYRulesDxf\n") || !strings.Contains(text, "rules: Sequence[XYRules]") {
		t.Errorf("XYRulesDxf at %d, XYRules at %d in\n%s", inner, outer, text)
	}
}

// TestReservedWordFields covers fields that are reserved words: the
// parameter gets an underscore, the wire name does not.
func TestReservedWordFields(t *testing.T) {
	text, err := render("x.y", field("as", "string", false), field("with", "string", true), field("from", "number", false))
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{
		`def x_y(self, *, with_: str, as_: Optional[str] = None, from_: Optional[float] = None) -> "Plan":`,
		`return self._op("x.y", ("as", as_), ("with", with_), ("from", from_))`,
	} {
		if !strings.Contains(squash(text), want) {
			t.Errorf("no %s in\n%s", want, text)
		}
	}
}

// TestRefused covers the tables generation fails on: names that collide
// or are no identifiers, and keys that are not the object's.
func TestRefused(t *testing.T) {
	op := func(name string, fields ...cli.FieldDoc) cli.OpDoc { return cli.OpDoc{Name: name, Fields: fields} }
	object := func(name string) cli.FieldDoc {
		return field(name, "object", false, field(name+".k", "string", false))
	}
	for name, c := range map[string]struct {
		format tables.Format
		want   string
	}{
		"method of the base class": {tables.Format{Ops: []cli.OpDoc{op("to.json")}}, "base class"},
		"two methods":              {tables.Format{Ops: []cli.OpDoc{op("a.b_c"), op("a_b.c")}}, "both the method a_b_c"},
		"two parameters":           {tables.Format{Ops: []cli.OpDoc{op("a.b", field("x-y", "string", false), field("x_y", "string", false))}}, "both the parameter x_y"},
		"parameter self":           {tables.Format{Ops: []cli.OpDoc{op("a.b", field("self", "string", false))}}, "both the parameter self"},
		"setting base":             {tables.Format{Settings: []cli.FieldDoc{field("base", "string", false)}}, "both the parameter base"},
		"two classes":              {tables.Format{Ops: []cli.OpDoc{op("a", object("b_c")), op("a.b", object("c"))}}, "both the class ABC"},
		"class of the module":      {tables.Format{Ops: []cli.OpDoc{op("js", object("on")), op("typed", object("dict"))}}, "both the class TypedDict"},
		"no identifier":            {tables.Format{Ops: []cli.OpDoc{op("a.b", field("x,y", "string", false))}}, "no Python identifier"},
		"optional key":             {tables.Format{Ops: []cli.OpDoc{op("a.b", field("o", "object", false, field("o.x-y", "string", false)))}}, "no Python name"},
		"key of another object":    {tables.Format{Ops: []cli.OpDoc{op("a.b", field("o", "object", false, field("p.x", "string", false)))}}, "no key of o"},
	} {
		if _, err := module(c.format); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Errorf("%s: error %v, want one with %q", name, err, c.want)
		}
	}
}

// methodDef matches a public method of a generated class.
var methodDef = regexp.MustCompile(`(?m)^    def [a-z]\w*\(`)

// TestFormats covers the four generated modules: how many operations
// each has, and the signatures docs/python-sdk-design.md names.
func TestFormats(t *testing.T) {
	files, err := Outputs()
	if err != nil {
		t.Fatal(err)
	}
	if len(files) != 4 {
		t.Errorf("%d files, want 4", len(files))
	}
	for name, c := range map[string]struct {
		methods int
		want    []string
	}{
		"docx": {43, []string{
			`def __init__(self, *, change_mode: Literal["track", "direct"], author: Optional[str] = None, redline: Optional[Literal["auto", "exact"]] = None, styles: Optional[Sequence[PlanStyles]] = None, base: Optional[str] = None, contract: Optional[int] = None) -> None:`,
			`super().__init__(settings=(("change_mode", change_mode), ("author", author), ("redline", redline), ("styles", styles)), base=base, contract=contract)`,
			`def text_replace(self, *, at: str, select: str, with_: str, occurrence: Optional[int] = None, all: Optional[bool] = None, redline: Optional[Literal["auto", "exact"]] = None) -> "Plan": r"""text.replace `,
			`return self._op("text.replace", ("at", at), ("select", select), ("with", with_), ("occurrence", occurrence), ("all", all), ("redline", redline))`,
			`_TextReviseEditsRequired = TypedDict("_TextReviseEditsRequired", { "select": str, "with": str, })`,
			`def row_insert(self, *, at: str, position: Literal["before", "after"], count: Optional[int] = None, cells: Optional[Sequence[str]] = None, as_: Optional[str] = None) -> "Plan":`,
		}},
		"pptx": {21, []string{
			`def __init__(self, *, units: Optional[Literal["pt", "emu"]] = None, base: Optional[str] = None, contract: Optional[int] = None) -> None:`,
			`super().__init__(settings=(("units", units),), base=base, contract=contract)`,
		}},
		"vsdx": {19, []string{
			`def __init__(self, *, units: Optional[Literal["pt", "in"]] = None, base: Optional[str] = None, contract: Optional[int] = None) -> None:`,
		}},
		"xlsx": {36, []string{
			`def __init__(self, *, base: Optional[str] = None, contract: Optional[int] = None) -> None:`,
			`def range_set(self, *, at: str, values: Sequence[Sequence[Json]]) -> "Plan":`,
			`_RangeSetAutoFilterColumnsReserved = TypedDict("_RangeSetAutoFilterColumnsReserved", { "and": bool, }, total=False)`,
		}},
	} {
		text := string(files["packaging/python/documentdriver/"+name+"/plan.py"])
		if n := len(methodDef.FindAllString(text, -1)); n != c.methods {
			t.Errorf("%s: %d operation methods, want %d", name, n, c.methods)
		}
		for _, want := range c.want {
			if !strings.Contains(squash(text), want) {
				t.Errorf("%s: no %s", name, want)
			}
		}
	}
	for _, c := range []struct{ format, method, param string }{
		{"vsdx", "object_add", "from_: Optional[Sequence[float]] = None"},
		{"vsdx", "object_add", `fill: Optional[Union[Literal["none"], Mapping[str, Json]]] = None`},
		{"pptx", "object_set", "fill: Optional[Json] = None"},
	} {
		_, sig, _ := strings.Cut(squash(string(files["packaging/python/documentdriver/"+c.format+"/plan.py"])), "def "+c.method+"(")
		sig, _, _ = strings.Cut(sig, `-> "Plan":`)
		if !strings.Contains(sig, " "+c.param) {
			t.Errorf("%s %s has no parameter %s: %s", c.format, c.method, c.param, sig)
		}
	}
}

package pytext

import "testing"

// TestIdent covers the naming rule: separators, reserved words, kept
// builtins and names that give no identifier.
func TestIdent(t *testing.T) {
	for wire, want := range map[string]string{
		"with": "with_", "as": "as_", "from": "from_", "all": "all", "format": "format", "type": "type",
		"text.replace": "text_replace", "ignore-case": "ignore_case", "document.set_properties": "document_set_properties",
		"dry-run": "dry_run", "from_glue": "from_glue",
	} {
		if got, err := Ident(wire); err != nil || got != want {
			t.Errorf("Ident(%q) = %q, %v; want %q", wire, got, err, want)
		}
	}
	for _, bad := range []string{"", "x,y", "plan.json|-", "9lives", "sheet:Name"} {
		if got, err := Ident(bad); err == nil {
			t.Errorf("Ident(%q) = %q, want an error", bad, got)
		}
	}
}

// TestClass covers class names from operation, path and code names.
func TestClass(t *testing.T) {
	for _, c := range []struct {
		in   []string
		want string
	}{
		{[]string{"invalid_json"}, "InvalidJson"},
		{[]string{"io"}, "Io"},
		{[]string{"table.format", "format.borders"}, "TableFormatFormatBorders"},
		{[]string{"text.revise", "edits[]"}, "TextReviseEdits"},
		{[]string{"range.set_conditional_format", "rules[].dxf"}, "RangeSetConditionalFormatRulesDxf"},
	} {
		if got := Class(c.in...); got != c.want {
			t.Errorf("Class(%q) = %q, want %q", c.in, got, c.want)
		}
	}
}

// TestQuoteLiteralDoc covers string literals, Literal types and
// docstrings, including the texts a raw string cannot hold as written.
func TestQuoteLiteralDoc(t *testing.T) {
	if got, want := Quote("a\"b\\c\n\x01é"), `"a\"b\\c\n\x01é"`; got != want {
		t.Errorf("Quote = %s, want %s", got, want)
	}
	if got, want := Literal([]string{"track", "direct"}), `Literal["track", "direct"]`; got != want {
		t.Errorf("Literal = %s, want %s", got, want)
	}
	if got, want := Doc("    ", "One line. "), "    r\"\"\"One line.\"\"\"\n"; got != want {
		t.Errorf("Doc = %q, want %q", got, want)
	}
	if got, want := Doc("  ", "a \"\"\"b\"\"\"\n\n  c \\"), "  r\"\"\"a '''b'''\n\n    c \\\n  \"\"\"\n"; got != want {
		t.Errorf("Doc = %q, want %q", got, want)
	}
	if got, want := Doc("", `say "x"`), "r\"\"\"say \"x\" \"\"\"\n"; got != want {
		t.Errorf("Doc = %q, want %q", got, want)
	}
}

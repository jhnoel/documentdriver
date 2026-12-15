package numfmt

import "testing"

// TestCheck: the malformed codes of hunt 6 #5 are refused; well-formed
// codes, with literals, escapes, brackets and four sections, pass.
func TestCheck(t *testing.T) {
	for _, bad := range []string{
		"", "[Red", "[", `0"`, `"`, `0\`, "0_", "0*", "[$-409", "0;0;0;@;@", "[Red;0]0",
	} {
		if Check(bad) == nil {
			t.Errorf("Check(%q) = nil, want an error", bad)
		}
	}
	for _, good := range []string{
		"General", "general", "0", "0.00", "#,##0", "yyyy-mm-dd", "@", `0.0" kg"`, `\€0`, "_-* #,##0_-;-* #,##0_-;_-* \"-\"_-;_-@_-",
		"[Red]0;[Blue]-0", "[$-409]mmmm d, yyyy", "[h]:mm:ss", `"a;b"0`, `0\;`, "[$€-2] #,##0.00", "0;0;0;@", "**0", "__0", `"["0`,
	} {
		if err := Check(good); err != nil {
			t.Errorf("Check(%q) = %v, want nil", good, err)
		}
	}
	if !IsGeneral("gENERAL") || IsGeneral("General ") {
		t.Error("IsGeneral")
	}
}

// TestCheckBuiltIns: every built-in format passes Check.
func TestCheckBuiltIns(t *testing.T) {
	for id := range 164 {
		if s, ok := BuiltIn(id); ok {
			if err := Check(s); err != nil {
				t.Errorf("BuiltIn(%d) %q: %v", id, s, err)
			}
		}
	}
}

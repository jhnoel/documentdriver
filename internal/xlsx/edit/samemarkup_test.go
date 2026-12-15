package edit

import "testing"

// TestSameMarkup: fragments that an XML processor reads the same are
// the same whatever their escaping, quoting or line ends; anything a
// reader can tell apart is not.
func TestSameMarkup(t *testing.T) {
	for _, tc := range []struct {
		a, b string
		want bool
	}{
		{`<c r="A1"><f>A1&gt;0</f></c>`, `<c r="A1"><f>A1>0</f></c>`, true},
		{`<c r="A1"><f>"a` + "\r\n" + `b"</f></c>`, `<c r="A1"><f>"a` + "\n" + `b"</f></c>`, true},
		{`<c r='A1' s="1"/>`, `<c r="A1" s="1"/>`, true},
		{`<c r="A1"  s="1"/>`, `<c r="A1" s="1" />`, true},
		{`<x a="&#65;"/>`, `<x a="A"/>`, true},
		{``, ``, true},
		{`<c r="A1"><f>A1&gt;0</f></c>`, `<c r="A1"><f>A1&lt;0</f></c>`, false},
		{`<c r="A1"/>`, `<c r="A2"/>`, false},
		{`<c r="A1" s="1"/>`, `<c s="1" r="A1"/>`, false},
		{`<c r="A1" s="1"/>`, `<c r="A1"/>`, false},
		{`<c r="A1"/>`, `<c r="A1"></c>`, false},
		{`<x:c r="A1"/>`, `<c r="A1"/>`, false},
		{`<c r="A1"/>`, `<c r="A1"/><c r="B1"/>`, false},
		{`<c r="A1"/>`, ``, false},
		{`<!--a--><c/>`, `<!-- a--><c/>`, false},
		{`<c r="A1`, `<c r="A1"`, false},
	} {
		if got := sameMarkup(tc.a, tc.b); got != tc.want {
			t.Errorf("sameMarkup(%q, %q) = %v, want %v", tc.a, tc.b, got, tc.want)
		}
		if got := sameMarkup(tc.b, tc.a); got != tc.want {
			t.Errorf("sameMarkup(%q, %q) = %v, want %v", tc.b, tc.a, got, tc.want)
		}
	}
}

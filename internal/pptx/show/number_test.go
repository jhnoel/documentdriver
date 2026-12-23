package show

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// TestStoredNumbers checks that stored number text is shown as a JSON
// number only when it is one: a modifier is quoted, an adjust value is its
// formula, and a body value is left out otherwise.
func TestStoredNumbers(t *testing.T) {
	for in, want := range map[string]string{
		"75000": "75000", "-5": "-5", "0": "0", "075000": `"075000"`, "-05": `"-05"`, "50%": `"50%"`, "+5": `"+5"`, "-": `""`,
	} {
		if got := string(Num(in)); got != want {
			t.Errorf("Num(%q) = %s, want %s", in, got, want)
		}
	}
	for in, want := range map[string]string{
		"val 25000": `{"a":25000}`, "val -1.5e3": `{"a":-1.5e3}`, "val Inf": `{"a":"val Inf"}`, "val nan": `{"a":"val nan"}`,
		"val 0x10p1": `{"a":"val 0x10p1"}`, "val 007": `{"a":"val 007"}`, "val +5": `{"a":"val +5"}`, "val 50%": `{"a":"val 50%"}`,
	} {
		if got := string(Adj([]derive.Adjust{{Name: "a", Fmla: in}})); got != want {
			t.Errorf("Adj(%q) = %s, want %s", in, got, want)
		}
	}
	for _, c := range []struct{ key, in, want string }{
		{"numCol", "3", "3"}, {"numCol", "007", ""}, {"numCol", "+3", ""}, {"numCol", "x", ""},
		{"fontScale", "62.5%", "62.5"}, {"fontScale", "+62.5%", "62.5"}, {"fontScale", "62500", "62.5"},
		{"fontScale", "007%", ""}, {"fontScale", "Inf%", ""}, {"fontScale", "%", ""}, {"fontScale", "+-5%", ""},
		{"lnSpcReduction", "20%", "20"}, {"lnSpcReduction", "0x1p4%", ""},
	} {
		got, ok := BodyValue(c.key, c.in, derive.FormatNum)
		if string(got) != c.want || ok != (c.want != "") {
			t.Errorf("BodyValue(%s, %q) = %s, %v; want %q", c.key, c.in, got, ok, c.want)
		}
	}
}

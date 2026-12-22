package view

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/model"
)

// TestSchemePaint checks that a scheme colour is a CSS variable when a
// variable can have its name, else the displayed colour with the name as
// data.
func TestSchemePaint(t *testing.T) {
	for _, c := range []struct{ val, value, data string }{
		{"accent1", "var(--accent1)", ""},
		{"a);x:y(", "none", "a);x:y( #?"},
	} {
		var col model.Color
		col.Kind, col.Val = "scheme", c.val
		if v, d := paint(&col); v != c.value || d != c.data {
			t.Errorf("paint(%q) = %q, %q; want %q, %q", c.val, v, d, c.value, c.data)
		}
	}
}

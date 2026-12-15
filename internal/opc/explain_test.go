package opc

import (
	"errors"
	"strings"
	"testing"
)

// TestOpenErrorExplain: a file that is not a zip package is an
// OpenError whose Explain names an OLE compound file when it is one,
// without the package prefix or the name; Error keeps the Go form. A
// limit tripping is a LimitError that still matches ErrLimit.
func TestOpenErrorExplain(t *testing.T) {
	compound := append([]byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}, make([]byte, 504)...)
	for _, c := range []struct {
		data []byte
		want string
	}{{compound, "OLE compound file"}, {[]byte("short"), "not a zip package"}, {nil, "not a zip package"}} {
		_, err := OpenBytes(c.data, Limits{})
		oe, ok := errors.AsType[*OpenError](err)
		if !ok || !strings.Contains(oe.Explain(), c.want) || strings.Contains(oe.Explain(), "opc:") || !strings.HasPrefix(err.Error(), "opc: (in memory): ") {
			t.Errorf("want %s: %v", c.want, err)
		}
	}
	err := error(limitf("%d zip entries (limit %d)", 3, 2))
	le, ok := errors.AsType[*LimitError](err)
	if !errors.Is(err, ErrLimit) || !ok || le.Explain() != "the package exceeds a safety limit: 3 zip entries (limit 2)" {
		t.Errorf("limit: %v", err)
	}
}

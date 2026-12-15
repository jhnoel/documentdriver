package ops

import (
	"errors"
	"testing"
)

// TestContainsWriter checks that containsWriter finds its needle at
// every split of the stream into writes, including splits inside the
// needle and one-byte writes, and finds nothing when the needle is
// absent.
func TestContainsWriter(t *testing.T) {
	for _, text := range []string{"<hyperlinks>", "xx<x:hyperlink ref=\"A1\"/>", "hyperlink"} {
		for split := 0; split <= len(text); split++ {
			for _, step := range []int{1, 2, 3, len(text)} {
				c := &containsWriter{needle: []byte("hyperlink")}
				err := writeIn(c, text[:split], step)
				if err == nil {
					err = writeIn(c, text[split:], step)
				}
				if !errors.Is(err, errFound) {
					t.Errorf("%q split at %d, step %d: %v, want errFound", text, split, step, err)
				}
			}
		}
	}
	for _, text := range []string{"", "<sheetData/>", "hyperlin", "yperlink", "hyper link"} {
		c := &containsWriter{needle: []byte("hyperlink")}
		if err := writeIn(c, text, 1); err != nil {
			t.Errorf("%q: %v, want none", text, err)
		}
	}
}

// writeIn writes s to c in writes of step bytes.
func writeIn(c *containsWriter, s string, step int) error {
	for len(s) > 0 {
		n := min(step, len(s))
		if _, err := c.Write([]byte(s[:n])); err != nil {
			return err
		}
		s = s[n:]
	}
	return nil
}

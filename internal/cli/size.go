package cli

import "encoding/json"

// Size returns the number of bytes Marshal would produce for v, so that
// Size(v) equals len(Marshal(v)) and fails exactly when Marshal fails.
// It encodes with the same settings (no HTML escaping) into a counting
// writer and keeps no output, for a reader that sizes each listed entry
// against its output budget.
func Size(v any) (int, error) {
	var c byteCounter
	enc := json.NewEncoder(&c)
	enc.SetEscapeHTML(false)
	if err := enc.Encode(v); err != nil {
		return 0, err
	}
	// Encode ends the value with one newline, which Marshal trims; a
	// compact encoding has no other trailing newline.
	return int(c) - 1, nil
}

// byteCounter is an io.Writer that counts the bytes written to it and
// keeps none.
type byteCounter int

// Write adds len(p) to the count.
func (c *byteCounter) Write(p []byte) (int, error) {
	*c += byteCounter(len(p))
	return len(p), nil
}

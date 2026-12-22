// Package docgen generates each format's document class,
// documentdriver/<format>/__init__.py, with one method per command, and
// the modules every format shares: errors.py (one exception per error
// code), _spec.py (the commands, flags, topics and operation names as
// data) and _formats.py (docs/python-sdk-design.md, section 4). Stub:
// chunk DOCGEN writes it.
package docgen

// Outputs returns the generated files, by repository-relative path.
func Outputs() (map[string][]byte, error) {
	return map[string][]byte{}, nil
}

// Package plangen generates each format's plan builder,
// documentdriver/<format>/plan.py, from the format's operations and
// plan settings (tools/pysdkgen/tables): one method per operation, one
// TypedDict per object a field holds (docs/python-sdk-design.md,
// section 4). Stub: chunk PLANGEN writes it.
package plangen

// Outputs returns the generated files, by repository-relative path.
func Outputs() (map[string][]byte, error) {
	return map[string][]byte{}, nil
}

// Package pytext writes the pieces of Python source both generators of
// tools/pysdkgen need: identifiers, class names, string literals,
// Literal types and docstrings. One rule each, so the generated modules
// agree (docs/python-sdk-design.md, section 4).
package pytext

import (
	"fmt"
	"slices"
	"strings"
)

// keywords are Python's reserved words, 3.8 to 3.14. The soft keywords
// (match, case, type, _) are legal names and are not listed.
var keywords = []string{"False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
	"def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
	"nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield"}

// Ident returns the Python name of a wire name: a plan field (with),
// an operation (text.replace) or a flag (ignore-case). '.' and '-'
// become '_', and a reserved word gets a trailing underscore (with_,
// as_, from_), as PEP 8 writes it. Names of builtins (all, format,
// type) are kept. It returns an error for a name that is still no
// identifier.
func Ident(wire string) (string, error) {
	name := strings.NewReplacer(".", "_", "-", "_").Replace(wire)
	if slices.Contains(keywords, name) {
		name += "_"
	}
	if !isIdent(name) {
		return "", fmt.Errorf("%q gives no Python identifier", wire)
	}
	return name, nil
}

// isIdent reports whether s is an ASCII Python identifier.
func isIdent(s string) bool {
	if s == "" {
		return false
	}
	for i := range len(s) {
		c := s[i]
		letter := c == '_' || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
		if !letter && (i == 0 || c < '0' || c > '9') {
			return false
		}
	}
	return true
}

// Class returns the CamelCase class name of wire names: each is split
// at '.', '_', '-', '[' and ']', and every piece starts with a capital
// (Class("table.format", "format.borders") is TableFormatFormatBorders;
// Class("invalid_json") is InvalidJson).
func Class(wire ...string) string {
	var b strings.Builder
	for _, w := range wire {
		for piece := range strings.FieldsFuncSeq(w, func(r rune) bool { return strings.ContainsRune("._-[]", r) }) {
			b.WriteString(strings.ToUpper(piece[:1]) + piece[1:])
		}
	}
	return b.String()
}

// Quote returns s as a Python string literal in double quotes. Printable
// characters are kept; a backslash, a quote and control characters are
// escaped.
func Quote(s string) string {
	var b strings.Builder
	b.WriteByte('"')
	for _, r := range s {
		switch {
		case r == '\\' || r == '"':
			b.WriteByte('\\')
			b.WriteRune(r)
		case r == '\n':
			b.WriteString(`\n`)
		case r == '\t':
			b.WriteString(`\t`)
		case r < 0x20 || r == 0x7f:
			fmt.Fprintf(&b, `\x%02x`, r)
		case r == 0x2028 || r == 0x2029 || r == 0xfffd:
			fmt.Fprintf(&b, `\u%04x`, r)
		default:
			b.WriteRune(r)
		}
	}
	b.WriteByte('"')
	return b.String()
}

// Literal returns the typing.Literal of values, in the order given:
// Literal["track", "direct"].
func Literal(values []string) string {
	quoted := make([]string, len(values))
	for i, v := range values {
		quoted[i] = Quote(v)
	}
	return "Literal[" + strings.Join(quoted, ", ") + "]"
}

// Doc returns text as a docstring at indent: a raw triple-quoted
// string, each line indented, trailing spaces dropped, ending in a
// newline. A text of one line stays on one line. Three double quotes
// in the text are written as three single quotes, and a backslash at
// its end gets a space after it, so the raw string holds any text.
func Doc(indent, text string) string {
	text = strings.ReplaceAll(strings.TrimSpace(text), `"""`, `'''`)
	if strings.HasSuffix(text, `\`) || strings.HasSuffix(text, `"`) {
		text += " "
	}
	lines := strings.Split(text, "\n")
	if len(lines) == 1 {
		return indent + `r"""` + text + `"""` + "\n"
	}
	var b strings.Builder
	b.WriteString(indent + `r"""`)
	for i, line := range lines {
		line = strings.TrimRight(line, " \t\r")
		if i > 0 && line != "" {
			b.WriteString(indent)
		}
		b.WriteString(line + "\n")
	}
	b.WriteString(indent + `"""` + "\n")
	return b.String()
}

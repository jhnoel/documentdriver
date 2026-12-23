package docgen

import (
	"fmt"
	"regexp"
	"strings"

	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// lineWidth is the longest line signatures and calls are wrapped to.
const lineWidth = 120

// builtins are the builtin names the generated annotations and
// decorators use.
var builtins = []string{"bool", "bytes", "classmethod", "float", "str"}

// imports are the names a document module may import, by module, in the
// order written; a module gets the ones it uses.
var imports = []struct {
	module string
	names  []string
}{
	{"typing", []string{"Literal", "Optional", "Sequence", "Union"}},
	{"", nil},
	{".._document", []string{"Other", "text_bytes"}},
	{".._engine", []string{"Engine"}},
	{".._plan", []string{"PlanInput", "plan_bytes"}},
	{".._results", []string{"Applied", "Created", "EditResult", "Output", "Result"}},
	{".._types", []string{"Files", "Source", "Text"}},
}

// importedNames returns every name of imports.
func importedNames() []string {
	var out []string
	for _, i := range imports {
		out = append(out, i.names...)
	}
	return out
}

// identRE matches an identifier.
var identRE = regexp.MustCompile(`[A-Za-z_][A-Za-z0-9_]*`)

// source is a module's text being written, with the identifiers its
// code (not its docstrings) uses.
type source struct {
	text strings.Builder
	used map[string]bool
}

// code writes a piece of code and records the identifiers in it.
func (s *source) code(text string) {
	s.text.WriteString(text)
	for _, name := range identRE.FindAllString(text, -1) {
		s.used[name] = true
	}
}

// doc writes a docstring.
func (s *source) doc(indent, text string) { s.text.WriteString(pytext.Doc(indent, text)) }

// formatMethods returns the methods of every command of a format that is
// not hidden.
func formatMethods(f tables.Format) ([]method, error) {
	var ms []method
	for _, c := range f.App.Commands {
		if c.Hidden {
			continue
		}
		of, err := methods(f.Name, c)
		if err != nil {
			return nil, fmt.Errorf("command %s: %w", c.Name, err)
		}
		ms = append(ms, of...)
	}
	return ms, nil
}

// documentModule returns <format>/__init__.py: the Document class with
// the methods of every command that is not hidden, and the module-level
// functions.
func documentModule(f tables.Format) (string, error) {
	ms, err := formatMethods(f)
	if err != nil {
		return "", err
	}
	if err := checkNames(ms); err != nil {
		return "", err
	}

	body := &source{used: map[string]bool{}}
	body.code("\n\nclass Document(_Document):\n")
	body.doc("    ", "One "+f.Name+` document, held as an immutable snapshot of its bytes.

Each command of the format is a method. No method changes the document:
an edit returns a new one.`)
	body.code("\n    format = " + pytext.Quote(f.Name) + "\n")
	exported := []string{"Document", "Plan"}
	for _, m := range ms {
		if err := body.method(m); err != nil {
			return "", err
		}
	}
	body.openFunction(f.Name)
	for _, m := range ms {
		if m.class {
			exported = append(exported, m.name)
			if err := body.function(m); err != nil {
				return "", err
			}
		}
	}
	body.helpFunction()

	var quoted []string
	for _, name := range exported {
		quoted = append(quoted, pytext.Quote(name))
	}
	return marker + pytext.Doc("", strings.TrimSpace(f.App.Summary)) + "\n" + body.imports() +
		"\n# open and help are left out: import * would hide the builtins.\n" +
		"__all__ = [" + strings.Join(quoted, ", ") + "]\n" + body.text.String(), nil
}

// imports returns the import statements for the names the code uses.
func (s *source) imports() string {
	var b strings.Builder
	for _, i := range imports {
		if i.module == "" {
			b.WriteString("\n")
			continue
		}
		var names []string
		if i.module == ".._document" {
			names = append(names, "Document as _Document")
		}
		for _, name := range i.names {
			if s.used[name] {
				names = append(names, name)
			}
		}
		if len(names) > 0 {
			b.WriteString("from " + i.module + " import " + strings.Join(names, ", ") + "\n")
		}
	}
	b.WriteString("from .plan import Plan as Plan\n")
	return b.String()
}

// method writes one method of the class.
func (s *source) method(m method) error {
	doc, err := m.docstring(m.see)
	if err != nil {
		return err
	}
	receiver := "self"
	s.code("\n")
	if m.class {
		receiver = "cls"
		s.code("    @classmethod\n")
	}
	s.code(wrap("    def "+m.name+"(", append([]string{receiver}, m.declared()...), ") -> "+m.result+":"))
	s.doc("        ", doc)
	s.code(wrap("        return "+m.call+"(", m.passed, ")"))
	return nil
}

// declared returns the parameters of m as its signature declares them,
// without the receiver.
func (m method) declared() []string {
	var out []string
	for _, p := range m.args {
		out = append(out, p.decl())
	}
	if len(m.keywords) > 0 {
		out = append(out, "*")
	}
	for _, p := range m.keywords {
		out = append(out, p.decl())
	}
	return out
}

// function writes the module-level function of a classmethod, which
// refers to the method for the help.
func (s *source) function(m method) error {
	see := m.see
	if see == "" {
		see = m.name
	}
	doc, err := m.docstring("Document." + see)
	if err != nil {
		return err
	}
	var passed []string
	for _, p := range m.args {
		passed = append(passed, p.name)
	}
	for _, p := range m.keywords {
		passed = append(passed, p.name+"="+p.name)
	}
	s.code("\n\n" + wrap("def "+m.name+"(", m.declared(), ") -> "+strings.Trim(m.result, `"`)+":"))
	s.doc("    ", doc)
	s.code(wrap("    return Document."+m.name+"(", passed, ")"))
	return nil
}

// openFunction writes the module-level open.
func (s *source) openFunction(format string) {
	s.code("\n\ndef open(source: Source, *, engine: Optional[Engine] = None) -> Document:\n")
	s.doc("    ", `Return the `+format+` document at a path, in bytes, or read from a binary file object.

The same as Document.open.`)
	s.code("    return Document.open(source, engine=engine)\n")
}

// helpFunction writes the module-level help.
func (s *source) helpFunction() {
	s.code("\n\ndef help(topic: Optional[str] = None, *, engine: Optional[Engine] = None) -> str:\n")
	s.doc("    ", "Return how to work with the format, or what a method, a topic (\"ops\" lists the operations) or an operation does.")
	s.code("    return Document.help(topic, engine=engine)\n")
}

// wrap returns head, the items joined with ", " and tail as lines of at
// most lineWidth where the items allow it: an item is never broken, and
// a continuation line starts under the first item.
func wrap(head string, items []string, tail string) string {
	var b strings.Builder
	b.WriteString(head)
	col, indent := len(head), len(head)
	for i, item := range items {
		if i == len(items)-1 {
			item += tail
		} else {
			item += ","
		}
		switch {
		case i == 0:
		case col+1+len(item) > lineWidth:
			b.WriteString("\n" + strings.Repeat(" ", indent))
			col = indent
		default:
			b.WriteString(" ")
			col++
		}
		b.WriteString(item)
		col += len(item)
	}
	if len(items) == 0 {
		b.WriteString(tail)
	}
	b.WriteString("\n")
	return b.String()
}

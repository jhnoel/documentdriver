package docgen

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/tools/internal/sdkwords"
)

// docWidth is the width docgen fills its own docstring text to.
const docWidth = 78

// shapeDocs says, for each shape, what the method returns and does, by
// the base-class method its body calls. The table is closed: a shape
// outside it fails generation.
var shapeDocs = map[string]string{
	"_json": "Returns a Result, a read-only mapping of the program's JSON object. " +
		"This document never changes. A refused call raises EngineError.",
	"_text": "Returns the text as a str, decoded as UTF-8; a byte that is not UTF-8 is replaced. " +
		"This document never changes. A refused call raises EngineError.",
	"_bytes": "Returns the bytes as the program gives them, for text in another encoding than UTF-8. " +
		"This document never changes. A refused call raises EngineError.",
	"_file": "Returns an Output: the result, with the bytes of the file made as content; save() writes them to a path. " +
		"This document never changes. A refused call raises EngineError.",
	"_apply": "Returns an Applied: the result, whose document is a new snapshot with the plan applied. " +
		"This document never changes. When the plan changes nothing, written is False and document has this document's bytes. " +
		"A refused plan raises EngineError and yields nothing.",
	"_dry_run": "Returns an EditResult whose dry_run is True and which has no document. " +
		"This document never changes. A refused plan raises EngineError.",
	"_create": "Returns a Created: the result, whose document is the new document, held as a snapshot; its save() writes it to a path. " +
		"Refused input raises EngineError and yields nothing.",
	"_create_dry_run": "Returns an EditResult whose dry_run is True and which has no document. " +
		"Refused input raises EngineError.",
}

// paramDocs says what the parameters docgen adds itself mean.
var paramDocs = map[string]string{
	filesParam.name:  "files holds the files the input names, by plain file name: each its bytes, or a path object to copy it from.",
	engineParam.name: "engine is the settings to run with, which a document made keeps; None is Engine().",
}

// shown returns the type of a keyword argument as its docstring lists it.
func (p param) shown() string {
	typ := p.typ
	if t, ok := strings.CutPrefix(typ, "Optional["); ok {
		typ = strings.TrimSuffix(t, "]")
	}
	if values, ok := strings.CutPrefix(typ, "Literal["); ok {
		return strings.ReplaceAll(strings.TrimSuffix(values, "]"), ", ", " | ")
	}
	return strings.ReplaceAll(typ, `"Document"`, "Document")
}

// docstring returns the docstring of m: its summary line, the paragraph
// of its shape and parameters, what the command does and its keyword
// arguments, or, when see is
// not empty, a reference to the method that has it.
func (m method) docstring(see string) (string, error) {
	_, shape, _ := strings.Cut(m.call, ".")
	about, ok := shapeDocs[shape]
	if !ok {
		return "", fmt.Errorf("method %s has the shape %q, which has no docstring", m.name, shape)
	}
	for _, p := range m.keywords {
		if text := paramDocs[p.name]; text != "" && p.flag == "" {
			about += " " + text
		}
	}
	var options []sdkwords.Option
	for _, p := range m.keywords {
		if p.flag != "" {
			options = append(options, sdkwords.Option{Name: p.name, Type: p.shown(), Doc: p.doc})
		}
	}
	end := m.help
	if len(options) > 0 {
		end += "\n\nKeyword arguments:\n" + sdkwords.List(options)
	}
	if see != "" {
		end = "See " + see + "."
	}
	return m.summary + "\n\n" + fill(about) + "\n\n" + end, nil
}

// sentence returns a command's summary as a sentence: capitalised, with
// a full stop.
func sentence(summary string) string {
	s := strings.TrimSuffix(strings.Join(strings.Fields(summary), " "), ".")
	if s == "" {
		return ""
	}
	return strings.ToUpper(s[:1]) + s[1:] + "."
}

// fill breaks text at spaces into lines of at most docWidth.
func fill(text string) string {
	var lines []string
	for word := range strings.FieldsSeq(text) {
		if n := len(lines); n > 0 && len(lines[n-1])+1+len(word) <= docWidth {
			lines[n-1] += " " + word
			continue
		}
		lines = append(lines, word)
	}
	return strings.Join(lines, "\n")
}

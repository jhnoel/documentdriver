package main

import (
	"errors"
	"os"
	"path/filepath"
	"strings"

	"github.com/jhnoel/documentdriver/internal/repo"
)

// overview returns what help() of a format's module says: the text of
// packaging/js/overview, with the methods in place of its {methods} line.
func overview(format string, ms []method) (string, error) {
	root, err := repo.Root()
	if err != nil {
		return "", err
	}
	src, err := os.ReadFile(filepath.Join(root, "packaging", "js", "overview", format+".txt")) //nolint:gosec // G304: a file of the repository's own package
	if err != nil {
		return "", err
	}
	before, after, ok := strings.Cut(string(src), "{methods}\n")
	if !ok {
		return "", errors.New("the overview has no {methods} line")
	}
	var b strings.Builder
	b.WriteString(before)
	for _, m := range ms {
		if m.shape != "bytes" {
			b.WriteString("  " + m.call(format) + " - " + m.summary + "\n")
		}
	}
	return b.String() + after, nil
}

// call returns how the method is called, with ? after what may be left
// out: doc.find(query, { ignoreCase?, view? }).
func (m method) call(format string) string {
	on := "doc"
	if m.function() {
		on = format
	}
	var args, flags []string
	for _, a := range m.args {
		args = append(args, a.name+map[bool]string{true: "?"}[a.optional])
	}
	for _, f := range m.flags {
		flags = append(flags, f.name+"?")
	}
	if len(flags) > 0 {
		args = append(args, "{ "+strings.Join(flags, ", ")+" }")
	}
	return on + "." + m.name + "(" + strings.Join(args, ", ") + ")"
}

// template returns text as a JavaScript template literal.
func template(text string) string {
	return "`" + strings.NewReplacer("\\", "\\\\", "`", "\\`", "${", "\\${").Replace(text) + "`"
}

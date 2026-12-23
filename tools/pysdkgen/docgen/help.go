package docgen

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/tools/internal/sdkwords"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// overview returns the overview of a format: the text of
// packaging/python/overview, with the methods in place of its {methods}
// line.
func overview(f tables.Format) (string, error) {
	root, err := repo.Root()
	if err != nil {
		return "", err
	}
	src, err := os.ReadFile(filepath.Join(root, "packaging", "python", "overview", f.Name+".txt")) //nolint:gosec // G304: a file of the repository's own package
	if err != nil {
		return "", err
	}
	before, after, ok := strings.Cut(string(src), "{methods}\n")
	if !ok {
		return "", errors.New("the overview has no {methods} line")
	}
	ms, err := formatMethods(f)
	if err != nil {
		return "", err
	}
	var b strings.Builder
	b.WriteString(before)
	for _, m := range ms {
		if m.result != "bytes" {
			b.WriteString("  " + m.example(f.Name) + " - " + strings.TrimSuffix(m.summary, ".") + "\n")
		}
	}
	return b.String() + after, nil
}

// example returns how the method is called: doc.find(query, *,
// ignore_case, view). What may be left out has a default, or stands
// after the star.
func (m method) example(format string) string {
	on := "doc"
	if m.class {
		on = format
	}
	var args []string
	for _, a := range m.args {
		if a.def != "" {
			args = append(args, a.name+"="+a.def)
			continue
		}
		args = append(args, a.name)
	}
	if len(m.keywords) > 0 {
		args = append(args, "*")
	}
	for _, k := range m.keywords {
		args = append(args, k.name)
	}
	return on + "." + m.name + "(" + strings.Join(args, ", ") + ")"
}

// helpModule returns _help.py: what help() says. formats speak the SDK's
// words, programs the program's.
func helpModule(formats, programs []tables.Format) (string, error) {
	var overviews, words strings.Builder
	for i, f := range formats {
		text, err := overview(f)
		if err != nil {
			return "", fmt.Errorf("%s: %w", f.Name, err)
		}
		overviews.WriteString("    " + pytext.Quote(f.Name) + ": (\n")
		for line := range strings.Lines(text) {
			overviews.WriteString("        " + pytext.Quote(line) + "\n")
		}
		overviews.WriteString("    ),\n")
		pairs, err := sdkwords.Pairs(Words, programs[i])
		if err != nil {
			return "", err
		}
		words.WriteString("    " + pytext.Quote(f.Name) + ": (\n")
		for _, p := range pairs {
			words.WriteString("        (" + pytext.Quote(p.Said) + ", " + pytext.Quote(p.Words) + "),\n")
		}
		words.WriteString("    ),\n")
	}
	return marker + pytext.Doc("", `What help() says: OVERVIEWS without a topic, and WORDS, what stands for the
command lines and flags in the program's help on a topic or an operation.`) + `
from typing import Dict, Tuple

__all__ = ["OVERVIEWS", "WORDS"]

OVERVIEWS: Dict[str, str] = {
` + overviews.String() + `}

WORDS: Dict[str, Tuple[Tuple[str, str], ...]] = {
` + words.String() + `}
`, nil
}

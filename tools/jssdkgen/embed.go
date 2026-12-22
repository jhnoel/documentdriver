package main

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"

	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// embedModules are the hand-written modules embed.js is made of, each
// after those it uses.
var embedModules = []string{"errors", "abort", "sha256", "handles", "host-embed", "core", "embedded"}

// blockComment matches a comment that ends on its line, with the space
// after it.
var blockComment = regexp.MustCompile(`/\*\*? .*?\*/ ?`)

// embed renders embed.js: the package as one script for an engine that
// has the language and nothing else. Its value is a function of the
// host, so that it needs no module loader and no global.
func embed() (string, error) {
	root, err := repo.Root()
	if err != nil {
		return "", err
	}
	var b strings.Builder
	b.WriteString("// The package as one script, whose value is a function of its host: see embed.d.ts.\n(given) => {\n\"use strict\";\n")
	for _, name := range embedModules {
		src, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(tree.Dir), "lib", name+".js")) //nolint:gosec // G304: a file of the repository's own package
		if err != nil {
			return "", err
		}
		if name == "core" {
			b.WriteString("const host = embeddedHost(given);\n")
		}
		if err := inline(&b, string(src)); err != nil {
			return "", fmt.Errorf("lib/%s.js: %w", name, err)
		}
	}
	names := make([]string, 0, len(tables.Formats()))
	classes := make([]string, 0, len(tables.Formats()))
	for _, f := range tables.Formats() {
		ms, err := methods(f)
		if err != nil {
			return "", fmt.Errorf("%s: %w", f.Name, err)
		}
		made, err := definition(f.Name, ms)
		if err != nil {
			return "", fmt.Errorf("%s: %w", f.Name, err)
		}
		b.WriteString("const " + f.Name + " = Object.freeze(" + made + ");\n")
		names = append(names, f.Name)
		classes = append(classes, f.Name+": "+f.Name+".Document")
	}
	b.WriteString("return Object.freeze({ " + strings.Join(names, ", ") + ",\n" +
		"open: (source, options) => openAny({ " + strings.Join(classes, ", ") + " }, source, options),\n" +
		"recognise: shortcut(\"recognise\"), version: shortcut(\"version\"), help: shortcut(\"help\"),\n" +
		"toBytes, save, release, Engine, EngineError, EngineFailure, EngineTimeout });\n}\n")
	return b.String(), nil
}

// inline appends a module without its imports, the word export, and its
// comments. It knows the forms the package's modules use: an import on
// one line, and comments that fill their lines or stand between
// slash-stars on one.
func inline(b *strings.Builder, src string) error {
	comment := false
	for line := range strings.Lines(src) {
		text := strings.TrimSpace(line)
		switch {
		case comment:
			comment = !strings.HasSuffix(text, "*/")
			continue
		case strings.HasPrefix(text, "/*") && !strings.Contains(text, "*/"):
			comment = true
			continue
		case text == "" || strings.HasPrefix(text, "//"):
			continue
		case strings.HasPrefix(line, "import "):
			if !strings.HasSuffix(text, ";") {
				return fmt.Errorf("an import over several lines: %s", text)
			}
			continue
		case strings.HasPrefix(line, "export {"), strings.HasPrefix(line, "export *"), strings.HasPrefix(line, "export default"):
			return fmt.Errorf("a form of export this generator does not know: %s", text)
		}
		line = strings.TrimPrefix(line, "export ")
		if line = blockComment.ReplaceAllString(line, ""); strings.TrimSpace(line) != "" {
			b.WriteString(line)
		}
	}
	return nil
}

package main

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/internal/sdkwords"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// param is a positional argument or an option of a method.
type param struct {
	// name is the JavaScript name; flag is the flag an option sets.
	name, flag string
	// kind is what lib/core.js does with the value, typ its type.
	kind, typ string
	// doc is the flag's help.
	doc      string
	optional bool
}

// method is one method of a format's document, or for a command that
// needs no document one function of its module.
type method struct {
	name, command string
	// shape names what lib/core.js does with the call and its result.
	shape string
	// result is the type the promise holds.
	result       string
	args, flags  []param
	fixed        []string
	summary, see string
	// help is what the command does, in the SDK's words.
	help string
}

// function reports whether m is a function of the module, not a method.
func (m method) function() bool { return strings.HasPrefix(m.shape, "create") }

// reserved are the names of a document that no command may take.
var reserved = []string{"base", "constructor", "engine", "format", "help", "open", "save", "toBytes", "toJSON"}

// camel returns a wire name in JavaScript's form: ignore-case is
// ignoreCase.
func camel(name string) (string, error) {
	var b strings.Builder
	for i, word := range strings.FieldsFunc(name, func(r rune) bool { return r == '-' || r == '.' || r == '_' || r == '|' }) {
		for _, r := range word {
			if !(r >= 'a' && r <= 'z' || r >= '0' && r <= '9') {
				return "", fmt.Errorf("%q has no JavaScript name", name)
			}
		}
		if i > 0 {
			word = title(word)
		}
		b.WriteString(word)
	}
	if b.Len() == 0 || b.String()[0] <= '9' {
		return "", fmt.Errorf("%q has no JavaScript name", name)
	}
	return b.String(), nil
}

// title returns s with its first letter, an ASCII one, in upper case.
func title(s string) string { return strings.ToUpper(s[:1]) + s[1:] }

// methods returns the methods of a format, in table order.
func methods(f tables.Format) ([]method, error) {
	var out []method
	seen := map[string]bool{}
	for _, c := range f.App.Commands {
		if c.Hidden || c.Name == "debug" { // the program's own diagnosis of a deck: no part of the contract
			continue
		}
		ms, err := commandMethods(f.Name, c)
		if err != nil {
			return nil, fmt.Errorf("command %s: %w", c.Name, err)
		}
		for _, m := range ms {
			if seen[m.name] || slices.Contains(reserved, m.name) {
				return nil, fmt.Errorf("command %s: the name %s is taken", c.Name, m.name)
			}
			seen[m.name] = true
			out = append(out, m)
		}
	}
	return out, nil
}

// commandMethods returns the methods of command c, by the shape its
// table facts give it (docs/js-sdk-design.md, section 4).
func commandMethods(format string, c *cli.Command) ([]method, error) {
	name, err := camel(c.Name)
	if err != nil {
		return nil, err
	}
	if c.Summary == "" {
		return nil, errors.New("the command has no summary")
	}
	m := method{name: name, command: c.Name, summary: title(strings.Join(strings.Fields(c.Summary), " ")), help: c.Help}
	if m.args, err = arguments(format, c); err != nil {
		return nil, err
	}
	var views []string
	if m.flags, views, err = options(format, c); err != nil {
		return nil, err
	}
	has := func(flag string) bool {
		return slices.ContainsFunc(c.Flags, func(f cli.Flag) bool { return f.Name == flag })
	}
	switch {
	case c.NoDocument || has("dry-run"):
		m.shape, m.result = "apply", "Applied<Document>"
		if c.NoDocument {
			m.shape, m.result = "create", "Created<Document>"
		}
		if c.Name != m.shape || len(m.args) != 1 || !has("out") || !has("dry-run") {
			return nil, errors.New("a command that makes a document is apply or create, with one input, -o and --dry-run")
		}
		dry := m.variant("DryRun", "EditResult", "Checks what "+name+" would do and makes no document")
		dry.shape, dry.fixed = m.shape+"DryRun", []string{"--dry-run"}
		return []method{m, dry}, nil
	case has("out"):
		m.shape, m.result = "file", "Output"
		return []method{m}, nil
	case !c.JSON:
		m.shape, m.result = "text", "string"
		raw := m.variant("Bytes", "Uint8Array", "The same as "+name+", as undecoded bytes")
		raw.shape = "bytes"
		return []method{m, raw}, nil
	}
	m.shape, m.result = "json", "Result"
	out := []method{m}
	for _, view := range views {
		v := m.variant(title(view), "string", "The same as "+name+", as "+strings.ToUpper(view)+" text")
		v.shape, v.fixed = "text", []string{"--format=" + view}
		out = append(out, v)
	}
	return out, nil
}

// variant returns m under its name and suffix, with another result; its
// doc refers to m for what the command does.
func (m method) variant(suffix, result, summary string) method {
	m.see = m.name
	m.name += suffix
	m.result, m.summary, m.help = result, summary, ""
	return m
}

// arguments returns c's positional arguments after the document, by a
// closed table: another name is an error.
func arguments(format string, c *cli.Command) ([]param, error) {
	args := c.Args
	if !c.NoDocument {
		if len(args) == 0 || !strings.HasSuffix(args[0], "."+format) {
			return nil, fmt.Errorf("the first argument is not a .%s document: %q", format, args)
		}
		args = args[1:]
	}
	var out []param
	for i, arg := range slices.Concat(args, c.Optional) {
		p := param{optional: i >= len(args)}
		switch arg {
		case "query", "address":
			p.name, p.kind, p.typ = arg, "string", "string"
		case "part|address":
			p.name, p.kind, p.typ = "partOrAddress", "string", "string"
		case "plan.json|-":
			p.name, p.kind, p.typ = "plan", "plan", "Plan | string | Uint8Array"
		case "doc.html|-":
			p.name, p.kind, p.typ = "html", "text", "string | Uint8Array"
		case "other." + format:
			p.name, p.kind, p.typ = "other", "document", "Document | Source"
		default:
			return nil, fmt.Errorf("argument %q is not in the table of docs/js-sdk-design.md, section 4", arg)
		}
		out = append(out, p)
	}
	return out, nil
}

// options returns c's flags as options, in table order, without the
// hidden ones and those a shape supplies (out, dry-run). A format flag
// chooses between JSON and other views, which are methods of their own.
func options(format string, c *cli.Command) (out []param, views []string, err error) {
	for _, f := range c.Flags {
		if f.Hidden || f.Name == "out" || f.Name == "dry-run" {
			continue
		}
		if f.Name == "format" {
			if !c.JSON || !slices.Contains(f.Enum, "json") {
				return nil, nil, fmt.Errorf("flag --format has no json view to be the default: %q", f.Enum)
			}
			views = slices.DeleteFunc(slices.Clone(f.Enum), func(v string) bool { return v == "json" })
			continue
		}
		p := param{flag: f.Name, doc: f.Help, optional: true}
		if p.name, err = camel(f.Name); err != nil {
			return nil, nil, err
		}
		switch {
		case f.Value == "":
			p.kind, p.typ = "boolean", "boolean"
		case len(f.Enum) > 0:
			p.kind, p.typ = "string", union(f.Enum)
		case strings.HasSuffix(f.Value, "."+format):
			p.kind, p.typ = "document", "Document | Source"
		case f.Value == "n":
			p.kind, p.typ = "number", "number"
		case f.Value == "ids" || f.Value == "ids,sites,glue":
			p.kind, p.typ = "strings", "string | readonly string[]"
		case f.Value == "x,y,w,h":
			p.kind, p.typ = "numbers", "readonly [x: number, y: number, w: number, h: number]"
		case slices.Contains([]string{"slideN", "pageN", "masterN", "sheet:Name", "address"}, f.Value):
			p.kind, p.typ = "string", "string"
		default:
			return nil, nil, fmt.Errorf("flag --%s has the value %q, which is not in the table of docs/js-sdk-design.md, section 4", f.Name, f.Value)
		}
		out = append(out, p)
	}
	return out, views, nil
}

// union returns the type of one of values.
func union(values []string) string {
	quoted := make([]string, len(values))
	for i, v := range values {
		quoted[i] = strconv.Quote(v)
	}
	return strings.Join(quoted, " | ")
}

// module returns the module of a format: what lib/core.js makes of its
// table, under the names it exports.
func module(ms []method, definition string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "\nimport { defineFormat } from \"./lib/core.js\";\n\nexport const { Document, open, help")
	for _, m := range ms {
		if m.function() {
			b.WriteString(", " + m.name)
		}
	}
	b.WriteString(" } = /** @type {any} */ (" + definition + ");\n")
	return b.String()
}

// definition returns the call of lib/core.js that makes a format from
// its table, its overview and the words for what the program's help says.
func definition(format string, ms []method, pairs []sdkwords.Pair) (string, error) {
	text, err := overview(format, ms)
	if err != nil {
		return "", err
	}
	var b strings.Builder
	fmt.Fprintf(&b, "defineFormat(%q, [\n", format)
	for _, m := range ms {
		fmt.Fprintf(&b, "  { name: %q, command: %q, shape: %q, args: [", m.name, m.command, m.shape)
		for i, a := range m.args {
			fmt.Fprintf(&b, "%s[%q, %q%s]", comma(i), a.name, a.kind, map[bool]string{true: ", true"}[a.optional])
		}
		b.WriteString("], flags: [")
		for i, f := range m.flags {
			fmt.Fprintf(&b, "%s[%q, %q, %q]", comma(i), f.name, f.flag, f.kind)
		}
		b.WriteString("]")
		if len(m.fixed) > 0 {
			fmt.Fprintf(&b, ", fixed: [%q]", strings.Join(m.fixed, `", "`))
		}
		b.WriteString(",\n    help: " + template(m.helpText(format)) + " },\n")
	}
	b.WriteString("], " + template(text) + ", [\n")
	for _, p := range pairs {
		fmt.Fprintf(&b, "  [%q, %q],\n", p.Said, p.Words)
	}
	b.WriteString("])")
	return b.String(), nil
}

// comma returns what stands before item i of a list.
func comma(i int) string {
	if i == 0 {
		return ""
	}
	return ", "
}

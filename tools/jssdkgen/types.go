package main

import (
	"fmt"
	"regexp"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// typer writes the interfaces of one module: one per operation, and one
// per object a field holds.
type typer struct {
	names map[string]bool
	decls []string
}

// declarations returns the .d.ts file of a format.
func declarations(f tables.Format, ms []method) (string, error) {
	t := &typer{names: map[string]bool{}}
	for _, n := range []string{"Applied", "Created", "Document", "EditResult", "Engine", "Files", "Json", "Op", "Output", "Plan", "Result", "Source"} {
		t.names[n] = true
	}
	var body, surface strings.Builder
	for _, m := range ms {
		opts, err := t.optionsType(m)
		if err != nil {
			return "", err
		}
		params := make([]string, 0, len(m.args)+1)
		for _, a := range m.args {
			params = append(params, a.name+map[bool]string{true: "?"}[a.optional]+": "+a.typ)
		}
		params = append(params, "options?: "+opts)
		doc := m.summary + ".\n\n" + shapeDocs[m.shape] + helpIntro + "\n\n" + m.help
		if m.see != "" {
			doc = m.summary + ". See {@link " + m.see + "}."
		}
		sig := m.name + "(" + strings.Join(params, ", ") + "): Promise<" + m.result + ">;\n"
		if m.function() {
			surface.WriteString("\n" + comment("", doc) + "export function " + sig)
			continue
		}
		body.WriteString("\n" + comment("  ", doc) + "  " + sig)
	}
	optionTypes := len(t.decls)

	fields, err := t.fields("plan", f.Settings, func(s cli.FieldDoc) (string, error) { return s.Name, nil })
	if err != nil {
		return "", err
	}
	plan := comment("", "A plan: operations that apply together or not at all, in order. Its keys are the program's own.") +
		"export interface Plan {\n" + fields +
		comment("  ", "The base of the document the plan was made for; the program refuses another.") + "  base?: string;\n" +
		comment("  ", "The version of the contract the plan follows.") + "  contract?: number;\n  ops: readonly Op[];\n}\n"
	ops := make([]string, 0, len(f.Ops))
	for _, op := range f.Ops {
		name, err := t.define(op.Name)
		if err != nil {
			return "", err
		}
		at := len(t.decls)
		fields, err := t.fields(op.Name, op.Fields, func(s cli.FieldDoc) (string, error) { return s.Name, nil })
		if err != nil {
			return "", err
		}
		t.decls = slices.Insert(t.decls, at, comment("", cli.OpHelp(op))+"export interface "+name+" {\n  op: "+fmt.Sprintf("%q", op.Name)+";\n"+fields+"}\n")
		ops = append(ops, name)
	}

	imports := []string{"Applied", "BaseDocument", "CallOptions", "EditResult", "Engine", "Json", "Result", "Source"}
	all := body.String() + surface.String() + strings.Join(t.decls, "") + plan
	for _, n := range []string{"Created", "Files", "Output"} {
		if regexp.MustCompile(`\b` + n + `\b`).MatchString(all) {
			imports = append(imports, n)
		}
	}
	slices.Sort(imports)
	return "\nimport type { " + strings.Join(imports, ", ") + " } from \"./lib/types.js\";\n" +
		"import { BaseDocument as Base } from \"./lib/types.js\";\n\n" +
		comment("", "A ."+f.Name+" document that never changes: a call returns facts, or a new document.") +
		"export class Document extends Base {\n  private constructor();\n  static readonly format: \"" + f.Name + "\";\n  readonly format: \"" + f.Name + "\";\n" + body.String() + "}\n\n" +
		comment("", "Opens a document: reads the whole source, once.") +
		"export function open(source: Source, options?: CallOptions & { engine?: Engine }): Promise<Document>;\n\n" +
		comment("", "What it says without a topic is how to work with this format in JavaScript: start there. With a command, a topic (\"ops\" lists the operations) or an operation it is the program's help.") +
		"export function help(topic?: string, options?: CallOptions & { engine?: Engine }): Promise<string>;\n" +
		surface.String() + "\n" + strings.Join(t.decls[:optionTypes], "\n") + "\n" + plan + "\n" +
		comment("", "One operation of a plan, by its op.") + "export type Op =\n  | " + strings.Join(ops, "\n  | ") + ";\n\n" +
		strings.Join(t.decls[optionTypes:], "\n"), nil
}

// shapeDocs says what a method of a shape makes, where the program's
// help speaks of files.
var shapeDocs = map[string]string{
	"apply":  "The result's document is a new one; this one never changes. ",
	"create": "The result's document is the new one. ",
	"file":   "The result's content is the file made. ",
}

// helpIntro stands before the program's help.
const helpIntro = "The program's help follows; its flags are this method's options."

// optionsType defines the options of a method and returns their type. A
// variant that takes the same ones shares them.
func (t *typer) optionsType(m method) (string, error) {
	owner := m.name
	if m.see != "" {
		owner = m.see
	}
	name := title(owner) + "Options"
	files := m.function() || strings.HasPrefix(m.shape, "apply")
	if len(m.flags) == 0 && !files {
		return "CallOptions", nil
	}
	if t.names[name] {
		if m.see == "" {
			return "", fmt.Errorf("the type %s is there twice", name)
		}
		return name, nil
	}
	t.names[name] = true
	b := "export interface " + name + " extends CallOptions {\n"
	for _, f := range m.flags {
		b += comment("  ", f.doc) + "  " + f.name + "?: " + f.typ + ";\n"
	}
	if files {
		b += comment("  ", "The files the input names, by plain file name.") + "  files?: Files;\n"
	}
	if m.function() {
		b += comment("  ", "The settings to run with, which the document made keeps.") + "  engine?: Engine;\n"
	}
	t.decls = append(t.decls, b+"}\n")
	return name, nil
}

// define takes the interface name of a dotted path: edits[] of
// text.revise is TextReviseEdits.
func (t *typer) define(path ...string) (string, error) {
	var name string
	for _, word := range strings.FieldsFunc(strings.Join(path, "."), func(r rune) bool { return strings.ContainsRune(".-_[]", r) }) {
		name += title(word)
	}
	if name == "" || t.names[name] {
		return "", fmt.Errorf("%v: the type name %q is taken", path, name)
	}
	t.names[name] = true
	return name, nil
}

// key matches a key that needs no quotes.
var key = regexp.MustCompile(`^[a-z][a-z0-9_]*$`)

// fields returns the members of an interface, required ones first. name
// gives the key of a field.
func (t *typer) fields(owner string, fs []cli.FieldDoc, name func(cli.FieldDoc) (string, error)) (string, error) {
	var b strings.Builder
	for _, required := range []bool{true, false} {
		for _, f := range fs {
			if f.Required != required {
				continue
			}
			k, err := name(f)
			if err != nil {
				return "", err
			}
			if !key.MatchString(k) {
				return "", fmt.Errorf("%s: the key %q has no form", owner, k)
			}
			typ, err := t.word(owner, f, f.Type)
			if err != nil {
				return "", fmt.Errorf("%s: field %s: %w", owner, f.Name, err)
			}
			doc := strings.TrimSpace(f.Doc)
			if f.Default != "" {
				doc += "\nDefault: " + f.Default + "."
			}
			b.WriteString(comment("  ", doc) + "  " + k + map[bool]string{false: "?"}[required] + ": " + typ + ";\n")
		}
	}
	return b.String(), nil
}

// counted matches the length and the plural of `list of 2 numbers`.
var counted = regexp.MustCompile(`^[0-9]+ (.+?)s?$`)

// values matches a type word that lists its values: before|after.
var values = regexp.MustCompile(`^[a-z_]+(\|[a-z_]+)+$`)

// words is the closed table from the type words of `help <op>` to types.
var words = map[string]string{
	"string": "string", "address": "string", "workbook|sheet:Name": "string",
	"boolean": "boolean",
	"integer": "number", "number": "number", "points": "number", "point": "number",
	"value":                        "Json",
	"address or list of addresses": "string | readonly string[]",
	"html, or a list of html":      "string | readonly string[]",
	"rows of values":               "readonly (readonly Json[])[]",
	`object|"none"`:                `"none" | { readonly [key: string]: Json }`,
}

// word returns the type of a type word for field f, whose Enum and
// Fields refine it, defining the interfaces it needs. A word outside the
// table is an error, so a new plan type is decided first.
func (t *typer) word(owner string, f cli.FieldDoc, word string) (string, error) {
	if item, ok := strings.CutPrefix(word, "list of "); ok {
		if m := counted.FindStringSubmatch(item); m != nil {
			item = m[1]
		}
		typ, err := t.word(owner, f, item)
		if err != nil {
			return "", err
		}
		if strings.Contains(typ, " ") {
			typ = "(" + typ + ")"
		}
		return "readonly " + typ + "[]", nil
	}
	typ, known := words[word]
	names := !known && values.MatchString(word) && !slices.ContainsFunc(strings.Split(word, "|"), func(w string) bool {
		return words[w] != "" || w == "object" || w == "html"
	})
	switch {
	case len(f.Enum) > 0 && (typ == "string" || names):
		return union(f.Enum), nil
	case len(f.Enum) > 0:
		return "", fmt.Errorf("allowed values on the type %q", word)
	case known:
		return typ, nil
	case names:
		return union(strings.Split(word, "|")), nil
	case word == "object" && len(f.Fields) == 0:
		return "Json", nil
	case word == "object":
		return t.object(owner, f)
	}
	return "", fmt.Errorf("the type word %q is not in the table of docs/js-sdk-design.md, section 4", word)
}

// object defines the interface of the object that field f of owner
// holds, before those its own fields need, and returns its name.
func (t *typer) object(owner string, f cli.FieldDoc) (string, error) {
	name, err := t.define(owner, f.Name)
	if err != nil {
		return "", err
	}
	prefix := f.Name + "."
	if strings.HasPrefix(f.Type, "list of ") {
		prefix = f.Name + "[]."
	}
	at := len(t.decls)
	fields, err := t.fields(owner, f.Fields, func(s cli.FieldDoc) (string, error) {
		k, ok := strings.CutPrefix(s.Name, prefix)
		if !ok {
			return "", fmt.Errorf("%s is no key of %s", s.Name, f.Name)
		}
		return k, nil
	})
	if err != nil {
		return "", err
	}
	t.decls = slices.Insert(t.decls, at, comment("", f.Name+" of "+owner+".")+"export interface "+name+" {\n"+fields+"}\n")
	return name, nil
}

// comment returns text as a JSDoc comment, each line after indent.
func comment(indent, text string) string {
	text = strings.ReplaceAll(strings.TrimSpace(text), "*/", "*\u200b/")
	if text == "" {
		return ""
	}
	if !strings.Contains(text, "\n") {
		return indent + "/** " + text + " */\n"
	}
	out := indent + "/**\n"
	for line := range strings.SplitSeq(text, "\n") {
		out += strings.TrimRight(indent+" * "+line, " ") + "\n"
	}
	return out + indent + " */\n"
}

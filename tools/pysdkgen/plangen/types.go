package plangen

import (
	"fmt"
	"regexp"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
)

// generator collects what the types of one module need: the typing
// names to import and the TypedDicts, in the order they are defined.
type generator struct {
	used    map[string]bool
	classes []string
	defined map[string]string
	dicts   []string
}

// newGenerator returns a generator for one module. The names the module
// itself binds are taken, so no TypedDict can hide one.
func newGenerator() *generator {
	g := &generator{used: map[string]bool{}, defined: map[string]string{}}
	for _, name := range append([]string{"Plan", "Json"}, typingNames...) {
		g.defined[name] = "the module's own " + name
	}
	return g
}

// typingNames are the names of typing a module may import, in import
// order.
var typingNames = []string{"Literal", "Mapping", "Optional", "Sequence", "TypedDict", "Union"}

// typing records that the module uses a name of typing and returns it.
func (g *generator) typing(name string) string {
	g.used[name] = true
	return name
}

// json records that the module uses Json and returns the name.
func (g *generator) json() string {
	g.used["Json"] = true
	return "Json"
}

// imports returns the import lines for the names used so far.
func (g *generator) imports() string {
	names := slices.DeleteFunc(slices.Clone(typingNames), func(n string) bool { return !g.used[n] })
	out := "from .._plan import Plan as _Plan\n"
	if g.used["Json"] {
		out += "from .._types import Json\n"
	}
	if len(names) > 0 {
		out = "from typing import " + strings.Join(names, ", ") + "\n\n" + out
	}
	return out
}

// countedList matches the length and the plural of `list of 2 numbers`.
var countedList = regexp.MustCompile(`^[0-9]+ (.+)$`)

// bareNames matches a type word that lists its values: before|after.
var bareNames = regexp.MustCompile(`^[a-z_]+(\|[a-z_]+)+$`)

// fieldType returns the Python type of a field of owner (an operation,
// or "plan"), defining the TypedDicts it needs.
func (g *generator) fieldType(owner string, f cli.FieldDoc) (string, error) {
	typ, err := g.wordType(owner, f, f.Type)
	if err != nil {
		return "", fmt.Errorf("%s: field %s: %w", owner, f.Name, err)
	}
	return typ, nil
}

// wordType returns the Python type of a type word of `help <op>`, for
// field f, whose Enum and Fields refine it. The table is closed: a word
// it does not hold is an error, so a new plan type is decided in
// docs/python-sdk-design.md (section 4, "Type words") first.
func (g *generator) wordType(owner string, f cli.FieldDoc, word string) (string, error) {
	if item, ok := strings.CutPrefix(word, "list of "); ok {
		if m := countedList.FindStringSubmatch(item); m != nil {
			item = m[1]
			if item != "points" { // the one word that is a plural itself
				item = strings.TrimSuffix(item, "s")
			}
		}
		typ, err := g.wordType(owner, f, item)
		if err != nil {
			return "", err
		}
		return g.typing("Sequence") + "[" + typ + "]", nil
	}
	if len(f.Enum) > 0 {
		if word != "string" && word != "address" && !valueNames(word) {
			return "", fmt.Errorf("allowed values on the type %q", word)
		}
		g.typing("Literal")
		return pytext.Literal(f.Enum), nil
	}
	switch word {
	case "string", "address", "workbook|sheet:Name":
		return "str", nil
	case "boolean":
		return "bool", nil
	case "integer":
		return "int", nil
	case "number", "points":
		return "float", nil
	case "value":
		return g.json(), nil
	case "address or list of addresses", "html, or a list of html":
		return g.typing("Union") + "[str, " + g.typing("Sequence") + "[str]]", nil
	case "rows of values":
		return g.typing("Sequence") + "[" + g.typing("Sequence") + "[" + g.json() + "]]", nil
	case `object|"none"`:
		return g.typing("Union") + "[" + g.typing("Literal") + `["none"], ` + g.typing("Mapping") + "[str, " + g.json() + "]]", nil
	case "object":
		if len(f.Fields) == 0 {
			return g.json(), nil
		}
		return g.typedDict(owner, f)
	}
	if valueNames(word) {
		g.typing("Literal")
		return pytext.Literal(strings.Split(word, "|")), nil
	}
	return "", fmt.Errorf("the type word %q is not in the table of docs/python-sdk-design.md, section 4", word)
}

// typeWords are the words that name a type: joined by |, they are a
// union of types and not a list of values.
var typeWords = []string{"string", "address", "boolean", "integer", "number", "points", "value", "object", "html"}

// valueNames reports whether a type word lists the values it allows
// (before|after).
func valueNames(word string) bool {
	return bareNames.MatchString(word) &&
		!slices.ContainsFunc(strings.Split(word, "|"), func(n string) bool { return slices.Contains(typeWords, n) })
}

// typedDict defines the TypedDict of the object field f of owner holds,
// after those its own fields need, and returns its name. Optional keys
// are the annotations of a class with total=False; required keys, and
// optional keys that are reserved words, are in the functional form,
// which takes any key. An object with keys of one kind is the one
// TypedDict; any other is a class over a private base for each
// functional kind (_XRequired, _XReserved).
func (g *generator) typedDict(owner string, f cli.FieldDoc) (string, error) {
	name := pytext.Class(owner, f.Name)
	var required, reserved, optional []string
	seen := map[string]bool{}
	for _, sub := range f.Fields {
		key, err := leaf(f, sub)
		if err != nil {
			return "", err
		}
		if seen[key] {
			return "", fmt.Errorf("the key %s is there twice", key)
		}
		seen[key] = true
		typ, err := g.fieldType(owner, sub)
		if err != nil {
			return "", err
		}
		ident, err := pytext.Ident(key)
		switch {
		case sub.Required:
			required = append(required, pytext.Quote(key)+": "+typ)
		case err != nil:
			return "", err
		case ident == key:
			optional = append(optional, key+": "+typ)
		case ident == key+"_":
			reserved = append(reserved, pytext.Quote(key)+": "+typ)
		default:
			return "", fmt.Errorf("the optional key %q is no Python name", key)
		}
	}
	if err := g.define(name, owner+" "+f.Name); err != nil {
		return "", err
	}
	g.classes = append(g.classes, name)
	g.typing("TypedDict")

	// The functional form takes no docstring: a comment says what it is.
	comment := "# " + objectPlace(owner, f) + ".\n"
	switch {
	case len(reserved)+len(optional) == 0:
		g.dicts = append(g.dicts, comment+functional(name, required, ""))
		return name, nil
	case len(required)+len(optional) == 0:
		g.dicts = append(g.dicts, comment+functional(name, reserved, ", total=False"))
		return name, nil
	}
	var bases []string
	if len(required) > 0 {
		bases = append(bases, "_"+name+"Required")
		g.dicts = append(g.dicts, functional("_"+name+"Required", required, ""))
	}
	if len(reserved) > 0 {
		bases = append(bases, "_"+name+"Reserved")
		g.dicts = append(g.dicts, functional("_"+name+"Reserved", reserved, ", total=False"))
	}
	if len(bases) == 0 {
		bases = []string{"TypedDict"}
	}
	class := "class " + name + "(" + strings.Join(bases, ", ") + ", total=False):\n" + pytext.Doc("    ", objectDoc(owner, f))
	if len(optional) > 0 {
		class += "\n    " + strings.Join(optional, "\n    ") + "\n"
	}
	g.dicts = append(g.dicts, class)
	return name, nil
}

// functional returns the functional form of a TypedDict: its name, its
// keys with their types, and what follows them (", total=False").
func functional(name string, keys []string, total string) string {
	return name + " = TypedDict(" + pytext.Quote(name) + ", {\n    " + strings.Join(keys, ",\n    ") + ",\n}" + total + ")\n"
}

// define takes a class name for what, or fails if the module has it.
func (g *generator) define(name, what string) error {
	if other, ok := g.defined[name]; ok {
		return fmt.Errorf("%s and %s are both the class %s", other, what, name)
	}
	g.defined[name] = what
	return nil
}

// objectDoc returns the docstring of a TypedDict: where the object
// goes, what the table says of it, and its keys as help lists them,
// named from the object on.
func objectDoc(owner string, f cli.FieldDoc) string {
	return cli.OpHelp(cli.OpDoc{Name: objectPlace(owner, f), Summary: f.Doc, Fields: trimPaths(f.Fields, f.Name+separator(f))})
}

// objectPlace says where an object goes: "One object of edits in
// text.revise".
func objectPlace(owner string, f cli.FieldDoc) string {
	if owner == "plan" {
		owner = "a plan"
	}
	if separator(f) == "[]." {
		return "One object of " + f.Name + " in " + owner
	}
	return "The object " + f.Name + " in " + owner
}

// trimPaths returns fields with prefix cut from their paths, at every
// depth.
func trimPaths(fields []cli.FieldDoc, prefix string) []cli.FieldDoc {
	out := slices.Clone(fields)
	for i := range out {
		out[i].Name = strings.TrimPrefix(out[i].Name, prefix)
		out[i].Fields = trimPaths(out[i].Fields, prefix)
	}
	return out
}

// separator returns what stands between the path of f and a key of the
// object it holds.
func separator(f cli.FieldDoc) string {
	if strings.HasPrefix(f.Type, "list of ") {
		return "[]."
	}
	return "."
}

// leaf returns the key of sub inside the object f holds: its path after
// f's own (`edits[].select` in `edits` is select).
func leaf(f, sub cli.FieldDoc) (string, error) {
	key, ok := strings.CutPrefix(sub.Name, f.Name+separator(f))
	if !ok || key == "" || strings.ContainsAny(key, ".[]") {
		return "", fmt.Errorf("%s is no key of %s", sub.Name, f.Name)
	}
	return key, nil
}

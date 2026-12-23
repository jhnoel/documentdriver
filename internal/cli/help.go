package cli

import (
	"fmt"
	"reflect"
	"slices"
	"strings"
)

// OpDoc is one operation in the reference a format's op table generates.
type OpDoc struct {
	// Name is the operation name; Summary one line or paragraph about it.
	Name, Summary string
	// Fields are its plan fields.
	Fields []FieldDoc
	// Rules are its validation rules, as sentences.
	Rules []string
	// Example is the operation as a plan holds it, or "".
	Example string
}

// Example returns the example of the operation op among examples, one JSON
// object a line that starts with its op, or "" when there is none.
func Example(examples, op string) string {
	for line := range strings.Lines(examples) {
		if strings.HasPrefix(line, `{"op": "`+op+`"`) {
			return strings.TrimSpace(line)
		}
	}
	return ""
}

// FieldDoc is one field of an operation.
type FieldDoc struct {
	Name, Type, Doc string
	Required        bool
	Default         string
	Enum            []string
	// Fields are the fields of the object the field holds, or of each
	// object in its list, named by path (`edits[].select`, `box.width`);
	// empty for any other type.
	Fields []FieldDoc
}

// FieldDocs describes the plan fields of a spec struct type from its
// tags: json (the name), doc, default and enum (comma-separated; an
// entry "a=b" documents a). typeName names a field's type for the
// reference; nil uses TypeName. A field typeName calls "object" or
// "list of object" also lists the fields of that object.
func FieldDocs(t reflect.Type, typeName func(reflect.Type) string) []FieldDoc {
	if typeName == nil {
		typeName = TypeName
	}
	return fieldDocs(t, typeName, "", map[reflect.Type]bool{t: true})
}

// fieldDocs is FieldDocs for the fields of t named under prefix. seen
// holds the struct types being described, so a type that holds itself
// is listed once.
func fieldDocs(t reflect.Type, typeName func(reflect.Type) string, prefix string, seen map[reflect.Type]bool) []FieldDoc {
	var out []FieldDoc
	for _, f := range Fields(t) {
		if f.Name == "op" {
			continue
		}
		fd := FieldDoc{Name: prefix + f.Name, Type: typeName(f.Type), Doc: f.Tag.Get("doc"), Required: f.Required || f.Needed}
		if def, ok := f.Tag.Lookup("default"); ok && def != "null" {
			fd.Default = def
		}
		if enum := f.Tag.Get("enum"); enum != "" {
			for e := range strings.SplitSeq(enum, ",") {
				name, _, _ := strings.Cut(e, "=")
				fd.Enum = append(fd.Enum, name)
			}
		}
		if sub, sep := objectOf(f.Type, fd.Type); sub != nil && !seen[sub] {
			seen[sub] = true
			fd.Fields = fieldDocs(sub, typeName, fd.Name+sep, seen)
			delete(seen, sub)
		}
		out = append(out, fd)
	}
	return out
}

// objectOf returns the struct type a field of type t holds when the
// reference calls it typ "object" or "list of object", with the
// separator its fields' paths take ("." or "[]."); nil otherwise.
func objectOf(t reflect.Type, typ string) (reflect.Type, string) {
	sep := "."
	if typ == "list of object" {
		sep = "[]."
	} else if typ != "object" {
		return nil, ""
	}
	for t.Kind() == reflect.Pointer {
		t = t.Elem()
	}
	if sep == "[]." {
		if t.Kind() != reflect.Slice {
			return nil, ""
		}
		t = t.Elem()
		for t.Kind() == reflect.Pointer {
			t = t.Elem()
		}
	}
	if t.Kind() != reflect.Struct || len(Fields(t)) == 0 || reflect.PointerTo(t).Implements(planDecoderType) {
		return nil, ""
	}
	return t, sep
}

// planDecoderType is PlanDecoder: a type with its own wire form, whose
// Go fields are not the fields a plan writes.
var planDecoderType = reflect.TypeFor[PlanDecoder]()

// HelpTyper is a plan field type that names its own help type, for a
// field that takes more than one JSON form ("none" or an object).
type HelpTyper interface{ HelpType() string }

var helpTyperType = reflect.TypeFor[HelpTyper]()

// TypeName names a Go type as a plan reader sees it.
func TypeName(t reflect.Type) string {
	if t.Kind() != reflect.Pointer && t.Implements(helpTyperType) {
		return reflect.Zero(t).Interface().(HelpTyper).HelpType()
	}
	if reflect.PointerTo(t).Implements(optionalType) {
		if f, ok := t.FieldByName("V"); ok {
			return TypeName(f.Type)
		}
	}
	switch t.Kind() {
	case reflect.Pointer:
		return TypeName(t.Elem())
	case reflect.String:
		return "string"
	case reflect.Bool:
		return "boolean"
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64,
		reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return "integer"
	case reflect.Float32, reflect.Float64:
		return "number"
	case reflect.Slice:
		return "list of " + TypeName(t.Elem())
	case reflect.Array:
		return fmt.Sprintf("list of %d %ss", t.Len(), TypeName(t.Elem()))
	case reflect.Map, reflect.Struct:
		return "object"
	}
	return "value"
}

// OpsHelp is the `help ops` text: every operation on one line with its
// fields, required ones first and optional ones in brackets.
func OpsHelp(tool, intro string, ops []OpDoc) string {
	var b strings.Builder
	if intro != "" {
		b.WriteString(strings.TrimSpace(intro) + "\n\n")
	}
	width := 0
	for _, op := range ops {
		width = max(width, len(op.Name))
	}
	for _, op := range ops {
		var req, opt []string
		for _, f := range op.Fields {
			if f.Required {
				req = append(req, f.Name)
			} else {
				opt = append(opt, f.Name)
			}
		}
		line := strings.Join(req, ", ")
		if len(opt) > 0 {
			if line != "" {
				line += " "
			}
			line += "[" + strings.Join(opt, ", ") + "]"
		}
		fmt.Fprintf(&b, "%-*s  %s\n", width, op.Name, line)
	}
	fmt.Fprintf(&b, "\n`%s` gives one operation's fields, types and rules.\n", Spell(tool, "help <op>"))
	return b.String()
}

// OpHelp is the `help <op>` text. An object whose fields are those of one
// before it refers to that one.
func OpHelp(op OpDoc) string {
	var b strings.Builder
	b.WriteString(op.Name + "\n")
	if op.Summary != "" {
		b.WriteString("\n" + strings.TrimSpace(op.Summary) + "\n")
	}
	if op.Example != "" {
		b.WriteString("\nexample:\n  " + op.Example + "\n")
	}
	if len(op.Fields) > 0 {
		b.WriteString("\nfields:\n")
	}
	seen := map[string]string{}
	for _, f := range op.Fields {
		writeFieldHelp(&b, f, "  ", 18, seen)
	}
	if len(op.Rules) > 0 {
		b.WriteString("\nrules:\n")
		for _, r := range op.Rules {
			b.WriteString("  " + r + "\n")
		}
	}
	return b.String()
}

// relative returns fields with their paths counted from the object that
// holds them, whose own path has n bytes.
func relative(fields []FieldDoc, n int) []FieldDoc {
	out := slices.Clone(fields)
	for i := range out {
		out[i].Name = out[i].Name[n:]
		out[i].Fields = relative(out[i].Fields, n)
	}
	return out
}

// writeFieldHelp writes one field's line of `help <op>`, indented and
// padded to width, then the fields of the object it holds, two spaces
// further in, or the path of the field before it that has the same ones.
// seen holds that path by the fields' text.
func writeFieldHelp(b *strings.Builder, f FieldDoc, indent string, width int, seen map[string]string) {
	kind := f.Type
	if len(f.Enum) > 0 {
		kind = strings.Join(f.Enum, "|")
	}
	need := "optional"
	switch {
	case f.Required:
		need = "required"
	case f.Default != "":
		need = "default " + f.Default
	}
	fmt.Fprintf(b, "%s%-*s %s, %s", indent, width, f.Name, kind, need)
	if f.Doc != "" {
		b.WriteString(". " + f.Doc)
	}
	if len(f.Fields) > 1 {
		block := fmt.Sprintf("%+v", relative(f.Fields, len(f.Name)))
		if same, ok := seen[block]; ok {
			b.WriteString(" Its fields are those of " + same + ".\n")
			return
		}
		seen[block] = f.Name
	}
	b.WriteString("\n")
	for _, sub := range f.Fields {
		writeFieldHelp(b, sub, indent+"  ", max(width-2, 1), seen)
	}
}

package ops

import (
	"reflect"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// Plan is a decoded, validated and normalised docx plan.
type Plan struct {
	// Base is the hash of the document the plan was written against.
	Base SourceHash `json:"base"`
	// Author is the name revisions and comments are recorded under.
	Author string `json:"author"`
	// ChangeMode is track or direct.
	ChangeMode ChangeMode `json:"change_mode"`
	// Redline is how the operations mark their replacements in track mode:
	// auto (also when empty) or exact.
	Redline Redline `json:"redline,omitzero" plan:"optional"`
	// Styles declares new styles before the operations.
	Styles []StyleDefinition `json:"styles,omitzero" plan:"optional"`
	// Ops are the operations, in order.
	Ops []Op `json:"ops"`
}

// Op is one operation of a plan.
type Op struct {
	// Name is the op tag; Spec is its fields.
	Name string
	Spec Spec
}

// Def returns the operation's table entry.
func (o Op) Def() *OpDef {
	d, ok := Lookup(o.Name)
	if !ok {
		return &OpDef{Name: o.Name}
	}
	return d
}

// DecodePlan implements cli.PlanDecoder: the op member names the
// operation, the others are its fields.
func (o *Op) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if v.Kind != cli.Object {
		bad(d, v, path, "an operation is an object, found %s", v.Kind)
		return
	}
	t := v.Get("op")
	if t == nil {
		bad(d, v, cli.Join(path, "op"), "missing field \"op\"")
		return
	}
	name, ok := planString(d, t, cli.Join(path, "op"))
	if !ok {
		return
	}
	def, ok := Lookup(name)
	if !ok {
		bad(d, t, cli.Join(path, "op"), "unknown operation %q (%s lists them)", name, cli.Spell("docx", "help ops"))
		return
	}
	spec := def.New()
	decodeSpec(d, v, path, spec)
	*o = Op{Name: name, Spec: spec}
}

// encodeJSON returns the operation with its op name as an object.
func (o Op) encodeJSON() *value {
	out := encodeStruct(reflect.ValueOf(o.Spec).Elem())
	out.m = append(out.m, member{key: "op", val: &value{kind: kString, s: o.Name}})
	return out
}

// Diagnostic is why a plan built from Go values was rejected.
type Diagnostic struct {
	// Code is empty_plan, invalid_author, refused_in_mode, invalid_plan or
	// invalid_operation.
	Code string `json:"code"`
	// Message says what is wrong.
	Message string `json:"message"`
	// Path names the offending value ("ops[2].format.width"), if any.
	Path string `json:"path,omitempty"`
}

// Error returns the message.
func (d *Diagnostic) Error() string { return d.Message }

// validate checks a plan built from Go values: empty plan, empty author,
// styles, then each operation's rules; it normalises the operations it
// accepts.
func validate(p *Plan) *Diagnostic {
	if len(p.Ops) == 0 {
		return &Diagnostic{Code: "empty_plan", Message: "plan must contain at least one operation", Path: "ops"}
	}
	if p.Author == "" {
		return &Diagnostic{Code: "invalid_author", Message: "author must not be empty", Path: "author"}
	}
	if ds := p.styleErrors(); len(ds) > 0 {
		return ds[0]
	}
	for i, op := range p.Ops {
		d := op.Def()
		at := "ops[" + strconv.Itoa(i) + "]"
		if code, msg, path, bad := d.check(op.Spec); bad {
			return &Diagnostic{Code: code, Message: msg, Path: cli.Join(at, path)}
		}
		if d.Normalize != nil {
			d.Normalize(op.Spec)
		}
	}
	return nil
}

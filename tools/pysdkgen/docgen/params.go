package docgen

import (
	"fmt"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
)

// param is one parameter of a generated method.
type param struct {
	// name is the Python name, typ the annotation, def the default (""
	// for a required parameter).
	name, typ, def string
	// flag is the flag it sets ("--view"); "" for an argument.
	flag string
	// value is the expression the method's body passes on.
	value string
	// doc is what the flag does, in the SDK's words.
	doc string
}

// decl returns the parameter as the signature declares it.
func (p param) decl() string {
	s := p.name + ": " + p.typ
	if p.def != "" {
		s += " = " + p.def
	}
	return s
}

// optional returns an Optional[typ] parameter that defaults to None and
// is passed on as it is.
func optional(name, typ, flag string) param {
	return param{name: name, typ: "Optional[" + typ + "]", def: "None", flag: flag, value: name}
}

// filesParam and engineParam are the parameters the shapes that take a plan or
// make a document add.
var (
	filesParam  = param{name: "files", typ: "Optional[Files]", def: "None", value: "files"}
	engineParam = param{name: "engine", typ: "Optional[Engine]", def: "None", value: "engine"}
)

// positional returns the parameter of a positional argument that is not
// the command's document, by the closed table of the design.
func positional(format, arg string, omittable bool) (param, error) {
	var p param
	switch arg {
	case "query", "address":
		p = param{name: arg, typ: "str", value: arg}
	case "part|address":
		p = param{name: "part_or_address", typ: "str", value: "part_or_address"}
	case "plan.json|-":
		p = param{name: "plan", typ: "PlanInput", value: "plan_bytes(plan, " + pytext.Quote(format) + ")"}
	case "doc.html|-":
		p = param{name: "html", typ: "Text", value: "text_bytes(html)"}
	case "other." + format:
		p = param{name: "other", typ: `Union["Document", Source]`, value: "Other(other)"}
	default:
		return param{}, fmt.Errorf("argument %q has no parameter in the table of docs/python-sdk-design.md, section 4", arg)
	}
	if omittable {
		p.typ, p.def = "Optional["+p.typ+"]", "None"
	}
	return p, nil
}

// arguments returns the parameters of c's positional arguments, without
// the document a command of an existing document takes first. An
// omittable argument must be the only one: the bodies pass it or
// nothing.
func arguments(format string, c *cli.Command) ([]param, error) {
	args := c.Args
	if !c.NoDocument {
		if len(args) == 0 || !strings.HasSuffix(args[0], "."+format) {
			return nil, fmt.Errorf("the first argument is not a .%s document: %q", format, args)
		}
		args = args[1:]
	}
	if len(c.Optional) > 0 && len(args)+len(c.Optional) > 1 {
		return nil, fmt.Errorf("optional arguments %q beside others have no shape", c.Optional)
	}
	var out []param
	for i, arg := range slices.Concat(args, c.Optional) {
		p, err := positional(format, arg, i >= len(args))
		if err != nil {
			return nil, err
		}
		out = append(out, p)
	}
	return out, nil
}

// flagParam returns the keyword parameter of a flag, by the closed
// table of the design.
func flagParam(format string, f cli.Flag) (param, error) {
	name, err := pytext.Ident(f.Name)
	if err != nil {
		return param{}, err
	}
	flag := "--" + f.Name
	switch {
	case f.Value == "":
		return param{name: name, typ: "bool", def: "False", flag: flag, value: name}, nil
	case len(f.Enum) > 0:
		return optional(name, pytext.Literal(f.Enum), flag), nil
	case strings.HasSuffix(f.Value, "."+format):
		p := optional(name, `Union["Document", Source]`, flag)
		p.value = "None if " + name + " is None else Other(" + name + ")"
		return p, nil
	}
	switch f.Value {
	case "n":
		// The table does not say whether n is an integer, so each such
		// flag is listed; a new one fails generation.
		if typ, ok := map[string]string{"limit": "int", "scale": "float"}[f.Name]; ok {
			return optional(name, typ, flag), nil
		}
	case "ids", "ids,sites,glue":
		return optional(name, "Union[str, Sequence[str]]", flag), nil
	case "x,y,w,h":
		return optional(name, "Sequence[float]", flag), nil
	case "slideN", "pageN", "masterN", "sheet:Name", "address":
		return optional(name, "str", flag), nil
	}
	return param{}, fmt.Errorf("flag %s has the value %q, which has no type in the table of docs/python-sdk-design.md, section 4", flag, f.Value)
}

// flagParams returns the keyword parameters of c's flags, in table
// order, without the hidden ones and the two the shapes supply (out,
// dry-run). A format flag that chooses between JSON and other views is
// no parameter: the others are returned as views, each a method of its
// own, and at is where the flag stands among the parameters.
func flagParams(format string, c *cli.Command) (params []param, views []string, at int, err error) {
	for _, f := range c.Flags {
		switch {
		case f.Hidden || f.Name == "out" || f.Name == "dry-run":
			continue
		case f.Name == "format":
			if !c.JSON || !slices.Contains(f.Enum, "json") {
				return nil, nil, 0, fmt.Errorf("flag --format has no json view to be the default: %q", f.Enum)
			}
			at = len(params)
			for _, v := range f.Enum {
				if v != "json" {
					views = append(views, v)
				}
			}
			continue
		}
		p, err := flagParam(format, f)
		if err != nil {
			return nil, nil, 0, err
		}
		p.doc = f.Help
		params = append(params, p)
	}
	return params, views, at, nil
}

// hasFlag reports whether c has the named flag.
func hasFlag(c *cli.Command, name string) bool {
	return slices.ContainsFunc(c.Flags, func(f cli.Flag) bool { return f.Name == name })
}

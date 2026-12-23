package docgen

import (
	"errors"
	"fmt"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
)

// method is one generated method of a Document class.
type method struct {
	name string
	// class marks a classmethod, which also gets a module-level function.
	class bool
	// args are the positional parameters, keywords the keyword-only ones.
	args, keywords []param
	// result is the return annotation.
	result string
	// call is the base-class method the body calls, passed its arguments.
	call   string
	passed []string
	// summary is the docstring's first line, and help the program's help
	// text of the command.
	summary, help string
	// see names the method whose docstring has the help, when this one
	// leaves it out.
	see string
}

// baseNames are the public names of _document.Document, which no
// command's method may take (TestBaseNames holds them to the module).
var baseNames = []string{"base", "close", "engine", "format", "help", "open", "save", "to_bytes", "with_engine"}

// methods returns the methods of command c, by the shape its table
// facts give it (docs/python-sdk-design.md, section 4).
func methods(format string, c *cli.Command) ([]method, error) {
	name, err := pytext.Ident(c.Name)
	if err != nil {
		return nil, err
	}
	args, err := arguments(format, c)
	if err != nil {
		return nil, err
	}
	flags, views, at, err := flagParams(format, c)
	if err != nil {
		return nil, err
	}
	base := method{name: name, args: args, keywords: flags, summary: sentence(c.Summary), help: c.WithoutPlace().HelpText(format)}
	if base.summary == "" {
		return nil, errors.New("the command has no summary")
	}
	takesInput := slices.ContainsFunc(c.Args, func(a string) bool { return strings.HasSuffix(a, "|-") })
	switch {
	case c.NoDocument:
		return createMethods(c, base)
	case hasFlag(c, "dry-run") && takesInput:
		return applyMethods(c, base)
	case hasFlag(c, "out"):
		return []method{base.sending("", "Output", "_file", c.Name, flagPairs(flags))}, nil
	case !c.JSON:
		raw := base.sending("_bytes", "bytes", "_bytes", c.Name, flagPairs(flags))
		raw.summary = "The same as " + name + ", as undecoded bytes."
		return []method{base.sending("", "str", "_text", c.Name, flagPairs(flags)), raw}, nil
	}
	out := []method{base.sending("", "Result", "_json", c.Name, flagPairs(flags))}
	for _, view := range views {
		suffix, err := pytext.Ident(view)
		if err != nil {
			return nil, err
		}
		pairs := slices.Insert(flagPairs(flags), at, `("--format", `+pytext.Quote(view)+")")
		m := base.sending("_"+suffix, "str", "_text", c.Name, pairs)
		m.summary = "The same as " + name + ", as " + strings.ToUpper(view) + " text."
		out = append(out, m)
	}
	return out, nil
}

// sending returns m under its name and suffix, returning result: its
// body passes the command, the flag pairs and the arguments to the
// base-class method call.
func (m method) sending(suffix, result, call, command string, pairs []string) method {
	m.name += suffix
	m.result, m.call = result, "self."+call
	m.passed = []string{pytext.Quote(command)}
	if len(pairs) > 0 || len(m.args) > 0 {
		m.passed = append(m.passed, tuple(pairs)...)
	}
	if len(m.args) == 1 && m.args[0].def == "None" {
		m.passed = append(m.passed, "() if "+m.args[0].name+" is None else ("+m.args[0].value+",)")
		return m
	}
	var values []string
	for _, a := range m.args {
		values = append(values, a.value)
	}
	if len(values) > 0 {
		m.passed = append(m.passed, tuple(values)...)
	}
	return m
}

// applyMethods returns apply and apply_dry_run for a command that
// applies a plan to its document. The base class encodes the plan.
func applyMethods(c *cli.Command, m method) ([]method, error) {
	if c.Name != "apply" || len(m.args) != 1 || m.args[0].name != "plan" || !hasFlag(c, "out") {
		return nil, errors.New("a command with --dry-run and an input argument must be apply <document> <plan.json|-> with -o")
	}
	m.passed = append([]string{"plan"}, tuple(flagPairs(m.keywords))...)
	m.passed = append(m.passed, "files=files")
	m.keywords = append(slices.Clone(m.keywords), filesParam)
	run := m
	run.call, run.result = "self._apply", `"Applied[Document]"`
	return []method{run, m.dryRun("self._dry_run")}, nil
}

// createMethods returns create and create_dry_run for a command that
// makes a document from its one input.
func createMethods(c *cli.Command, m method) ([]method, error) {
	if c.Name != "create" || len(m.args) != 1 || !hasFlag(c, "out") || !hasFlag(c, "dry-run") {
		return nil, errors.New("a command with no document must be create with one input, -o and --dry-run")
	}
	input := m.args[0]
	content := input.value
	if input.def != "" {
		content = "None if " + input.name + " is None else " + content
	}
	m.class = true
	m.passed = append([]string{content}, tuple(flagPairs(m.keywords))...)
	m.passed = append(m.passed, "files=files", "engine=engine")
	m.keywords = append(slices.Clone(m.keywords), filesParam, engineParam)
	run := m
	run.call, run.result = "cls._create", `"Created[Document]"`
	return []method{run, m.dryRun("cls._create_dry_run")}, nil
}

// dryRun returns the dry run of m, which calls the base-class method
// call and refers to m for the help.
func (m method) dryRun(call string) method {
	m.see = m.name
	m.summary = "Check what " + m.name + " would do, without making a document."
	m.name += "_dry_run"
	m.call, m.result = call, "EditResult"
	return m
}

// flagPairs returns the ("--flag", value) pair of each parameter.
func flagPairs(flags []param) []string {
	var out []string
	for _, f := range flags {
		out = append(out, "("+pytext.Quote(f.flag)+", "+f.value+")")
	}
	return out
}

// tuple returns items as the pieces of a Python tuple, to be joined with
// ", ": the first carries the opening parenthesis and the last the
// closing one. No items give the empty tuple.
func tuple(items []string) []string {
	switch len(items) {
	case 0:
		return []string{"()"}
	case 1:
		return []string{"(" + items[0] + ",)"}
	}
	out := slices.Clone(items)
	out[0] = "(" + out[0]
	out[len(out)-1] += ")"
	return out
}

// checkNames refuses a set of methods whose Python would not mean what
// the tables say: a method that hides a name of the base class or of
// another method, a parameter declared twice, and a method or parameter
// that hides a name the module's annotations and bodies use (a method is
// in scope for the annotations after it, a parameter for its body).
func checkNames(ms []method) error {
	used := slices.Concat([]string{"self", "cls", "Document", "_Document"}, builtins, importedNames())
	methods := map[string]bool{}
	for _, m := range ms {
		if slices.Contains(baseNames, m.name) || slices.Contains(used, m.name) || methods[m.name] {
			return fmt.Errorf("method %s hides another name", m.name)
		}
		methods[m.name] = true
		params := map[string]bool{}
		for _, p := range slices.Concat(m.args, m.keywords) {
			if slices.Contains(used, p.name) || params[p.name] {
				return fmt.Errorf("parameter %s of %s hides another name", p.name, m.name)
			}
			params[p.name] = true
		}
	}
	return nil
}

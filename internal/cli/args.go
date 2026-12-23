package cli

import (
	"cmp"
	"fmt"
	"slices"
	"strings"
)

// Flag is one named argument of a command.
type Flag struct {
	// Name is the long name without "--".
	Name string
	// Value names the flag's value in help ("slideN"); "" for a boolean
	// flag, which takes none.
	Value string
	// Enum lists the allowed values, when they are enumerated.
	Enum []string
	// Hint is the hint for a value that is none of them; "" is where the
	// command's help is.
	Hint string
	// Help is one line for the help text. A hidden flag is not listed.
	Help   string
	Hidden bool
	// Required shows the flag without brackets on the usage line; the
	// command's handler still checks it (usage, path the flag).
	Required bool
}

// Command is one command's grammar and help.
type Command struct {
	Name string
	// Args names the positional arguments; all are required.
	Args []string
	// Optional names positional arguments after Args that may be left
	// out (xlsx create's plan).
	Optional []string
	// ArgHint is the hint when an argument after the first is missing;
	// "" is where the command's help is.
	ArgHint string
	// Place is the argument after those that says which part of the
	// document is meant, nil for a command without one.
	Place *Place
	// Flags are the command's own flags. Every command also takes
	// --help; commands that print JSON or XML take --pretty (JSON, XML).
	Flags []Flag
	// JSON marks a command whose result is JSON.
	JSON bool
	// XML marks a command whose result is XML, written with Parsed.XML,
	// be it for some arguments only.
	XML bool
	// Summary is one line; Help is the text after the usage line.
	Summary string
	Help    string
	// Hidden commands run but are not listed.
	Hidden bool
	// NoDocument marks a command whose first argument is not a document
	// of the format (create's plan or HTML), so its format must be named.
	NoDocument bool
}

// Place is an argument that is short for a flag: xlsx read's Budget for
// --sheet Budget.
type Place struct {
	// Name names the argument in help ("sheet|range").
	Name string
	// Flags are the flags it can stand for.
	Flags []string
	// Flag returns the one of Flags that arg stands for.
	Flag func(arg string) string
}

// Parsed is what a command line held.
type Parsed struct {
	// Args are the positional arguments.
	Args   []string
	values map[string]string
	// Help is set when --help was given; nothing else was checked.
	Help bool
	// format is the format the command runs as: its result's format key.
	format string
}

// Has reports whether the flag was given.
func (p *Parsed) Has(name string) bool {
	_, ok := p.values[name]
	return ok
}

// Get returns the flag's value, "" when it was not given.
func (p *Parsed) Get(name string) string { return p.values[name] }

var (
	outFlag = Flag{Name: "out", Value: "file", Help: "write to this file (-o)"}
)

// OutFlag is the shared -o/--out flag, for commands that write a file.
func OutFlag() Flag { return outFlag }

// RequiredOutFlag is OutFlag for a command that always writes a file:
// the usage line shows -o without brackets.
func RequiredOutFlag() Flag {
	f := outFlag
	f.Required = true
	return f
}

// flag returns the named flag of the command, including pretty.
func (c *Command) flag(name string) (Flag, bool) {
	for _, f := range c.allFlags() {
		if f.Name == name {
			return f, true
		}
	}
	return Flag{}, false
}

// allFlags returns the command's own flags, then pretty when it prints
// JSON or XML.
func (c *Command) allFlags() []Flag {
	switch pretty := (Flag{Name: "pretty", Help: "indent the JSON"}); {
	case c.XML:
		pretty.Help = "indent the output"
		return append(slices.Clone(c.Flags), pretty)
	case c.JSON:
		return append(slices.Clone(c.Flags), pretty)
	}
	return c.Flags
}

// usageErr builds a usage error for the command, hinting at its help.
func (c *Command) usageErr(tool, path, format string, args ...any) *Error {
	return Errorf(CodeUsage, path, format, args...).WithHint("run `" + Spell(tool, "help "+c.Name) + "`")
}

// Parse parses the arguments after the command name: --name value or
// --name=value anywhere, -o as --out, -h as --help, "--" ending flags,
// and "-" as a positional. Anything else is a usage error.
func (c *Command) Parse(tool string, args []string) (*Parsed, *Error) {
	p := &Parsed{values: map[string]string{}, format: tool}
	onlyArgs := false
	for i := 0; i < len(args); i++ {
		a := args[i]
		switch {
		case onlyArgs || a == "-" || !strings.HasPrefix(a, "-"):
			p.Args = append(p.Args, a)
			continue
		case a == "--":
			onlyArgs = true
			continue
		case a == "-h" || a == "--help":
			p.Help = true
			return p, nil
		}
		name, val, hasVal := strings.Cut(strings.TrimPrefix(a, "--"), "=")
		switch {
		case a == "-o":
			name, hasVal = "out", false
		case !strings.HasPrefix(a, "--"):
			return nil, c.usageErr(tool, a, "unknown flag %s", a)
		}
		f, ok := c.flag(name)
		if !ok {
			return nil, c.usageErr(tool, "--"+name, "unknown flag --%s", name)
		}
		if p.Has(f.Name) {
			return nil, c.usageErr(tool, "--"+name, "--%s is given twice", name)
		}
		if f.Value == "" {
			if hasVal {
				return nil, c.usageErr(tool, "--"+name, "--%s takes no value", name)
			}
			p.values[f.Name] = "true"
			continue
		}
		if !hasVal {
			if i+1 >= len(args) {
				return nil, c.usageErr(tool, "--"+name, "--%s needs a value (%s)", name, f.Value)
			}
			i++
			val = args[i] //nolint:gosec // G602: i+1 < len(args) is checked just above
		}
		if f.Enum != nil && !slices.Contains(f.Enum, val) {
			err := c.usageErr(tool, "--"+name, "--%s is %s, not %q", name, strings.Join(f.Enum, " or "), val)
			err.Hint = cmp.Or(f.Hint, err.Hint)
			return nil, err
		}
		p.values[f.Name] = val
	}
	if n := len(c.Args) + len(c.Optional); c.Place != nil && len(p.Args) > n {
		name := c.Place.Flag(p.Args[n])
		if p.Has(name) {
			return nil, c.usageErr(tool, "--"+name, "--%s is given twice: the argument %q is short for it", name, p.Args[n])
		}
		p.values[name] = p.Args[n]
		p.Args = slices.Delete(p.Args, n, n+1)
	}
	switch {
	case len(p.Args) < len(c.Args):
		err := c.usageErr(tool, "", "missing argument <%s>", c.Args[len(p.Args)])
		if len(p.Args) != 0 && c.ArgHint != "" {
			err.Hint = c.ArgHint
		}
		return nil, err
	case len(p.Args) > len(c.Args)+len(c.Optional):
		n := len(c.Args) + len(c.Optional)
		if n > 0 && p.Args[n] == "-" {
			return nil, c.usageErr(tool, "", "unexpected argument \"-\": %q is the input already, leave the \"-\" out", p.Args[n-1])
		}
		return nil, c.usageErr(tool, "", "unexpected argument %q", p.Args[n])
	}
	return p, nil
}

// Usage is the command's usage line, for the format tool.
func (c *Command) Usage(tool string) string {
	var b strings.Builder
	b.WriteString(Spell(tool, c.Name))
	for _, a := range c.Args {
		b.WriteString(" <" + a + ">")
	}
	for _, a := range c.Optional {
		b.WriteString(" [<" + a + ">]")
	}
	// needed reports a required flag the place stands for: the usage
	// line shows the two as alternatives.
	needed := func(f Flag) bool { return f.Required && c.Place != nil && slices.Contains(c.Place.Flags, f.Name) }
	if c.Place != nil && !slices.ContainsFunc(c.Flags, needed) {
		b.WriteString(" [<" + c.Place.Name + ">]")
	}
	flags := c.allFlags()
	for _, f := range flags {
		if f.Hidden {
			continue
		}
		if needed(f) {
			b.WriteString(" (<" + c.Place.Name + "> | " + flagSpec(f) + ")")
			continue
		}
		if f.Required {
			b.WriteString(" " + flagSpec(f))
			continue
		}
		b.WriteString(" [" + flagSpec(f) + "]")
	}
	return b.String()
}

// flagSpec formats one flag for the usage line.
func flagSpec(f Flag) string {
	name := "--" + f.Name
	if f.Name == "out" {
		name = "-o"
	}
	switch {
	case f.Value == "":
		return name
	case f.Enum != nil:
		return name + " " + strings.Join(f.Enum, "|")
	}
	return name + " <" + f.Value + ">"
}

// WithoutPlace is the command without its Place, as the SDKs describe it:
// a method has the flags' options only.
func (c *Command) WithoutPlace() *Command {
	d := *c
	d.Place = nil
	return &d
}

// HelpText is the command's help: usage, the help body and the flags.
func (c *Command) HelpText(tool string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "usage: %s\n", c.Usage(tool))
	if c.Help != "" {
		b.WriteString("\n" + strings.TrimSpace(c.Help) + "\n")
	}
	flags := c.allFlags()
	var lines []string
	if c.Place != nil {
		lines = append(lines, fmt.Sprintf("  %-28s after the file: short for --%s", "<"+c.Place.Name+">", strings.Join(c.Place.Flags, " or --")))
	}
	for _, f := range flags {
		if !f.Hidden && f.Help != "" {
			lines = append(lines, fmt.Sprintf("  %-28s %s", flagSpec(f), f.Help))
		}
	}
	if len(lines) > 0 {
		b.WriteString("\nflags:\n" + strings.Join(lines, "\n") + "\n")
	}
	return b.String()
}

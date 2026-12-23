package cli

import (
	"fmt"
	"io"
	"maps"
	"slices"
	"strings"
)

// Handler runs a parsed command. It writes the result to stdout and
// returns an error (an *Error, Errors, or one WriteErrors classifies)
// when it fails, having written nothing to stdout.
type Handler func(p *Parsed, stdout io.Writer) error

// App is one format of the program: its commands, help topics and version.
type App struct {
	// Tool is the format's name ("docx"); Version the program's release.
	Tool, Version string
	// Alias is the name of the program its documents are made with
	// ("word"), taken for Tool on a command line and shown nowhere.
	Alias string
	// Instead says what to use in place of a command the format has not, by
	// the name of that command: the hint of its error.
	Instead map[string]string
	// Summary is one line about the tool.
	Summary string
	// Commands are the commands, in help order, each with its handler.
	Commands []*Command
	Handlers map[string]Handler
	// Topics are the extra `help <topic>` texts (ops, html, hazards), by
	// name. Topic, when set, answers names Topics does not have (one
	// operation's reference).
	Topics map[string]func() string
	Topic  func(name string) (string, bool)
	// Ops, when set, returns the names of the operations, for the hint when
	// a topic is none of them.
	Ops func() []string
	// OpDocs, when set, returns the reference of the operations, for the
	// hint when a topic is a field of some.
	OpDocs func() []OpDoc
	// Debug, when set, runs the hidden debug command, whose output is
	// outside the contract.
	Debug func(args []string, stdout, stderr io.Writer) int
}

// command returns the named command, or nil when the app has none.
func (a *App) command(name string) *Command {
	for _, c := range a.Commands {
		if c.Name == name {
			return c
		}
	}
	return nil
}

// commandNames are the names of the commands that help lists.
func (a *App) commandNames() []string {
	var names []string
	for _, c := range a.Commands {
		if !c.Hidden {
			names = append(names, c.Name)
		}
	}
	return names
}

// Usage is the top-level help.
func (a *App) Usage() string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s\n\nusage: %s\n\ncommands:\n", a.Summary, Spell(a.Tool, "<command> [arguments]"))
	for _, c := range a.Commands {
		if !c.Hidden {
			fmt.Fprintf(&b, "  %-8s %s\n", c.Name, c.Summary)
		}
	}
	topics := make([]string, 0, len(a.Topics))
	for name := range a.Topics {
		topics = append(topics, name)
	}
	sortStrings(topics)
	fmt.Fprintf(&b, "  %-8s help [<command>%s]...\n", "help", prefixedBar(topics))
	fmt.Fprintf(&b, "\n%s prints the tool, release and contract version.\nThe contract is docs/contract.md: one JSON result on stdout; on failure\none errors object on stderr and exit 1 (2 for a wrong command line).\n", Spell(a.Tool, "--version"))
	return b.String()
}

// prefixedBar formats names as a bar-separated help suffix, or empty when none.
func prefixedBar(names []string) string {
	if len(names) == 0 {
		return ""
	}
	return "|" + strings.Join(names, "|") + "|<op>"
}

// sortStrings sorts s in place in ascending order.
func sortStrings(s []string) {
	for i := 1; i < len(s); i++ {
		for j := i; j > 0 && s[j] < s[j-1]; j-- {
			s[j], s[j-1] = s[j-1], s[j]
		}
	}
}

// help answers `help [topic]`.
func (a *App) help(topic string) (string, *Error) {
	if topic == "" {
		return a.Usage(), nil
	}
	if c := a.command(topic); c != nil {
		return c.HelpText(a.Tool), nil
	}
	if f, ok := a.Topics[topic]; ok {
		return f(), nil
	}
	if a.Topic != nil {
		if text, ok := a.Topic(topic); ok {
			return text, nil
		}
	}
	e := Errorf(CodeUsage, "", "no help for %q", topic).WithHint("run `" + Spell(a.Tool, "help") + "`")
	if a.Ops != nil {
		if names := a.Ops(); len(Near(topic, names)) != 0 {
			e.Hint = opsHint(a.Tool, topic, names)
			return "", e
		}
	}
	var docs []OpDoc
	if a.OpDocs != nil {
		docs = a.OpDocs()
	}
	if hint := fieldHint(a.Tool, topic, docs); hint != "" {
		e.Hint = hint
		return "", e
	}
	names := slices.AppendSeq(a.commandNames(), maps.Keys(a.Topics))
	if near := nearField(topic, docs); near != "" && len(Near(topic, names)) == 0 {
		e.Hint = fieldHint(a.Tool, near, docs)
		return "", e
	}
	e.Hint = didYouMean(topic, names) + e.Hint
	return "", e
}

// helpOn answers `help` with topics: the pages of those there are, in
// order with an empty line between two, and an error for each other one.
func (a *App) helpOn(topics []string) (string, Errors) {
	var pages []string
	var missing Errors
	for _, topic := range topics {
		page, err := a.help(topic)
		if err != nil {
			missing = append(missing, err)
			continue
		}
		pages = append(pages, page)
	}
	return strings.Join(pages, "\n"), missing
}

// Run runs a format's command line: it parses it, runs the command and
// returns the exit code. On failure stdout is empty and stderr holds one
// errors object, which names the format.
func (a *App) Run(args []string, stdout, stderr io.Writer) int {
	fail := func(err error) int { return WriteErrors(stderr, a.Tool, err) }
	hint := "run `" + Spell(a.Tool, "help") + "`"
	if len(args) == 0 {
		return fail(Errorf(CodeUsage, "", "no command").WithHint(hint))
	}
	help := func(topics ...string) int {
		s, missing := a.helpOn(topics)
		if s != "" {
			if code := writeText(stdout, stderr, a.Tool, s); code != ExitOK {
				return code
			}
		}
		if len(missing) != 0 {
			return fail(missing)
		}
		return ExitOK
	}
	switch args[0] {
	case "-h", "--help":
		return help("")
	case "help":
		if len(args) == 1 {
			return help("")
		}
		return help(args[1:]...)
	case "debug":
		if a.Debug != nil {
			return a.Debug(args[1:], stdout, stderr)
		}
	}
	c := a.command(args[0])
	if c == nil {
		hint = didYouMean(args[0], a.commandNames()) + hint
		if use, ok := a.Instead[args[0]]; ok {
			hint = use
		}
		return fail(Errorf(CodeUsage, "", "%s has no command %s", a.Tool, args[0]).WithHint(hint))
	}
	p, perr := c.Parse(a.Tool, args[1:])
	if perr != nil {
		return fail(a.naming(c, perr))
	}
	if p.Help {
		return help(c.Name)
	}
	// The result is buffered so that a failure leaves stdout empty.
	var out strings.Builder
	if err := a.Handlers[c.Name](p, &out); err != nil {
		return fail(a.naming(c, err))
	}
	if _, err := io.WriteString(stdout, out.String()); err != nil {
		return fail(Errorf(CodeIO, "", "write the result: %v", err))
	}
	return ExitOK
}

// naming returns err with the command in front of the message of each
// entry about the command line (usage): "xlsx read: unknown flag
// --view". Which grammar applied is not plain from a command line that
// leaves the format out.
func (a *App) naming(c *Command, err error) error {
	es := AsErrors(err)
	out := make(Errors, len(es))
	for i, e := range es {
		out[i] = e
		if e.Code == CodeUsage {
			named := *e
			named.Message = a.Tool + " " + c.Name + ": " + e.Message
			out[i] = &named
		}
	}
	return out
}

// writeText writes a text answer (help, --version) and returns the exit
// code; format is the format it is about, or "".
func writeText(stdout, stderr io.Writer, format, s string) int {
	if _, err := io.WriteString(stdout, s); err != nil {
		return WriteErrors(stderr, format, Errorf(CodeIO, "", "write the help: %v", err))
	}
	return ExitOK
}

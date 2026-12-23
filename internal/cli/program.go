package cli

import (
	"fmt"
	"io"
	"slices"
	"strings"
)

// ProgramName is the executable's name. It is spelled here and nowhere
// else: every text that shows a command builds it with Spell.
const ProgramName = "documentdriver"

// Spell returns the command line of format for rest ("help ops"), as
// every help text, hint and message shows it: always the named form,
// `documentdriver docx help ops`, which is valid however the caller
// started. format is "" for the program's own commands (rest "help").
// internal/archtest forbids spelling a command any other way.
func Spell(format, rest string) string {
	if format == "" {
		return ProgramName + " " + rest
	}
	return ProgramName + " " + format + " " + rest
}

// Program is the one executable: the formats it carries and how the
// format of a document is recognised when the command line does not name
// it. Its own file name is not an input.
type Program struct {
	// Apps are the formats' applications, in help order. They share one
	// version.
	Apps []*App
	// Recognise returns the format (an App's Tool) the document at path
	// states it has, or an error WriteErrors reports: it never guesses.
	Recognise func(path string) (string, error)
}

// app returns the application of the named format, or nil.
func (d *Program) app(format string) *App {
	for _, a := range d.Apps {
		if a.Tool == format || a.Alias != "" && a.Alias == format {
			return a
		}
	}
	return nil
}

// having returns the formats, in help order, whose application ok
// accepts.
func (d *Program) having(ok func(*App) bool) []string {
	var out []string
	for _, a := range d.Apps {
		if ok(a) {
			out = append(out, a.Tool)
		}
	}
	return out
}

// Run is the executable: the first argument is a format's name, and the
// rest is that format's command line; or it is a command, whose format is
// recognised from the document that must follow it; or it is help or
// --version. Anything else is a usage error, before any file is opened.
// Run returns the exit code; a failure leaves stdout empty and one errors
// object on stderr, which holds the format once one is established.
func (d *Program) Run(args []string, stdout, stderr io.Writer) int {
	usage := func(hint, format string, a ...any) int {
		return WriteErrors(stderr, "", Errorf(CodeUsage, "", format, a...).WithHint(hint))
	}
	help := "run `" + Spell("", "help") + "`"
	if len(args) == 0 {
		return usage(help, "no command")
	}
	if a := d.app(args[0]); a != nil {
		return d.named(a, args[1:], stdout, stderr)
	}
	name := args[0]
	switch name {
	case "-h", "--help":
		return writeText(stdout, stderr, "", d.overview())
	case "--version":
		return d.version(stdout, stderr)
	case "help":
		return d.help(args[1:], stdout, stderr)
	}
	var command *Command
	formats := d.having(func(a *App) bool {
		c := a.command(name)
		if c != nil {
			command = c
		}
		return c != nil
	})
	if command == nil {
		var names []string
		for _, a := range d.Apps {
			for _, n := range a.commandNames() {
				if !slices.Contains(names, n) {
					names = append(names, n)
				}
			}
		}
		return usage(didYouMean(name, names)+help, "unknown command %q", name)
	}
	if command.NoDocument {
		return usage("run `"+Spell(formats[0], "help "+name)+"`", "%s needs a format: `%s`", name, Spell(strings.Join(formats, "|"), name))
	}
	if len(args) == 1 || strings.HasPrefix(args[1], "-") {
		return usage(help, "%s has no format and no file to take it from: name the format, or put the file first", name)
	}
	format, err := d.Recognise(args[1])
	if err != nil {
		return WriteErrors(stderr, "", err)
	}
	a := d.app(format)
	if a == nil {
		return WriteErrors(stderr, "", Errorf(CodeInternal, "", "no application for the recognised format %q", format))
	}
	return d.named(a, args, stdout, stderr)
}

// named runs a format's command line. The version is the program's,
// whichever format is named.
func (d *Program) named(a *App, args []string, stdout, stderr io.Writer) int {
	if len(args) > 0 && args[0] == "--version" {
		return d.version(stdout, stderr)
	}
	return a.Run(args, stdout, stderr)
}

// version writes the --version object.
func (d *Program) version(stdout, stderr io.Writer) int {
	formats := d.having(func(*App) bool { return true })
	slices.Sort(formats)
	b, err := marshal(struct {
		Tool     string   `json:"tool"`
		Version  string   `json:"version"`
		Contract int      `json:"contract"`
		Formats  []string `json:"formats"`
	}{ProgramName, d.Apps[0].Version, Contract, formats})
	if err != nil {
		return WriteErrors(stderr, "", err)
	}
	return writeText(stdout, stderr, "", string(b)+"\n")
}

// help answers `help [<format> [<topic>...]]`. Topics with no format are a
// usage error that names the formats having them all: there is no merged
// help.
func (d *Program) help(args []string, stdout, stderr io.Writer) int {
	if len(args) == 0 {
		return writeText(stdout, stderr, "", d.overview())
	}
	if a := d.app(args[0]); a != nil {
		return a.Run(append([]string{"help"}, args[1:]...), stdout, stderr)
	}
	having := func(topics ...string) []string {
		return d.having(func(a *App) bool {
			_, missing := a.helpOn(topics)
			return len(missing) == 0
		})
	}
	topic := strings.Join(args, " ")
	formats := having(args...)
	if len(formats) == 0 {
		message := "no format has help on all of " + topic
		for _, t := range args {
			if len(having(t)) == 0 {
				message = fmt.Sprintf("no help for %q", t)
				break
			}
		}
		return WriteErrors(stderr, "", Errorf(CodeUsage, "", "%s", message).WithHint("run `"+Spell("", "help")+"`"))
	}
	return WriteErrors(stderr, "", Errorf(CodeUsage, "", "help %s needs a format; formats that have %s: %s", topic, map[bool]string{true: "it", false: "them"}[len(args) == 1], strings.Join(formats, ", ")).
		WithHint("run `"+Spell(formats[0], "help "+topic)+"`"))
}

// overview is the program's own help: the formats, the commands each
// has, the two forms of a command line, and the recognition rule.
func (d *Program) overview() string {
	var b strings.Builder
	fmt.Fprintf(&b, `%[1]s reads, edits and creates Word, PowerPoint, Excel and Visio
documents. It leaves everything it did not target untouched.

usage: %[2]s

formats and their commands:
`, ProgramName, Spell("", "[<format>] <command> [arguments]"))
	for _, a := range d.Apps {
		var names []string
		for _, c := range a.Commands {
			if !c.Hidden {
				names = append(names, c.Name)
			}
		}
		fmt.Fprintf(&b, "  %s  %s\n", a.Tool, strings.Join(names, " "))
	}
	creators := d.having(func(a *App) bool { c := a.command("create"); return c != nil })
	fmt.Fprintf(&b, `
Name the format:       %s
or put the file first: %s
Without a name, the format is the one the package itself states: the content
type of its main part. The file's name is not looked at and nothing is
guessed: a file that states no known format is refused. A format that is
named is never overridden. Every result and errors object says in format
which one was used. create has no document to look at, so it always names the
format (%s).

%s prints a format's help, or that of the commands,
topics and operations named. %s prints the version and the formats.
The contract is docs/contract.md: one JSON result on stdout; on failure one
errors object on stderr and exit 1 (2 for a wrong command line).
`, Spell("docx", "read in.docx"), Spell("", "read in.docx"), strings.Join(creators, ", "),
		Spell("", "help <format> [<command>|<topic>|<op>]..."), Spell("", "--version"))
	return b.String()
}

// Package sdkwords gives the SDKs their words for what the program's
// help says in those of its command line: a method for a command, an
// option for a flag. The words are derived from the tables; what a
// method does instead of reading and writing files is said in
// packaging/sdk-phrases.txt. A command line it has no words for fails
// generation.
package sdkwords

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// width is what paragraphs are filled to.
const width = 78

// Lang is the language an SDK's text speaks.
type Lang struct {
	// Name returns the SDK's name of a command or a flag.
	Name func(wire string) (string, error)
	// DryRun is the method that checks apply.
	DryRun string
	// Set stands between an option and its value, True is that of a flag
	// without one, and Open and Close stand around a call's options.
	Set, True, Open, Close string
}

// phrase is what an SDK says for words of a command's summary or help.
type phrase struct{ from, to string }

// phrases reads packaging/sdk-phrases.txt.
func phrases() ([]phrase, error) {
	root, err := repo.Root()
	if err != nil {
		return nil, err
	}
	src, err := os.ReadFile(filepath.Join(root, "packaging", "sdk-phrases.txt")) //nolint:gosec // G304: a file of the repository's own packages
	if err != nil {
		return nil, fmt.Errorf("the SDKs' phrases: %w", err)
	}
	var out []phrase
	open := false
	for line := range strings.Lines(string(src)) {
		line = strings.TrimSuffix(line, "\n")
		from, isFrom := strings.CutPrefix(line, "- ")
		to, isTo := strings.CutPrefix(line, "+")
		switch {
		case isFrom && !open:
			out = append(out, phrase{from: from})
			open = true
		case isTo && open:
			out[len(out)-1].to = strings.TrimSpace(to)
			open = false
		case line != "" && !strings.HasPrefix(line, "#"):
			return nil, fmt.Errorf("the SDKs' phrases: a line of no form: %q", line)
		}
	}
	return out, nil
}

// shown reports whether the SDKs have methods for c.
func shown(c *cli.Command) bool { return !c.Hidden && c.Name != "debug" }

// supplied reports whether a flag is one a method supplies or that is a
// method of its own.
func supplied(flag string) bool { return flag == "out" || flag == "dry-run" || flag == "format" }

// Translate returns the formats with the summaries and help of their
// commands, flags and operations in the words of lang.
func Translate(lang Lang, formats []tables.Format) ([]tables.Format, error) {
	all, err := phrases()
	if err != nil {
		return nil, err
	}
	for _, p := range all {
		if !slices.ContainsFunc(formats, func(f tables.Format) bool {
			return slices.ContainsFunc(f.App.Commands, func(c *cli.Command) bool {
				at, _ := find(c.Help, p.from, 0)
				in, _ := find(c.Summary, p.from, 0)
				return shown(c) && (at >= 0 || in >= 0)
			})
		}) {
			return nil, fmt.Errorf("the SDKs' phrases: no help says %q", p.from)
		}
	}
	out := make([]tables.Format, 0, len(formats))
	for _, f := range formats {
		t, err := words{lang, f}.format(all)
		if err != nil {
			return nil, err
		}
		out = append(out, t)
	}
	return out, nil
}

// format returns the format in the SDK's words.
func (w words) format(all []phrase) (tables.Format, error) {
	f := w.Format
	app := *f.App
	app.Commands = slices.Clone(app.Commands)
	for i, own := range app.Commands {
		if !shown(own) {
			continue
		}
		c := *own
		var err error
		if c.Help, err = w.prose(own, w.phrased(own.Help, all)); err != nil {
			return f, fmt.Errorf("%s %s: %w", f.Name, c.Name, err)
		}
		c.Summary = w.phrased(own.Summary, all)
		c.Flags = slices.Clone(c.Flags)
		for j, flag := range c.Flags {
			if supplied(flag.Name) {
				continue
			}
			if c.Flags[j].Help, err = w.line(own, flag.Help); err != nil {
				return f, fmt.Errorf("%s %s: %w", f.Name, c.Name, err)
			}
		}
		app.Commands[i] = &c
	}
	f.App = &app
	f.Ops = slices.Clone(f.Ops)
	for i, op := range f.Ops {
		var err error
		if f.Ops[i], err = w.op(op); err != nil {
			return f, fmt.Errorf("%s %s: %w", f.Name, op.Name, err)
		}
	}
	return f, nil
}

// Pair is a piece of a command line as the program's help spells it, and
// the SDK's words for it.
type Pair struct{ Said, Words string }

// Pairs returns the command lines and flags in the format's help topics
// and in that of its operations, longest first: what the SDK replaces
// when it shows one.
func Pairs(lang Lang, f tables.Format) ([]Pair, error) {
	var out []Pair
	topics := make([]string, 0, len(f.App.Topics)+len(f.Ops))
	for name := range f.App.Topics {
		topics = append(topics, name)
	}
	for _, op := range f.Ops {
		topics = append(topics, op.Name)
	}
	for _, topic := range topics {
		var text string
		if t, ok := f.App.Topics[topic]; ok {
			text = t()
		} else if text, ok = f.App.Topic(topic); !ok {
			return nil, fmt.Errorf("%s: no help for %s", f.Name, topic)
		}
		if strings.HasPrefix(text, "{") { // the schema of a plan is JSON, which stays as it is
			continue
		}
		said, found, err := words{lang, f}.speak(nil, text)
		if err == nil {
			err = check(said)
		}
		if err != nil {
			return nil, fmt.Errorf("%s help %s: %w", f.Name, topic, err)
		}
		for _, p := range found {
			if !slices.Contains(out, p) {
				out = append(out, p)
			}
		}
	}
	slices.SortFunc(out, func(a, b Pair) int {
		if n := len(b.Said) - len(a.Said); n != 0 {
			return n
		}
		return strings.Compare(a.Said, b.Said)
	})
	return out, nil
}

// words are the words for one format in one language.
type words struct {
	Lang
	Format tables.Format
}

// phrased returns text with what the SDKs say for its phrases.
func (w words) phrased(text string, all []phrase) string {
	text = strings.TrimSpace(text)
	for _, p := range all {
		to := strings.ReplaceAll(p.to, "{dry run}", "`"+w.DryRun+"`")
		for at := 0; ; {
			start, end := find(text, p.from, at)
			if start < 0 {
				break
			}
			text = text[:start] + to + text[end:]
			at = start + len(to)
		}
	}
	return text
}

// prose returns the help of c, with its phrases replaced, in the SDK's
// words and in paragraphs filled again.
func (w words) prose(c *cli.Command, text string) (string, error) {
	// A method returns what the command prints.
	text = replaceWord(text, "Prints", "Returns")
	text = replaceWord(text, "prints", "returns")
	text, err := w.line(c, text)
	return refill(text), err
}

// line returns text with its command lines and flags in the SDK's words.
func (w words) line(c *cli.Command, text string) (string, error) {
	said, _, err := w.speak(c, text)
	if err != nil {
		return "", err
	}
	return said, check(said)
}

// op returns an operation with its texts in the SDK's words.
func (w words) op(op cli.OpDoc) (cli.OpDoc, error) {
	var err error
	if op.Summary, err = w.line(nil, op.Summary); err != nil {
		return op, err
	}
	op.Rules = slices.Clone(op.Rules)
	for i, rule := range op.Rules {
		if op.Rules[i], err = w.line(nil, rule); err != nil {
			return op, err
		}
	}
	op.Fields, err = w.fields(op.Fields)
	return op, err
}

// fields returns fields with their texts in the SDK's words, at every
// depth.
func (w words) fields(fields []cli.FieldDoc) ([]cli.FieldDoc, error) {
	fields = slices.Clone(fields)
	for i, f := range fields {
		var err error
		if fields[i].Doc, err = w.line(nil, f.Doc); err != nil {
			return nil, err
		}
		if fields[i].Fields, err = w.fields(f.Fields); err != nil {
			return nil, err
		}
	}
	return fields, nil
}

// speak returns text with each command line, command with flags and flag
// in the SDK's words, and those it replaced. c is the command whose
// flags are meant, nil for any of the format's.
func (w words) speak(c *cli.Command, text string) (string, []Pair, error) {
	var b strings.Builder
	var found []Pair
	copied := 0
	for at := 0; at < len(text); {
		if at > 0 && (alnum(text[at-1]) || text[at-1] == '-' || text[at-1] == '_') {
			at++
			continue
		}
		said, end, err := w.piece(c, text, at)
		if err != nil {
			return "", nil, err
		}
		if said == "" {
			at++
			continue
		}
		start := at
		if strings.HasSuffix(text[:at], "`") && strings.HasPrefix(text[end:], "`") {
			start, end = start-1, end+1
		}
		said = "`" + said + "`"
		b.WriteString(text[copied:start] + said)
		found = append(found, Pair{text[start:end], said})
		copied, at = end, end
	}
	return b.String() + text[copied:], found, nil
}

// piece returns the words for the piece of a command line that starts at
// at, and where it ends; "" when none does.
func (w words) piece(c *cli.Command, text string, at int) (string, int, error) {
	if strings.HasPrefix(text[at:], "--") {
		return w.flag(c, text, at, false)
	}
	rest, spelled := strings.CutPrefix(text[at:], "documentdriver "+w.Format.Name+" ")
	name := lower(rest)
	end := len(text) - len(rest) + len(name)
	if spelled && name == "help" {
		from := skipSpace(text, end)
		if p := placeholder(text[from:]); p != "" {
			return w.Format.Name + ".help(" + p + ")", from + len(p) + 2, nil
		}
		word := lower(text[from:])
		return fmt.Sprintf("%s.help(%q)", w.Format.Name, word), from + len(word), nil
	}
	i := slices.IndexFunc(w.Format.App.Commands, func(c *cli.Command) bool { return c.Name == name })
	switch {
	case i >= 0:
		return w.call(w.Format.App.Commands[i], text, end, spelled)
	case spelled:
		return "", 0, fmt.Errorf("no command %q", name)
	}
	return "", 0, nil
}

// call returns the call of a command whose arguments start at at, and
// where they end. A command's name alone is a word like any other,
// unless it is spelled out.
func (w words) call(c *cli.Command, text string, at int, spelled bool) (string, int, error) {
	name, err := w.Name(c.Name)
	if err != nil {
		return "", 0, err
	}
	var args, flags []string
	end := at
	for {
		from := skipSpace(text, end)
		if from == end {
			break
		}
		if p := placeholder(text[from:]); p != "" && spelled {
			if p != "file" { // the document is what the method is called on
				args = append(args, p)
			}
			end = from + len(p) + 2
			continue
		}
		if v, after := view(text, from); v != "" {
			if name, err = w.Name(c.Name + "-" + v); err != nil {
				return "", 0, err
			}
			end = after
			continue
		}
		f, after, err := w.flag(c, text, from, true)
		if err != nil {
			return "", 0, err
		}
		if f == "" {
			break
		}
		flags = append(flags, f)
		end = after
	}
	if !spelled && end == at {
		return "", 0, nil
	}
	if len(flags) > 0 {
		args = append(args, w.Open+strings.Join(flags, ", ")+w.Close)
	}
	return name + "(" + strings.Join(args, ", ") + ")", end, nil
}

// view returns the view that --format chooses at at, which is a method,
// and where it ends.
func view(text string, at int) (string, int) {
	from, ok := strings.CutPrefix(text[at:], "--format ")
	if !ok {
		return "", 0
	}
	v := lower(from)
	return v, len(text) - len(from) + len(v)
}

// flag returns the option for the flag at at, and where it ends: with
// the value it is given there, or its name; in a call, a flag without a
// value is true.
func (w words) flag(c *cli.Command, text string, at int, call bool) (string, int, error) {
	rest, ok := strings.CutPrefix(text[at:], "--")
	if !ok {
		return "", 0, nil
	}
	name := rest[:prefix(rest, func(b byte) bool { return b == '-' || b >= 'a' && b <= 'z' })]
	if name == "" {
		return "", 0, nil
	}
	end := at + 2 + len(name)
	if v, after := view(text, at); c != nil && v != "" {
		method, err := w.Name(c.Name + "-" + v)
		return method + "()", after, err
	}
	commands := w.Format.App.Commands
	if c != nil {
		commands = []*cli.Command{c}
	}
	var flag *cli.Flag
	for _, c := range commands {
		if i := slices.IndexFunc(c.Flags, func(f cli.Flag) bool { return f.Name == name }); i >= 0 {
			flag = &c.Flags[i]
			break
		}
	}
	if flag == nil || flag.Hidden || supplied(name) {
		return "", 0, fmt.Errorf("the SDKs have no words for --%s", name)
	}
	option, err := w.Name(name)
	if err != nil {
		return "", 0, err
	}
	if flag.Value == "" {
		if call {
			option += w.Set + w.True
		}
		return option, end, nil
	}
	from := skipSpace(text, end)
	value := text[from:]
	value = value[:prefix(value, alnum)]
	// A value is one the flag lists, or an example, which is a name.
	example := len(flag.Enum) == 0 && value != "" && value[0] >= 'A' && value[0] <= 'Z'
	if from > end && (slices.Contains(flag.Enum, value) || example) {
		return fmt.Sprintf("%s%s%q", option, w.Set, value), from + len(value), nil
	}
	return option, end, nil
}

// check refuses text that still speaks of the command line.
func check(text string) error {
	at := -1
	for _, w := range []string{"documentdriver ", "stdin", " -o ", " -o)", "in place, atomically"} {
		if at < 0 {
			at = strings.Index(text, w)
		}
	}
	for i := 0; at < 0 && i+2 < len(text); i++ {
		if text[i:i+2] == "--" && text[i+2] >= 'a' && text[i+2] <= 'z' {
			at = i
		}
	}
	if at < 0 {
		return nil
	}
	left := []rune(text[at:])
	return fmt.Errorf("the SDKs have no words for %q: add a phrase to packaging/sdk-phrases.txt", string(left[:min(len(left), 60)]))
}

// alnum reports whether b is an ASCII letter or digit.
func alnum(b byte) bool {
	return b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= '0' && b <= '9'
}

// prefix returns how many bytes text starts with that are of a class.
func prefix(text string, of func(byte) bool) int {
	n := 0
	for n < len(text) && of(text[n]) {
		n++
	}
	return n
}

// lower returns the lower-case word text starts with.
func lower(text string) string {
	return text[:prefix(text, func(b byte) bool { return b >= 'a' && b <= 'z' })]
}

// placeholder returns the name in <name>, when text starts with one.
func placeholder(text string) string {
	rest, ok := strings.CutPrefix(text, "<")
	name := lower(rest)
	if !ok || !strings.HasPrefix(rest[len(name):], ">") {
		return ""
	}
	return name
}

// skipSpace returns where the spaces and line ends at at end.
func skipSpace(text string, at int) int {
	return len(text) - len(strings.TrimLeft(text[at:], " \n"))
}

// find finds phrase in text from at on, whatever the spaces and line
// ends between its words, and returns its span, or -1.
func find(text, phrase string, at int) (int, int) {
	first, rest, _ := strings.Cut(phrase, " ")
next:
	for {
		i := strings.Index(text[at:], first)
		if i < 0 {
			return -1, -1
		}
		start := at + i
		end := start + len(first)
		at = end
		for w := range strings.FieldsSeq(rest) {
			from := skipSpace(text, end)
			if from == end || !strings.HasPrefix(text[from:], w) {
				continue next
			}
			end = from + len(w)
		}
		return start, end
	}
}

// replaceWord replaces from, as a whole word, by to.
func replaceWord(text, from, to string) string {
	var b strings.Builder
	for {
		i := strings.Index(text, from)
		if i < 0 {
			return b.String() + text
		}
		end := i + len(from)
		b.WriteString(text[:i])
		if i > 0 && alnum(text[i-1]) || end < len(text) && alnum(text[end]) {
			b.WriteString(from)
		} else {
			b.WriteString(to)
		}
		text = text[end:]
	}
}

// refill fills the paragraphs of text again. A line that is indented or
// is an example stays as it is.
func refill(text string) string {
	var out []string
	for block := range strings.SplitSeq(text, "\n\n") {
		var lines, run []string
		for line := range strings.SplitSeq(block, "\n") {
			example := (strings.HasPrefix(line, `"`) || strings.HasPrefix(line, "{")) && (strings.HasSuffix(line, "}") || strings.HasSuffix(line, "]"))
			if example || strings.HasPrefix(line, " ") || strings.HasPrefix(line, "plan: {") {
				lines = append(append(lines, Fill(strings.Join(run, " "), width)...), line)
				run = nil
				continue
			}
			run = append(run, line)
		}
		if lines = append(lines, Fill(strings.Join(run, " "), width)...); len(lines) > 0 {
			out = append(out, strings.Join(lines, "\n"))
		}
	}
	return strings.Join(out, "\n\n")
}

// Fill breaks text at spaces into lines of at most width, but not inside
// backticks.
func Fill(text string, width int) []string {
	var words, lines []string
	for word := range strings.FieldsSeq(text) {
		if n := len(words); n > 0 && strings.Count(words[n-1], "`")%2 == 1 {
			words[n-1] += " " + word
			continue
		}
		words = append(words, word)
	}
	for _, word := range words {
		if n := len(lines); n > 0 && utf8.RuneCountInString(lines[n-1])+1+utf8.RuneCountInString(word) <= width {
			lines[n-1] += " " + word
			continue
		}
		lines = append(lines, word)
	}
	return lines
}

// Option is an option of a method as help lists it.
type Option struct{ Name, Type, Doc string }

// List returns the lines for options.
func List(options []Option) string {
	var b strings.Builder
	for _, o := range options {
		b.WriteString("  " + strings.Join(Fill(o.Name+": "+o.Type+" - "+o.Doc, width-6), "\n      ") + "\n")
	}
	return b.String()
}

// Command agentbench holds office tasks for the four formats with a machine
// check of each result. It writes the documents and prompts, grades the files
// that come back, and with trials -start runs an agent on each.
//
//	agentbench -program P list
//	agentbench -program P fixtures DIR    DIR/<task>/in.<ext> and prompt.txt
//	agentbench -program P grade TASK DIR  the grade of DIR/out.<ext>, as JSON
//	agentbench -program P selftest        the check of each task, checked
//	agentbench -program P trials FLAGS    the agents' commands; -start runs them
//	agentbench serve COMMAND...           the agent's one tool, for trials
package main

import (
	"bytes"
	_ "embed"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/tools/repo"
)

//go:embed tasks.json
var tasksJSON []byte

//go:embed fixtures.json
var fixturesJSON []byte

//go:embed coverage.json
var coverageJSON []byte

//go:embed coverage_fixtures.json
var coverageFixturesJSON []byte

// set is the tasks and the documents they are about.
type set struct{ tasks, fixtures []byte }

// sets are the sets of tasks by name.
var sets = map[string]set{
	"office":   {tasksJSON, fixturesJSON},
	"coverage": {coverageJSON, coverageFixturesJSON},
}

// task is one request and the plan that fulfils it.
type task struct {
	ID    string `json:"id"`
	Input string `json:"input"`
	// HeldOut marks a task that no change to the help may be fitted to.
	HeldOut bool   `json:"held_out"`
	Prompt  string `json:"prompt"`
	// Plan makes the wanted document, and Then after it.
	Plan json.RawMessage `json:"plan"`
	Then json.RawMessage `json:"then"`
	// Free are the fields of a new object that the prompt leaves open, and
	// as "list.field" those of every member of a list without ids.
	Free []string `json:"free"`
	// Same are formulas as good as the formula As; # is the row.
	Same []string `json:"same"`
	As   string   `json:"as"`
	// Extra is a change the task does not ask for, where the format's one
	// does not fit the document.
	Extra json.RawMessage `json:"extra"`
	// Notes say why the task was changed.
	Notes string `json:"notes"`
}

// format is the format of the task's document.
func (t task) format() string { return strings.TrimPrefix(filepath.Ext(t.Input), ".") }

// fixture says how a document is made.
type fixture struct {
	HTML string          `json:"html"`
	From string          `json:"from"`
	Copy string          `json:"copy"`
	Plan json.RawMessage `json:"plan"`
}

// bench is the program under the tasks and the documents made so far.
type bench struct {
	program  string
	dir      string
	fixtures map[string]fixture
	made     map[string]string
}

// main runs the command.
func main() {
	program := flag.String("program", "", "the documentdriver program to make and read documents with")
	name := flag.String("set", "office", "the set of tasks: office or coverage")
	flag.Parse()
	if err := run(*program, *name, flag.Args()); err != nil {
		fmt.Fprintln(os.Stderr, "agentbench:", err)
		os.Exit(1)
	}
}

// loadTasks returns the tasks of a set in order.
func loadTasks(name string) ([]task, error) {
	of, ok := sets[name]
	if !ok {
		return nil, fmt.Errorf("no set of tasks %q: office or coverage", name)
	}
	var tasks []task
	if err := json.Unmarshal(of.tasks, &tasks); err != nil {
		return nil, fmt.Errorf("the tasks of %s: %w", name, err)
	}
	return tasks, nil
}

// newBench returns a bench for a set of tasks that works in dir.
func newBench(program, name, dir string) (*bench, error) {
	program, err := filepath.Abs(program)
	if err != nil {
		return nil, fmt.Errorf("find the program: %w", err)
	}
	b := &bench{program: program, dir: dir, made: map[string]string{}}
	if err := json.Unmarshal(sets[name].fixtures, &b.fixtures); err != nil {
		return nil, fmt.Errorf("the documents of %s: %w", name, err)
	}
	return b, nil
}

// run runs one command.
func run(program, name string, args []string) (err error) {
	tasks, err := loadTasks(name)
	if err != nil {
		return err
	}
	if len(args) == 1 && args[0] == "list" {
		for _, t := range tasks {
			fmt.Printf("%s\t%s\t%t\t%s\n", t.ID, t.Input, t.HeldOut, t.Prompt)
		}
		return nil
	}
	if len(args) > 1 && args[0] == "serve" {
		return serve(args[1:], os.Stdin, os.Stdout)
	}
	if program == "" {
		return errors.New("name the program with -program")
	}
	dir, err := os.MkdirTemp("", "agentbench-")
	if err != nil {
		return fmt.Errorf("make a directory: %w", err)
	}
	defer func() { err = errors.Join(err, os.RemoveAll(dir)) }()
	b, err := newBench(program, name, dir)
	if err != nil {
		return err
	}
	switch {
	case len(args) == 2 && args[0] == "fixtures":
		for _, t := range tasks {
			if err := b.materialise(t, filepath.Join(args[1], t.ID)); err != nil {
				return fmt.Errorf("%s: %w", t.ID, err)
			}
		}
		return nil
	case len(args) == 3 && args[0] == "grade":
		i := slices.IndexFunc(tasks, func(t task) bool { return t.ID == args[1] })
		if i < 0 {
			return fmt.Errorf("no task %s", args[1])
		}
		faults, err := b.grade(tasks[i], args[2])
		if err != nil {
			return err
		}
		return json.NewEncoder(os.Stdout).Encode(map[string]any{"task": args[1], "pass": len(faults) == 0, "faults": faults})
	case len(args) > 0 && args[0] == "trials":
		s, err := parseTrials(program, args[1:])
		if err != nil {
			return err
		}
		return s.run(b, tasks, os.Stdout)
	case len(args) == 1 && args[0] == "selftest":
		var faults error
		for _, t := range tasks {
			if err := b.selftest(t); err != nil {
				faults = errors.Join(faults, fmt.Errorf("%s: %w", t.ID, err))
			}
		}
		if faults != nil {
			return faults
		}
		fmt.Printf("%d tasks: each wanted document passes, and the input as it was and a further change fail\n", len(tasks))
		return nil
	}
	return errors.New("usage: agentbench -program P [-set office|coverage] list | fixtures DIR | grade TASK DIR | selftest | trials FLAGS")
}

// call runs the program and returns its result.
func (b *bench) call(args ...string) ([]byte, error) {
	var out, fault bytes.Buffer
	c := exec.Command(b.program, args...) //nolint:gosec // G204: the program the caller named, with arguments made here
	c.Stdout, c.Stderr = &out, &fault
	if err := c.Run(); err != nil {
		return nil, fmt.Errorf("%s: %w: %s", strings.Join(args, " "), err, fault.String())
	}
	return out.Bytes(), nil
}

// input returns the path of a fixture, made on first use.
func (b *bench) input(name string) (string, error) {
	if p, ok := b.made[name]; ok {
		return p, nil
	}
	f, ok := b.fixtures[name]
	if !ok {
		return "", fmt.Errorf("no fixture %s", name)
	}
	p, format := filepath.Join(b.dir, name), strings.TrimPrefix(filepath.Ext(name), ".")
	var err error
	switch {
	case f.Copy != "":
		var root string
		if root, err = repo.Root(); err == nil {
			err = copyFile(filepath.Join(root, filepath.FromSlash(f.Copy)), p)
		}
	case f.HTML != "":
		html := p + ".html"
		if err = os.WriteFile(html, []byte(f.HTML), 0o600); err == nil {
			_, err = b.call(format, "create", "--html", html, "-o", p)
		}
	case f.From != "":
		var from string
		if from, err = b.input(f.From); err == nil {
			err = b.apply(format, from, f.Plan, p)
		}
	default:
		plan := p + ".json"
		if err = os.WriteFile(plan, f.Plan, 0o600); err == nil {
			_, err = b.call(format, "create", plan, "-o", p)
		}
	}
	if err != nil {
		return "", fmt.Errorf("make %s: %w", name, err)
	}
	b.made[name] = p
	return p, nil
}

// copyFile copies a file.
func copyFile(from, to string) error {
	data, err := os.ReadFile(from) //nolint:gosec // G304: a path of the caller or the repository
	if err != nil {
		return fmt.Errorf("copy: %w", err)
	}
	if err := os.WriteFile(to, data, 0o600); err != nil {
		return fmt.Errorf("copy: %w", err)
	}
	return nil
}

// textAddress is a paragraph named by its text, or by its table cell, or an
// equation in it.
var textAddress = regexp.MustCompile(`"@([^"]+)"`)

// apply applies a plan whose addresses may be "@text", the paragraph that
// holds the text, or "@table:1/row:4/cell:1", the first one of a cell: a
// new Word document's ids are other ones every time.
func (b *bench) apply(format, in string, plan json.RawMessage, out string) error {
	var fault error
	plan = textAddress.ReplaceAllFunc(plan, func(m []byte) []byte {
		text, equation, _ := bytes.Cut(m[2:len(m)-1], []byte("/equation:"))
		id, err := b.paragraph(in, string(text))
		fault = errors.Join(fault, err)
		if len(equation) > 0 {
			id += "/equation:" + string(equation)
		}
		return []byte(`"` + id + `"`)
	})
	if fault != nil {
		return fault
	}
	file := out + ".plan.json"
	if err := os.WriteFile(file, plan, 0o600); err != nil {
		return fmt.Errorf("write the plan: %w", err)
	}
	_, err := b.call(format, "apply", in, file, "-o", out)
	return err
}

// paragraph returns the id of the first paragraph that holds text, or of
// the first one in a table cell.
func (b *bench) paragraph(in, text string) (string, error) {
	data, err := b.call("docx", "read", in, "--view", "final", "--ids")
	if err != nil {
		return "", err
	}
	var doc struct {
		Markup string `json:"markup"`
	}
	if err := json.Unmarshal(data, &doc); err != nil {
		return "", fmt.Errorf("read the document: %w", err)
	}
	from := doc.Markup
	if _, cell, ok := strings.Cut(from, `id="`+text+`"`); ok {
		from = cell
	} else {
		i := strings.Index(from, text)
		if i < 0 {
			return "", fmt.Errorf("no paragraph holds %q", text)
		}
		from = from[strings.LastIndex(from[:i], ` id="`):]
	}
	_, from, _ = strings.Cut(from, ` id="`)
	id, _, _ := strings.Cut(from, `"`)
	return id, nil
}

// want makes the document the task asks for.
func (b *bench) want(t task) (string, error) {
	in, err := b.input(t.Input)
	if err != nil {
		return "", err
	}
	out := filepath.Join(b.dir, t.ID+"."+t.format())
	if err := b.apply(t.format(), in, t.Plan, out); err != nil {
		return "", err
	}
	if t.Then != nil {
		if err := b.apply(t.format(), out, t.Then, out); err != nil {
			return "", err
		}
	}
	return out, nil
}

// materialise writes the task's document and prompt into dir, and nothing
// of the check.
func (b *bench) materialise(t task, dir string) error {
	in, err := b.input(t.Input)
	if err != nil {
		return err
	}
	if err := os.MkdirAll(dir, 0o750); err != nil {
		return fmt.Errorf("make the task's directory: %w", err)
	}
	if err := copyFile(in, filepath.Join(dir, "in."+t.format())); err != nil {
		return err
	}
	prompt := fmt.Sprintf("%s\n\nThe file is in.%s. Save the result as out.%[2]s in the same directory and change nothing else in it.\n", t.Prompt, t.format())
	if err := os.WriteFile(filepath.Join(dir, "prompt.txt"), []byte(prompt), 0o600); err != nil {
		return fmt.Errorf("write the prompt: %w", err)
	}
	return nil
}

// grade compares dir/out with the document the task asks for and returns
// how they differ.
func (b *bench) grade(t task, dir string) ([]string, error) {
	want, err := b.want(t)
	if err != nil {
		return nil, err
	}
	out := filepath.Join(dir, "out."+t.format())
	if _, err := os.Stat(out); err != nil {
		return []string{"no out." + t.format()}, nil
	}
	return b.compare(t, want, out)
}

// compare returns how the document got differs from want.
func (b *bench) compare(t task, want, got string) ([]string, error) {
	in, err := b.input(t.Input)
	if err != nil {
		return nil, err
	}
	old, err := b.state(t, in, nil)
	if err != nil {
		return nil, err
	}
	w, err := b.state(t, want, old)
	if err != nil {
		return nil, err
	}
	g, err := b.state(t, got, old)
	if err != nil {
		return []string{"cannot be read: " + err.Error()}, nil
	}
	return diff("", w.view, g.view), nil
}

// selftest checks that the task's check passes the wanted document, and
// neither the input as it was nor a document with one more change.
func (b *bench) selftest(t task) error {
	want, err := b.want(t)
	if err != nil {
		return err
	}
	in, err := b.input(t.Input)
	if err != nil {
		return err
	}
	more := filepath.Join(b.dir, "more-"+t.ID+"."+t.format())
	change := t.Extra
	if change == nil {
		change = extra[t.format()]
	}
	if err := b.apply(t.format(), want, change, more); err != nil {
		return err
	}
	for _, c := range []struct {
		name, file string
		pass       bool
	}{{"the wanted document", want, true}, {"the input", in, false}, {"one more change", more, false}} {
		faults, err := b.compare(t, want, c.file)
		if err != nil {
			return err
		}
		if (len(faults) == 0) != c.pass {
			return fmt.Errorf("%s: faults %q", c.name, faults)
		}
	}
	return nil
}

// extra is a change no task asks for, by format.
var extra = map[string]json.RawMessage{
	"docx": json.RawMessage(`{"change_mode":"direct","ops":[{"op":"text.format","at":"@Supply","select":"Supply","italic":true}]}`),
	"xlsx": json.RawMessage(`{"ops":[{"op":"range.format","at":"Orders!A2","italic":true}]}`),
	"vsdx": json.RawMessage(`{"ops":[{"op":"object.move","at":"page0/s1","dy":2}]}`),
	"pptx": json.RawMessage(`{"ops":[{"op":"object.move","at":"slide1/s10","dx":2}]}`),
}

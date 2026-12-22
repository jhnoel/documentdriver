package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"time"
)

// maxTrials is the most trials one command may start.
const maxTrials = 300

// trials are the settings of a set of agent trials.
type trials struct {
	program, wasm, fonts string // the native program, to grade with, and the one the agent runs
	node, claude, skills string
	out, tasks           string
	models               []string
	repeats, limit       int
	timeout              time.Duration
	budget               string
	start                bool
}

// trial is one run of one agent.
type trial struct {
	task   task
	model  string
	number int
}

// name is the trial's directory.
func (t trial) name() string { return fmt.Sprintf("%s.%s.%d", t.task.ID, t.model, t.number) }

// parseTrials reads the flags of the command trials.
func parseTrials(program string, args []string) (*trials, error) {
	s := &trials{program: program}
	f := flag.NewFlagSet("trials", flag.ContinueOnError)
	f.StringVar(&s.wasm, "wasm", "", "the WebAssembly build the agent runs (tools/build-wasm.sh)")
	f.StringVar(&s.fonts, "fonts", "crates/render_fonts/fonts", "its fonts")
	f.StringVar(&s.node, "node", "node", "Node, which runs it")
	f.StringVar(&s.claude, "claude", "claude", "Claude Code")
	f.StringVar(&s.skills, "skills", "", "give the agent <directory>/<format>/SKILL.md")
	f.StringVar(&s.out, "out", "", "the directory for the results, new and outside the repository")
	f.StringVar(&s.tasks, "tasks", "*", "the tasks, by pattern: docx-*,pptx-move")
	models := f.String("models", "haiku", "the models")
	f.IntVar(&s.repeats, "repeats", 1, "trials of each task with each model")
	f.IntVar(&s.limit, "most", 24, "refuse to start more trials than this")
	f.DurationVar(&s.timeout, "timeout", 5*time.Minute, "the time limit of a trial")
	f.StringVar(&s.budget, "budget", "0.50", "the most a trial may cost, in US dollars")
	f.BoolVar(&s.start, "start", false, "start the agents; without it the commands are printed")
	if err := f.Parse(args); err != nil {
		return nil, fmt.Errorf("trials: %w", err)
	}
	s.models = strings.Split(*models, ",")
	if s.wasm == "" || s.out == "" || f.NArg() != 0 {
		return nil, errors.New("trials: give -wasm and -out, and no arguments")
	}
	if s.limit > maxTrials {
		return nil, fmt.Errorf("trials: -most is at most %d", maxTrials)
	}
	return s, nil
}

// choose returns the trials the settings name.
func (s *trials) choose(tasks []task) ([]trial, error) {
	var out []trial
	for n := range s.repeats {
		for _, t := range tasks {
			named := slices.ContainsFunc(strings.Split(s.tasks, ","), func(p string) bool {
				ok, err := filepath.Match(p, t.ID)
				return err == nil && ok
			})
			for _, m := range s.models {
				if named {
					out = append(out, trial{t, m, n + 1})
				}
			}
		}
	}
	if len(out) == 0 || len(out) > s.limit {
		return nil, fmt.Errorf("trials: %d trials; at least 1 and at most %d (-most)", len(out), s.limit)
	}
	return out, nil
}

// command returns the command line of a trial's agent, whose files are in
// work. The agent has one tool and no other: no shell, no file tool, no web.
func (s *trials) command(t trial, work, self string) ([]string, error) {
	root, err := filepath.Abs(".")
	if err != nil {
		return nil, fmt.Errorf("find the directory: %w", err)
	}
	abs := func(p string) string {
		if filepath.IsAbs(p) {
			return p
		}
		return filepath.Join(root, p)
	}
	server := map[string]any{"mcpServers": map[string]any{"files": map[string]any{
		"command": self,
		"args":    []string{"serve", s.node, "--no-warnings", abs("eval/cmd/agentbench/program.mjs"), abs(s.wasm), abs(s.fonts), work},
	}}}
	config, err := json.Marshal(server)
	if err != nil {
		return nil, fmt.Errorf("write the tool's settings: %w", err)
	}
	args := []string{s.claude, "-p", "--model", t.model,
		"--tools", "", "--strict-mcp-config", "--mcp-config", string(config),
		"--allowedTools", "mcp__files__" + toolName, "--permission-mode", "dontAsk",
		"--setting-sources", "", "--disable-slash-commands", "--no-session-persistence",
		"--max-budget-usd", s.budget, "--output-format", "stream-json", "--verbose"}
	if s.skills != "" {
		skill, err := os.ReadFile(filepath.Join(s.skills, t.task.format(), "SKILL.md")) //nolint:gosec // G304: the directory the caller named
		if err != nil {
			return nil, fmt.Errorf("read the skill: %w", err)
		}
		args = append(args, "--append-system-prompt", string(skill))
	}
	return args, nil
}

// run prints the trials' commands, or starts them one after the other.
func (s *trials) run(b *bench, tasks []task, w io.Writer) error {
	all, err := s.choose(tasks)
	if err != nil {
		return err
	}
	self, err := os.Executable()
	if err != nil {
		return fmt.Errorf("find this program: %w", err)
	}
	out, err := filepath.Abs(s.out)
	if err != nil {
		return fmt.Errorf("find the results' directory: %w", err)
	}
	for _, t := range all {
		dir := filepath.Join(out, t.name())
		work := filepath.Join(dir, "work")
		args, err := s.command(t, work, self)
		if err != nil {
			return err
		}
		if !s.start {
			if _, err := fmt.Fprintf(w, "%s: %q\n", t.name(), args); err != nil {
				return fmt.Errorf("print: %w", err)
			}
			continue
		}
		result, err := s.one(b, t, args, dir, work)
		if err != nil {
			return fmt.Errorf("%s: %w", t.name(), err)
		}
		if err := json.NewEncoder(w).Encode(result); err != nil {
			return fmt.Errorf("print: %w", err)
		}
	}
	return nil
}

// one runs one trial and grades it. The transcript is dir/transcript.jsonl.
func (s *trials) one(b *bench, t trial, args []string, dir, work string) (map[string]any, error) {
	if err := os.Mkdir(filepath.Dir(dir), 0o750); err != nil && !errors.Is(err, os.ErrExist) {
		return nil, fmt.Errorf("make the results' directory: %w", err)
	}
	if err := os.Mkdir(dir, 0o750); err != nil {
		return nil, fmt.Errorf("make the trial's directory: %w", err)
	}
	if err := b.materialise(t.task, work); err != nil {
		return nil, err
	}
	// The prompt goes to the agent, not into its files.
	file := filepath.Join(work, "prompt.txt")
	prompt, err := os.ReadFile(file) //nolint:gosec // G304: written just above
	if err != nil {
		return nil, fmt.Errorf("read the prompt: %w", err)
	}
	if err := os.Remove(file); err != nil {
		return nil, fmt.Errorf("remove the prompt: %w", err)
	}
	log, err := os.Create(filepath.Join(dir, "transcript.jsonl")) //nolint:gosec // G304: in the directory made above
	if err != nil {
		return nil, fmt.Errorf("make the transcript: %w", err)
	}
	ctx, cancel := context.WithTimeout(context.Background(), s.timeout)
	defer cancel()
	c := exec.CommandContext(ctx, args[0], args[1:]...) //nolint:gosec // G204: the command -start was given for
	c.Dir, c.Stdin, c.Stdout, c.Stderr = work, strings.NewReader(string(prompt)), log, log
	c.WaitDelay = 5 * time.Second // The tool's server ends with its standard input.
	status := "ok"
	if err := c.Run(); err != nil {
		status = err.Error()
	}
	if ctx.Err() != nil {
		status = "timeout"
	}
	if err := log.Close(); err != nil {
		return nil, fmt.Errorf("write the transcript: %w", err)
	}
	faults, err := b.grade(t.task, work)
	if err != nil {
		return nil, err
	}
	return map[string]any{"task": t.task.ID, "model": t.model, "repeat": t.number, "status": status, "pass": len(faults) == 0, "faults": faults}, nil
}

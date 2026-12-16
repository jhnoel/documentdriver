// Command docxbench runs paired DOCX editing tasks against two local binaries.
package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// usage is measured by the agent runner over its entire session.
type usage struct {
	Input    int `json:"input_tokens"`
	Output   int `json:"output_tokens"`
	Attempts int `json:"attempts"`
	Rejected int `json:"rejected_plans"`
}

// result includes failures so comparisons never discard unsuccessful edits.
type result struct {
	Task    string `json:"task"`
	Pair    int    `json:"pair"`
	Arm     string `json:"arm"`
	Success bool   `json:"success"`
	Error   string `json:"error,omitempty"`
	Usage   *usage `json:"usage,omitempty"`
	Tokens  *int   `json:"total_tokens,omitempty"`
	grade
}

// recordUsage includes failed attempts in the session total.
func (r *result) recordUsage(raw []byte) error {
	var u usage
	if err := json.Unmarshal(raw, &u); err != nil || u.Input <= 0 || u.Output <= 0 || u.Input > math.MaxInt-u.Output || u.Attempts < 1 || u.Rejected < 0 || u.Rejected > u.Attempts {
		return errors.New("invalid usage report")
	}
	n := u.Input + u.Output
	r.Usage = &u
	r.Tokens = &n
	return nil
}

// trial gives the runner only its own fresh document, binary and prompt.
func (t task) trial(binary, runner, arm string, pair int, input []byte) (r result) {
	r = result{Task: t.name, Pair: pair, Arm: arm}
	dir, err := os.MkdirTemp("", "docxbench-")
	if err != nil {
		r.Error = err.Error()
		return r
	}
	defer func() {
		if err := os.RemoveAll(dir); err != nil {
			r.Error = err.Error()
			r.Success = false
		}
	}()
	path := filepath.Join(dir, "task.docx")
	if err := os.WriteFile(path, input, 0600); err != nil {
		r.Error = err.Error()
		return r
	}
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Minute)
	defer cancel()
	if runner == "" {
		plan, err := t.reference(input, arm == "candidate")
		if err != nil {
			r.Error = err.Error()
			return r
		}
		cmd := exec.CommandContext(ctx, binary, "docx", "apply", path, "-") //nolint:gosec // G204: caller-selected local CLI, fixed arguments
		cmd.Stdin = strings.NewReader(plan)
		if out, err := cmd.CombinedOutput(); err != nil {
			r.Error = fmt.Sprintf("reference: %v: %.500s", err, out)
			return r
		}
	} else {
		prompt := "Use the supplied docx executable. Edit the file in place and preserve everything else. Use direct mode unless tracking is requested. " + t.prompt
		cmd := exec.CommandContext(ctx, runner, binary, path, prompt) //nolint:gosec // G204: explicit evaluation adapter, never document input
		cmd.Dir = dir
		raw, err := cmd.Output()
		if err != nil {
			r.Error = err.Error()
			return r
		}
		if err := r.recordUsage(raw); err != nil {
			r.Error = err.Error()
			return r
		}
	}
	output, err := os.ReadFile(path)
	if err != nil {
		r.Error = err.Error()
		return r
	}
	r.grade, err = t.check(output)
	if err != nil {
		r.Error = err.Error()
		return r
	}
	r.Success = r.grade == (grade{})
	return r
}

// run alternates arm order and writes a JSON record for every trial.
func run() error {
	base := flag.String("baseline", "", "baseline documentdriver executable (run as documentdriver docx)")
	next := flag.String("candidate", "", "candidate documentdriver executable (run as documentdriver docx)")
	runner := flag.String("runner", "", "agent adapter executable, omitted for offline reference plans")
	pairs := flag.Int("pairs", 1, "paired repetitions per task")
	flag.Parse()
	if *base == "" || *next == "" || *pairs < 1 {
		return errors.New("provide -baseline and -candidate and a positive -pairs")
	}
	for _, p := range []*string{base, next, runner} {
		if *p != "" {
			abs, err := filepath.Abs(*p)
			if err != nil {
				return err
			}
			*p = abs
		}
	}
	failed := 0
	for i, t := range tasks() {
		input, err := t.fixture(t.before)
		if err != nil {
			return err
		}
		for pair := range *pairs {
			for k := range 2 {
				arm, binary := "baseline", *base
				if (i+pair+k)%2 == 1 {
					arm, binary = "candidate", *next
				}
				r := t.trial(binary, *runner, arm, pair+1, input)
				if !r.Success {
					failed++
				}
				raw, err := cli.Marshal(r)
				if err != nil {
					return err
				}
				if err := cli.WriteJSON(os.Stdout, raw, false); err != nil {
					return err
				}
			}
		}
	}
	if failed > 0 {
		return fmt.Errorf("%d failed trials", failed)
	}
	return nil
}

// main exits unsuccessfully on task or infrastructure failures.
func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

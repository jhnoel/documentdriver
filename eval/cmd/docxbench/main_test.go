package main

import (
	"bytes"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// TestGrade checks the grader against missing edits, correct final content,
// and plausible mistakes with the right text but wrong formatting or review.
func TestGrade(t *testing.T) {
	for _, task := range tasks() {
		t.Run(task.name, func(t *testing.T) {
			check := func(input string) grade {
				t.Helper()
				data, err := task.fixture(input)
				if err != nil {
					t.Fatal(err)
				}
				g, err := task.check(data)
				if err != nil {
					t.Fatal(err)
				}
				return g
			}
			if g := check(task.before); g == (grade{}) {
				t.Error("unchanged input passed")
			}
			g := check(task.after)
			if task.name == "review" {
				if !g.Review {
					t.Error("untracked replacement with no comment passed")
				}
			} else if g != (grade{}) {
				t.Errorf("correct target failed: %+v", g)
			}
			if task.name == "format" {
				if g := check(`<p class="Quote"><i>Due <b>July</b> now</i></p>`); !g.Formatting || g.WrongTarget {
					t.Errorf("inherited italic flattened: %+v", g)
				}
			}
			if task.name == "occurrence" {
				if g := check("<p>North red red</p><p>South blue red</p>"); !g.WrongTarget || g.Review {
					t.Errorf("wrong occurrence: %+v", g)
				}
			}
		})
	}
}

// TestUsage checks a retry and rejects impossible or missing measurements.
func TestUsage(t *testing.T) {
	var r result
	if err := r.recordUsage([]byte(`{"input_tokens":1900,"output_tokens":400,"attempts":2,"rejected_plans":1}`)); err != nil || r.Tokens == nil || *r.Tokens != 2300 || r.Usage.Rejected != 1 {
		t.Fatalf("%v %+v", err, r)
	}
	for _, raw := range []string{`{}`, `{"input_tokens":1,"output_tokens":4,"attempts":1,"rejected_plans":2}`} {
		if err := r.recordUsage([]byte(raw)); err == nil {
			t.Errorf("accepted %s", raw)
		}
	}
}

// TestReadBudget bounds default CLI output on a deterministic repeated table.
// A local token counter enables the exact o200k_base gate without shipping a
// tokenizer dependency. The byte bound always runs, including in make check.
func TestReadBudget(t *testing.T) {
	task := task{before: "<table>" + strings.Repeat("<tr><td>A</td><td>B</td><td>C</td></tr>", 32) + "</table>"}
	b, err := task.fixture(task.before)
	if err != nil {
		t.Fatal(err)
	}
	r, err := read.Read(b, "document", "", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	raw, err := read.EncodeResult(r, false)
	if err != nil {
		t.Fatal(err)
	}
	t.Logf("%d bytes", len(raw))
	if len(raw) > 9500 {
		t.Errorf("table output grew to %d bytes", len(raw))
	}
	if counter := os.Getenv("DOCX_TOKEN_COUNTER"); counter != "" {
		cmd := exec.Command(counter) //nolint:gosec // G204: developer-supplied tokenizer, no document-controlled arguments
		cmd.Stdin = strings.NewReader(raw)
		out, err := cmd.Output()
		if err != nil {
			t.Fatal(err)
		}
		n, err := strconv.Atoi(string(bytes.TrimSpace(out)))
		if err != nil || n <= 0 || n > 4350 {
			t.Fatalf("token count %q: %v", out, err)
		}
		t.Logf("%d tokens", n)
	}
}

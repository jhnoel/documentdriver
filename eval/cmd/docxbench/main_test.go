package main

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
)

// TestGrade checks the grader against missing edits, correct final content,
// and plausible mistakes with the right text but wrong formatting or review.
func TestGrade(t *testing.T) {
	for _, task := range tasks() {
		t.Run(task.name, func(t *testing.T) {
			check := func(input string) grade {
				t.Helper()
				data, err := create.Build(input)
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

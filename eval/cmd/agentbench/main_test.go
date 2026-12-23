package main

import (
	"encoding/json"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/repo"
)

// testBench returns a bench on the program of this checkout.
func testBench(t *testing.T) *bench {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	program := filepath.Join(dir, "documentdriver")
	c := exec.Command("go", "build", "-o", program, "./cmd/documentdriver")
	c.Dir = root
	if out, err := c.CombinedOutput(); err != nil {
		t.Fatalf("build the program: %v\n%s", err, out)
	}
	b, err := newBench(program, "office", dir)
	if err != nil {
		t.Fatal(err)
	}
	return b
}

// TestPrompts checks that a prompt speaks as an office worker would: it
// names no operation, and each task is there once.
func TestPrompts(t *testing.T) {
	tasks, err := loadTasks("office")
	if err != nil {
		t.Fatal(err)
	}
	operation := regexp.MustCompile(`\b[a-z]+\.[a-z_]+\b|\bplan\b|documentdriver`)
	seen := map[string]bool{}
	for _, task := range tasks {
		if seen[task.ID] || operation.MatchString(task.Prompt) {
			t.Errorf("%s: twice, or its prompt names an operation", task.ID)
		}
		seen[task.ID] = true
	}
}

// TestDropdownRefuses: a list whose alert only warns, or that has none,
// does not do what the prompt asks.
func TestDropdownRefuses(t *testing.T) {
	b := testBench(t)
	tasks, err := loadTasks("office")
	if err != nil {
		t.Fatal(err)
	}
	i := slices.IndexFunc(tasks, func(t task) bool { return t.ID == "xlsx-dropdown" })
	for _, extra := range []string{``, `,"show_error_message":true,"error":{"style":"warning"}`} {
		dir := t.TempDir()
		if err := b.materialise(tasks[i], dir); err != nil {
			t.Fatal(err)
		}
		plan := `{"ops":[{"op":"range.set_validation","at":"Orders!B2:B4","type":"list","items":["North","South","West"]` + extra + `}]}`
		if err := b.apply("xlsx", filepath.Join(dir, "in.xlsx"), json.RawMessage(plan), filepath.Join(dir, "out.xlsx")); err != nil {
			t.Fatal(err)
		}
		if faults, err := b.grade(tasks[i], dir); err != nil || len(faults) == 0 {
			t.Errorf("%q passes: %v", extra, err)
		}
	}
}

// TestChecks checks the check of each task, and that it takes another way to
// the same result.
func TestChecks(t *testing.T) {
	b := testBench(t)
	tasks, err := loadTasks("office")
	if err != nil {
		t.Fatal(err)
	}
	others := map[string]string{
		"docx-term":            `{"change_mode":"direct","ops":[{"op":"paragraph.replace","at":"@Invoices are due","html":"Invoices are due within 45 days. After 30 days interest is charged."}]}`,
		"docx-term-tracked":    `{"author":"Ada","change_mode":"track","ops":[{"op":"text.revise","at":"@Invoices are due","edits":[{"select":"within 30 days","with":"within 60 days"},{"select":"After 30 days","with":"After 60 days"}]}]}`,
		"xlsx-discount-column": `{"ops":[{"op":"range.set","at":"Orders!F1:F4","values":[["With tax"],["=E2+E2*TaxRate"],["=E3+E3*TaxRate"],["=E4+E4*TaxRate"]]},{"op":"range.format","at":"Orders!F1","bold":true}]}`,
		"xlsx-dropdown":        `{"ops":[{"op":"range.set_validation","at":"Orders!B2:B4","type":"list","items":["North","South","West"],"allow_blank":true,"show_error_message":true,"error":{"style":"stop","title":"Region","text":"Choose one."}}]}`,
		"vsdx-add-step":        `{"ops":[{"op":"object.add","at":"page0","as":"i","geom":"rect","name":"Step","box":[448,200,120,48],"html":"<p>Invoice</p>","fill":{"hex":"#DDEBF7"}},{"op":"object.add","at":"page0","kind":"connector","from":[508,148.2],"to":[508,200],"from_glue":"s3:3","to_glue":"$i:1","line":{"w":2,"end":"triangle"}}]}`,
		"pptx-add-box":         `{"ops":[{"op":"object.add","at":"slide1","kind":"shape","name":"Box 1","geom":"rect","box":[90,420,150,40],"html":"<p>Monitoring</p>","fill":{"scheme":"accent1"},"line":"none"}]}`,
	}
	for _, task := range tasks {
		if err := b.selftest(task); err != nil {
			t.Errorf("%s: %v", task.ID, err)
			continue
		}
		plan, ok := others[task.ID]
		if !ok {
			continue
		}
		dir := t.TempDir()
		if err := b.materialise(task, dir); err != nil {
			t.Fatal(err)
		}
		ext := "." + task.format()
		if err := b.apply(task.format(), filepath.Join(dir, "in"+ext), json.RawMessage(plan), filepath.Join(dir, "out"+ext)); err != nil {
			t.Errorf("%s: %v", task.ID, err)
			continue
		}
		faults, err := b.grade(task, dir)
		if err != nil || len(faults) != 0 {
			t.Errorf("%s, another way: %q, %v", task.ID, faults, err)
		}
	}
}

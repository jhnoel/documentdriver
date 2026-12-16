package singlebinary

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"
)

// outcome is what one run of a binary left behind.
type outcome struct {
	code           int
	stdout, stderr string
	// files are the working directory's files afterwards, by name.
	files map[string]string
}

// run runs bin with args in a fresh working directory holding the case's
// files.
func run(dir, bin string, args []string, c testCase) (outcome, error) {
	var o outcome
	work, err := os.MkdirTemp(dir, "run")
	if err != nil {
		return o, err
	}
	defer os.RemoveAll(work)
	for name, body := range c.files {
		path := filepath.Join(work, name)
		if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
			return o, err
		}
		if err := os.WriteFile(path, []byte(body), 0o600); err != nil {
			return o, err
		}
	}
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Minute)
	defer cancel()
	cmd := exec.CommandContext(ctx, bin, args...)
	cmd.Dir, cmd.Stdin = work, strings.NewReader(c.stdin)
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	if err := cmd.Run(); err != nil {
		if _, ok := errors.AsType[*exec.ExitError](err); !ok {
			return o, err
		}
	}
	if o.code = cmd.ProcessState.ExitCode(); o.code < 0 {
		return o, fmt.Errorf("%s %q: killed", bin, args)
	}
	o.stdout, o.stderr, o.files = stdout.String(), stderr.String(), map[string]string{}
	err = filepath.WalkDir(work, func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		body, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		name, err := filepath.Rel(work, path)
		o.files[name] = string(body)
		return err
	})
	return o, err
}

// sameFiles names the first output file that differs, or "".
func sameFiles(a, b map[string]string) string {
	for name, body := range a {
		if other, ok := b[name]; !ok || other != body {
			return name
		}
	}
	for name := range b {
		if _, ok := a[name]; !ok {
			return name
		}
	}
	return ""
}

// tally is what the comparison counted.
type tally struct {
	sync.Mutex
	// cases and written count the case groups and the output files
	// compared; kinds the occurrences of each intended difference and
	// kindCases the cases that had it; omitted the outcomes of the form
	// with no format; lines the distinct lines that needed a rewrite.
	cases, written, kinds, kindCases, omitted, lines map[string]int
	// refused counts why a format could not be recognised, by document,
	// for the commands the named form runs.
	refused     map[string]int
	unexplained int
}

// TestEquivalence runs the command corpus through the old binaries, the
// new program with the format named, and the new program with the format
// left out. Exit codes and output files must be identical; stdout and
// stderr must be the old text once the rewrites are taken out; and the
// form with no format must equal the named one byte for byte, or be
// refused before a format is established.
func TestEquivalence(t *testing.T) {
	old := os.Getenv("SINGLE_BINARY_OLD")
	if old == "" {
		t.Skip("SINGLE_BINARY_OLD not set")
	}
	root := repoRoot(t)
	dir := t.TempDir()
	program := filepath.Join(dir, "documentdriver")
	build := exec.Command("go", "build", "-trimpath", "-ldflags", "-X main.version=9.9.9", "-o", program, "./cmd/documentdriver")
	build.Dir = root
	if out, err := build.CombinedOutput(); err != nil {
		t.Fatalf("build: %v\n%s", err, out)
	}
	oldRun := func(format string, args ...string) string {
		o, err := run(dir, filepath.Join(old, format), args, testCase{})
		if err != nil {
			t.Fatal(err)
		}
		return o.stdout
	}
	b := &builder{t: t, root: root}
	b.documents(func(format string, args ...string) string {
		out := filepath.Join(t.TempDir(), "created."+format)
		oldRun(format, append(append([]string{"create"}, args...), "-o", out)...)
		if _, err := os.Stat(out); err != nil {
			t.Fatal(err)
		}
		return out
	})
	b.helps()
	b.usages()
	b.damaged()
	b.reads(oldRun)
	b.writes()
	parallel := 4
	if s := os.Getenv("CORPUS_PARALLEL"); s != "" {
		n, err := strconv.Atoi(s)
		if err != nil || n < 1 {
			t.Fatalf("CORPUS_PARALLEL=%q", s)
		}
		parallel = n
	}
	n := &tally{cases: map[string]int{}, written: map[string]int{}, kinds: map[string]int{}, kindCases: map[string]int{}, omitted: map[string]int{}, lines: map[string]int{}, refused: map[string]int{}}
	work := make(chan testCase)
	var wg sync.WaitGroup
	for range parallel {
		wg.Go(func() {
			for c := range work {
				if problem := compare(dir, old, program, c, n); problem != "" {
					n.Lock()
					n.unexplained++
					if n.unexplained <= 60 {
						t.Errorf("%s: %s %.300q: %s", c.group, c.format, c.args, problem)
					}
					n.Unlock()
				}
			}
		})
	}
	for _, c := range b.cases {
		work <- c
	}
	close(work)
	wg.Wait()
	t.Logf("%d cases, old against new with the format named:\n%s", len(b.cases), table(n.cases))
	t.Logf("exit codes of the old binaries, and output files compared:\n%s", table(n.written))
	t.Logf("intended differences, by kind (occurrences):\n%s", table(n.kinds))
	t.Logf("intended differences, by kind (cases):\n%s", table(n.kindCases))
	t.Logf("the form with no format against the named form:\n%s", table(n.omitted))
	t.Logf("documents refused with no format that the named form reads, by format named, and how often:\n%s", table(n.refused))
	t.Logf("the %d distinct lines that needed a rewrite of wording (not the format key):\n%s", len(n.lines), table(n.lines))
	t.Logf("unexplained differences: %d", n.unexplained)
}

// compare runs one case three ways and returns what is wrong, or "".
func compare(dir, old, program string, c testCase, n *tally) string {
	was, err := run(dir, filepath.Join(old, c.format), c.args, c)
	if err != nil {
		return err.Error()
	}
	named, err := run(dir, program, append([]string{c.format}, c.args...), c)
	if err != nil {
		return err.Error()
	}
	counts := map[string]int{}
	stdout, stderr := normalise(c.format, named.stdout, counts), normalise(c.format, named.stderr, counts)
	n.Lock()
	n.cases[c.group]++
	n.written[fmt.Sprintf("exit %d", was.code)]++
	for name := range was.files {
		if _, given := c.files[name]; !given || was.files[name] != c.files[name] {
			n.written["files written"]++
		}
	}
	for kind, k := range counts {
		n.kinds[kind] += k
		n.kindCases[kind]++
	}
	for _, text := range []string{named.stdout, named.stderr} {
		for line := range strings.Lines(text) {
			line = strings.TrimSuffix(line, "\n")
			only := map[string]int{}
			if normalise(c.format, line, only); len(only) > 0 && !onlyFormatKey(only) {
				n.lines[c.format+": "+strings.TrimSpace(strings.Replace(line, `{"format":"`+c.format+`",`, "{", 1))]++
			}
		}
	}
	n.Unlock()
	switch name := sameFiles(was.files, named.files); {
	case was.code != named.code:
		return fmt.Sprintf("exit %d, was %d: %.300s%.300s", named.code, was.code, named.stderr, was.stderr)
	case name != "":
		return "output file " + name + " differs"
	case stdout != was.stdout:
		return "stdout differs " + firstDifference(was.stdout, stdout)
	case stderr != was.stderr:
		return "stderr differs " + firstDifference(was.stderr, stderr)
	case c.noDocument:
		return ""
	}
	return compareOmitted(dir, program, c, named, n)
}

// onlyFormatKey reports whether the format key is all that was found.
func onlyFormatKey(counts map[string]int) bool {
	for kind := range counts {
		if !strings.HasPrefix(kind, "format key") {
			return false
		}
	}
	return true
}

// compareOmitted runs the case with no format. It must print what the
// named form printed. The two ways it may not: the format could not be
// established (an errors object without one, and nothing written), or
// the package states another format than the one named.
func compareOmitted(dir, program string, c testCase, named outcome, n *tally) string {
	count := func(what string) {
		n.Lock()
		n.omitted[what]++
		n.Unlock()
	}
	got, err := run(dir, program, c.args, c)
	if err != nil {
		return err.Error()
	}
	if got.code == named.code && got.stdout == named.stdout && got.stderr == named.stderr && sameFiles(got.files, named.files) == "" {
		count("identical, exit " + strconv.Itoa(got.code))
		return ""
	}
	unchanged := sameFiles(got.files, c.files) == ""
	for _, code := range []string{"invalid_document", "io", "usage"} {
		if got.code != 0 && got.stdout == "" && unchanged && strings.HasPrefix(got.stderr, `{"errors":[{"code":"`+code+`"`) {
			switch {
			case strings.Replace(got.stderr, "{", `{"format":"`+c.format+`",`, 1) == named.stderr:
				count("no format established: the same " + code + " error, without the format key")
				return ""
			case named.code == 0 && code == "invalid_document" && c.format == "docx" && (c.args[0] == "validate" || c.args[0] == "xml"):
				// Design section 2.2: both commands read what they can of
				// an unusable package; it states no format to go by.
				count("no format established: docx " + c.args[0] + " reads an unusable package when named, refused as " + code)
				return ""
			case named.code == 0 && strings.Contains(got.stderr, "the package has 2 main-document relationships"):
				// The same table: one of Office's type and one of
				// Visio's. A named format counts only its own.
				count("no format established: main relationships of two types, read when named, refused as " + code)
				return ""
			case named.code == 0 && code != "usage":
				return "with no format, refused: " + got.stderr
			case code == "usage" && !strings.Contains(got.stderr, "name the format") && !strings.Contains(got.stderr, "has no format and no file"):
				return "with no format, another usage error: " + got.stderr
			}
			count(fmt.Sprintf("no format established: refused as %s (named: exit %d)", code, named.code))
			if named.code == 0 {
				_, why, _ := strings.Cut(got.stderr, c.args[1]+": ")
				n.Lock()
				n.refused[c.format+" "+filepath.Base(c.args[1])+": "+strings.TrimSuffix(strings.TrimSpace(why), `"}]}`)]++
				n.Unlock()
			}
			return ""
		}
	}
	if c.group == "damaged or foreign file" {
		for _, a := range apps() {
			if a.Tool != c.format && slices.ContainsFunc([]string{got.stdout, got.stderr}, func(s string) bool {
				return strings.HasPrefix(s, `{"format":"`+a.Tool+`",`) || strings.HasPrefix(s, "{\"format\":\""+a.Tool+"\",\n")
			}) {
				count("a document of another format than the one named: handled as the one it states")
				return ""
			}
		}
	}
	return "with no format: exit " + strconv.Itoa(got.code) + ", files " + sameFiles(got.files, named.files) + " " + firstDifference(named.stdout+named.stderr, got.stdout+got.stderr)
}

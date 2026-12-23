package cli

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"slices"
	"strings"
	"testing"
)

// testProgram is a program of two formats: aa reads, creates and has the
// topic ops; bb reads and draws. recognised records the paths asked
// about; a path names its format, "unknown" none.
func testProgram(recognised *[]string) *Program {
	app := func(tool string, topics map[string]func() string, commands ...*Command) *App {
		a := &App{Tool: tool, Version: "1.2.3", Summary: tool + " is a test.", Commands: commands, Handlers: map[string]Handler{}, Topics: topics}
		for _, c := range commands {
			a.Handlers[c.Name] = func(p *Parsed, stdout io.Writer) error {
				if p.Has("fail") {
					return Errorf(CodeNotFound, "--fail", "asked to fail")
				}
				b, err := Marshal(map[string]any{"ran": c.Name, "args": NonNil(p.Args)})
				if err != nil {
					return err
				}
				return p.WriteResult(stdout, b)
			}
		}
		return a
	}
	read := func() *Command {
		return &Command{Name: "read", Args: []string{"file"}, JSON: true, Summary: "read it", Flags: []Flag{{Name: "fail"}}}
	}
	program := &Program{
		Apps: []*App{
			app("bb", nil, read(), &Command{Name: "draw", Args: []string{"file"}, JSON: true, Summary: "draw it"}),
			app("aa", map[string]func() string{"ops": func() string { return "the aa ops\n" }}, read(), &Command{Name: "create", Args: []string{"plan"}, JSON: true, NoDocument: true, Summary: "make it"}),
		},
		Recognise: func(path string) (string, error) {
			*recognised = append(*recognised, path)
			format, _, _ := strings.Cut(path, ".")
			if format == "unknown" {
				return "", Errorf(CodeUsage, "", "cannot recognise it; name the format")
			}
			return format, nil
		},
	}
	program.Apps[1].Alias = "alpha"
	return program
}

// TestProgramDispatch is the table of design sections 2.1 to 2.4: what
// the first argument decides, when the document is asked for its format,
// and what carries the format in the output.
func TestProgramDispatch(t *testing.T) {
	const helpHint = "run `documentdriver help`"
	for _, c := range []struct {
		args string
		code int
		// out is stdout, or its start for help; errFormat, errCode,
		// errMessage and errHint are the errors object's.
		out                                     string
		errFormat, errCode, errMessage, errHint string
		// asked is the path recognition was asked about.
		asked string
	}{
		{args: "aa read f.x", out: `{"format":"aa","args":["f.x"],"ran":"read"}`},
		{args: "alpha read f.x", out: `{"format":"aa","args":["f.x"],"ran":"read"}`},
		{args: "help alpha ops", out: "the aa ops"},
		{args: "aa create p.json -", code: 2, errFormat: "aa", errCode: CodeUsage, errMessage: `aa create: unexpected argument "-": "p.json" is the input already, leave the "-" out`, errHint: "run `documentdriver aa help create`"},
		{args: "alpha nope", code: 2, errFormat: "aa", errCode: CodeUsage, errMessage: "aa has no command nope", errHint: "run `documentdriver aa help`"},
		{args: "aa read bb.x", out: `{"format":"aa","args":["bb.x"],"ran":"read"}`}, // a name is never overridden
		{args: "read aa.x", out: `{"format":"aa","args":["aa.x"],"ran":"read"}`, asked: "aa.x"},
		{args: "read bb.x --pretty", out: "{\n  \"format\": \"bb\",\n  \"args\": [", asked: "bb.x"},
		{args: "read aa", out: `{"format":"aa","args":["aa"],"ran":"read"}`, asked: "aa"}, // a file called as a format is
		{args: "aa create p", out: `{"format":"aa","args":["p"],"ran":"create"}`},
		{args: "", code: 2, errCode: CodeUsage, errMessage: "no command", errHint: helpHint},
		{args: "frob", code: 2, errCode: CodeUsage, errMessage: `unknown command "frob"`, errHint: helpHint},
		{args: "AA read f.x", code: 2, errCode: CodeUsage, errMessage: `unknown command "AA"`, errHint: helpHint},
		{args: "create p", code: 2, errCode: CodeUsage, errMessage: "create needs a format: `documentdriver aa create`", errHint: "run `documentdriver aa help create`"},
		{args: "read", code: 2, errCode: CodeUsage, errMessage: "read has no format and no file to take it from: name the format, or put the file first", errHint: helpHint},
		{args: "read --pretty aa.x", code: 2, errCode: CodeUsage, errMessage: "read has no format and no file to take it from: name the format, or put the file first", errHint: helpHint},
		{args: "read - aa.x", code: 2, errCode: CodeUsage, errMessage: "read has no format and no file to take it from: name the format, or put the file first", errHint: helpHint},
		{args: "read unknown.x", code: 2, errCode: CodeUsage, errMessage: "cannot recognise it; name the format", asked: "unknown.x"},
		{args: "draw aa.x", code: 2, errFormat: "aa", errCode: CodeUsage, errMessage: "aa has no command draw", errHint: "run `documentdriver aa help`", asked: "aa.x"},
		{args: "aa draw f.x", code: 2, errFormat: "aa", errCode: CodeUsage, errMessage: "aa has no command draw", errHint: "run `documentdriver aa help`"},
		{args: "aa", code: 2, errFormat: "aa", errCode: CodeUsage, errMessage: "no command", errHint: "run `documentdriver aa help`"},
		{args: "read aa.x --nope", code: 2, errFormat: "aa", errCode: CodeUsage, errMessage: "aa read: unknown flag --nope", errHint: "run `documentdriver aa help read`", asked: "aa.x"},
		{args: "read aa.x --fail", code: 1, errFormat: "aa", errCode: CodeNotFound, errMessage: "asked to fail", asked: "aa.x"},
		{args: "--version", out: `{"tool":"documentdriver","version":"1.2.3","contract":1,"formats":["aa","bb"]}`},
		{args: "bb --version", out: `{"tool":"documentdriver","version":"1.2.3","contract":1,"formats":["aa","bb"]}`},
		{args: "help", out: "documentdriver reads, edits and creates"},
		{args: "-h", out: "documentdriver reads, edits and creates"},
		{args: "--help", out: "documentdriver reads, edits and creates"},
		{args: "help aa", out: "aa is a test.\n\nusage: documentdriver aa <command> [arguments]"},
		{args: "aa help", out: "aa is a test.\n\nusage: documentdriver aa <command> [arguments]"},
		{args: "help aa ops", out: "the aa ops"},
		{args: "aa help read", out: "usage: documentdriver aa read <file>"},
		{args: "read aa.x --help", out: "usage: documentdriver aa read <file>", asked: "aa.x"},
		{args: "help read", code: 2, errCode: CodeUsage, errMessage: "help read needs a format; formats that have it: bb, aa", errHint: "run `documentdriver bb help read`"},
		{args: "help ops", code: 2, errCode: CodeUsage, errMessage: "help ops needs a format; formats that have it: aa", errHint: "run `documentdriver aa help ops`"},
		{args: "help aa ops read", out: "the aa ops\n\nusage: documentdriver aa read <file>"},
		{args: "help ops read", code: 2, errCode: CodeUsage, errMessage: "help ops read needs a format; formats that have them: aa", errHint: "run `documentdriver aa help ops read`"},
		{args: "help ops draw", code: 2, errCode: CodeUsage, errMessage: "no format has help on all of ops draw", errHint: helpHint},
		{args: "help ops frob", code: 2, errCode: CodeUsage, errMessage: `no help for "frob"`, errHint: helpHint},
		{args: "help frob", code: 2, errCode: CodeUsage, errMessage: `no help for "frob"`, errHint: helpHint},
		{args: "help aa frob", code: 2, errFormat: "aa", errCode: CodeUsage, errMessage: `no help for "frob"`, errHint: "run `documentdriver aa help`"},
	} {
		t.Run(c.args, func(t *testing.T) {
			var asked []string
			var stdout, stderr strings.Builder
			code := testProgram(&asked).Run(strings.Fields(c.args), &stdout, &stderr)
			if code != c.code || !strings.HasPrefix(stdout.String(), c.out) || (c.out == "") != (stdout.Len() == 0) {
				t.Errorf("exit %d, stdout %q; want %d, %q\n%s", code, stdout.String(), c.code, c.out, stderr.String())
			}
			want := []string(nil)
			if c.asked != "" {
				want = []string{c.asked}
			}
			if !slices.Equal(asked, want) {
				t.Errorf("recognition asked about %q, want %q", asked, want)
			}
			if c.code == 0 {
				return
			}
			var v struct {
				Format *string
				Errors []Error
			}
			if err := json.Unmarshal([]byte(stderr.String()), &v); err != nil || len(v.Errors) != 1 {
				t.Fatalf("stderr %q: %v", stderr.String(), err)
			}
			format := ""
			if v.Format != nil {
				format = *v.Format
			}
			e := v.Errors[0]
			if format != c.errFormat || (v.Format != nil) != (c.errFormat != "") || e.Code != c.errCode || e.Message != c.errMessage || e.Hint != c.errHint {
				t.Errorf("errors %s\nwant format %q %s %q hint %q", stderr.String(), c.errFormat, c.errCode, c.errMessage, c.errHint)
			}
		})
	}
}

// TestHelpTopics: help on several topics prints the pages there are, each
// as it is alone, and reports every other topic with exit code 2.
func TestHelpTopics(t *testing.T) {
	run := func(args string) (int, string, string) {
		var stdout, stderr strings.Builder
		code := testProgram(new([]string)).Run(strings.Fields(args), &stdout, &stderr)
		return code, stdout.String(), stderr.String()
	}
	_, ops, _ := run("aa help ops")
	_, read, _ := run("aa help read")
	for _, args := range []string{"aa help nope ops neither read", "help aa nope ops neither read"} {
		code, stdout, stderr := run(args)
		if code != ExitUsage || stdout != ops+"\n"+read {
			t.Errorf("%s: exit %d, %q", args, code, stdout)
		}
		if strings.Count(stderr, `"code":"usage"`) != 2 || !strings.Contains(stderr, "nope") || !strings.Contains(stderr, "neither") {
			t.Errorf("%s: stderr %s", args, stderr)
		}
	}
}

// TestOverview: the program's help lists every format with its commands,
// and both forms of a command line.
func TestOverview(t *testing.T) {
	var asked []string
	text := testProgram(&asked).overview()
	for _, want := range []string{"\n  bb  read draw\n", "\n  aa  read create\n", "documentdriver docx read in.docx", "documentdriver read in.docx", "format (aa)", "content\ntype of its main part"} {
		if !strings.Contains(text, want) {
			t.Errorf("the overview lacks %q:\n%s", want, text)
		}
	}
}

// TestResultWriter: the format is the result's first key, in each layout
// a handler writes (compact, one key per line, indented) and however the
// bytes are split between writes; output that is no JSON object is an
// error, never passed on without its format.
func TestResultWriter(t *testing.T) {
	for _, c := range []struct{ in, flags, want string }{
		{`{"base":1}`, "", `{"format":"aa","base":1}`},
		{"{\"base\":1,\n\"notes\":[]}\n", "", "{\"format\":\"aa\",\"base\":1,\n\"notes\":[]}\n"},
		{"{\n  \"base\": 1\n}\n", "pretty", "{\n  \"format\": \"aa\",\n  \"base\": 1\n}\n"},
	} {
		p := &Parsed{format: "aa", values: map[string]string{}}
		if c.flags != "" {
			p.values[c.flags] = "true"
		}
		for _, size := range []int{1, 2, 3, len(c.in)} {
			var b strings.Builder
			w := p.Result(&b)
			for part := range slices.Chunk([]byte(c.in), size) {
				if n, err := w.Write(part); err != nil || n != len(part) {
					t.Fatalf("%q by %d: wrote %d of %d, %v", c.in, size, n, len(part), err)
				}
			}
			if b.String() != c.want || !json.Valid([]byte(b.String())) {
				t.Errorf("%q by %d: %q, want %q", c.in, size, b.String(), c.want)
			}
		}
	}
	var b strings.Builder
	if _, err := fmt.Fprint((&Parsed{format: "aa"}).Result(&b), "[1]"); err == nil || b.Len() != 0 {
		t.Errorf("an array passed as a result: %v, %q", err, b.String())
	}
}

// detailed is an error with a detail of its own.
type detailed struct{ error }

// ExplainDetail returns the detail.
func (detailed) ExplainDetail() string { return "what it is instead" }

// TestWriteErrorsDetail: an entry shows its cause's detail when it has
// none of its own.
func TestWriteErrorsDetail(t *testing.T) {
	cause := detailed{errors.New("x")}
	var b strings.Builder
	WriteErrors(&b, "aa", Errors{{Code: CodeInvalidDocument, Message: "m", Cause: cause}, {Code: CodeInvalidDocument, Message: "m", Detail: "own", Cause: cause}})
	want := `{"format":"aa","errors":[{"code":"invalid_document","message":"m","detail":"what it is instead"},{"code":"invalid_document","message":"m","detail":"own"}]}` + "\n"
	if b.String() != want {
		t.Errorf("got %s want %s", b.String(), want)
	}
}

package main

import (
	"archive/zip"
	"bytes"
	"encoding/json"
	"io"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/docs"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// formatNames are the program's formats, in help order.
var formatNames = []string{"docx", "pptx", "xlsx", "vsdx"}

// exec runs the program and returns its exit code and streams.
func exec(args ...string) (code int, stdout, stderr string) {
	var out, errb bytes.Buffer
	code = program().Run(args, &out, &errb)
	return code, out.String(), errb.String()
}

// fixtures writes one document of each format and returns their paths.
func fixtures(t *testing.T) map[string]string {
	t.Helper()
	dir := t.TempDir()
	files := map[string]string{"pptx": testdeck.Minimal(t)}
	for f, input := range map[string][]string{"docx": {write(t, "in.html", "<p>One</p>")}, "xlsx": nil, "vsdx": nil} {
		files[f] = filepath.Join(dir, "new."+f)
		if code, _, stderr := exec(append([]string{f, "create", "-o", files[f]}, input...)...); code != cli.ExitOK {
			t.Fatalf("%s create: exit %d %s", f, code, stderr)
		}
	}
	return files
}

// rewrite copies the package at path to a new file called name, each
// member's body through change, which drops the member by returning nil.
func rewrite(t *testing.T, path, name string, change func(member, body string) *string) string {
	t.Helper()
	zr, err := zip.OpenReader(path)
	if err != nil {
		t.Fatal(err)
	}
	defer zr.Close()
	var members []opc.ZipMember
	for _, f := range zr.File {
		r, err := f.Open()
		if err != nil {
			t.Fatal(err)
		}
		b, err := io.ReadAll(r)
		if err != nil {
			t.Fatal(err)
		}
		if body := change(f.Name, string(b)); body != nil {
			members = append(members, opc.ZipMember{Name: f.Name, Body: *body})
		}
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	return write(t, name, string(b))
}

// write writes a file called name and returns its path.
func write(t *testing.T, name, body string) string {
	t.Helper()
	path := filepath.Join(t.TempDir(), name)
	if err := os.WriteFile(path, []byte(body), 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// mainTypes is the main content type each fixture has.
var mainTypes = map[string]string{
	"docx": ctypes.CTWordprocessingmlDocumentMain, "pptx": ctypes.CTPresentationmlPresentationMain,
	"xlsx": ctypes.CTSpreadsheetmlSheetMain, "vsdx": ctypes.CTMsVisioDrawingMain,
}

// retype returns the fixture of format with its main part's content type
// replaced by typ, under name.
func retype(t *testing.T, files map[string]string, format, typ, name string) string {
	t.Helper()
	return rewrite(t, files[format], name, func(member, body string) *string {
		if member == "[Content_Types].xml" {
			if !strings.Contains(body, `"`+mainTypes[format]+`"`) {
				t.Fatalf("the %s fixture has no main type %s: %s", format, mainTypes[format], body)
			}
			body = strings.Replace(body, `"`+mainTypes[format]+`"`, `"`+typ+`"`, 1)
		}
		return &body
	})
}

// TestEveryRowOpens is the law of design section 2.6: for every row of
// the recognition table, a document of that main type opens with the
// format the table names, and the named form says the same.
func TestEveryRowOpens(t *testing.T) {
	files := fixtures(t)
	seen := map[string]bool{}
	for _, row := range ctypes.MainFormats() {
		seen[row.Format] = true
		doc := retype(t, files, row.Format, row.ContentType, "in.bin")
		code, omitted, stderr := exec("read", doc)
		if code != cli.ExitOK || resultFormat(t, omitted) != row.Format {
			t.Errorf("%s: read: exit %d, %.200s %s; want format %s", row.ContentType, code, omitted, stderr, row.Format)
		}
		if _, named, _ := exec(row.Format, "read", doc); named != omitted {
			t.Errorf("%s: the named form prints something else", row.ContentType)
		}
	}
	if len(seen) != len(formatNames) {
		t.Errorf("the table has rows for %v, want all of %v", seen, formatNames)
	}
}

// resultFormat returns the value of the first key of a JSON result, which
// must be format, or "".
func resultFormat(t *testing.T, s string) string {
	t.Helper()
	dec := json.NewDecoder(strings.NewReader(s))
	for _, want := range []json.Token{json.Delim('{'), "format"} {
		if tok, err := dec.Token(); err != nil || tok != want {
			return ""
		}
	}
	var format string
	if err := dec.Decode(&format); err != nil || !json.Valid([]byte(s)) {
		return ""
	}
	return format
}

// TestFormatInEveryResult: every command of every format that prints JSON
// starts its result with its format, compact and with --pretty, and the
// omitted form prints the same bytes.
func TestFormatInEveryResult(t *testing.T) {
	files := fixtures(t)
	dir := t.TempDir()
	plans := map[string]string{
		"docx": `{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"T"}]}`,
		"pptx": `{"ops":[{"op":"document.set_properties","title":"T"}]}`,
		"xlsx": `{"ops":[{"op":"range.set","at":"Sheet1!A1","values":[[1]]}]}`,
		"vsdx": `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[72,72,144,72]}]}`,
	}
	html := write(t, "in.html", "<p>One</p>")
	for _, a := range program().Apps {
		f := a.Tool
		plan := write(t, "plan.json", plans[f])
		runs := map[string][][]string{
			"read":     {{files[f]}},
			"find":     {{files[f], "a"}},
			"apply":    {{files[f], plan, "--dry-run"}},
			"diff":     {{files[f], files[f]}},
			"validate": {{files[f]}},
			"xml":      nil, // source text, except docx's part list
			"media":    nil, // needs a drawing with an image: TestMediaCommand in internal/vsdx/cli
			"render":   nil, // pptx needs LibreOffice: TestRenderCommand in internal/pptx/cli
			"create":   {{"-o", filepath.Join(dir, "c."+f)}},
		}
		if f == "vsdx" {
			runs["render"] = [][]string{{files[f], "--page", "page0", "--renderer", "svg", "-o", filepath.Join(dir, "page.png")}}
		}
		if f == "docx" {
			runs["xml"], runs["create"] = [][]string{{files[f]}}, [][]string{{html, "--dry-run"}}
		}
		for _, c := range a.Commands {
			rows, ok := runs[c.Name]
			if !ok {
				t.Errorf("%s %s has no row here", f, c.Name)
			}
			for _, args := range rows {
				forms := [][]string{args}
				if c.JSON { // the command takes --pretty
					forms = append(forms, append(slices.Clone(args), "--pretty"))
				}
				for _, args := range forms {
					code, named, stderr := exec(append([]string{f, c.Name}, args...)...)
					if code != cli.ExitOK || resultFormat(t, named) != f {
						t.Errorf("%s %s %q: exit %d, %.200s %s", f, c.Name, args, code, named, stderr)
					}
					if c.NoDocument {
						continue
					}
					if code, omitted, stderr := exec(append([]string{c.Name}, args...)...); code != cli.ExitOK || omitted != named {
						t.Errorf("%s %q with no format: exit %d, %.200s %s; want what %s prints", c.Name, args, code, omitted, stderr, f)
					}
				}
			}
		}
	}
}

// TestRecognition is the table of design section 2.2 through the
// program: what each document gives with the format omitted, and named.
func TestRecognition(t *testing.T) {
	files := fixtures(t)
	workbook, err := os.ReadFile(files["xlsx"])
	if err != nil {
		t.Fatal(err)
	}
	const docm = "application/vnd.ms-word.document.macroEnabled.main+xml"
	typesPart, relsPart := "[Content_Types].xml", "_rels/.rels"
	drop := func(part string) func(string, string) *string {
		return func(member, body string) *string {
			if member == part {
				return nil
			}
			return &body
		}
	}
	edit := func(part, from, to string) func(string, string) *string {
		return func(member, body string) *string {
			if member == part {
				if !strings.Contains(body, from) {
					t.Fatalf("%s has no %s: %s", part, from, body)
				}
				body = strings.Replace(body, from, to, 1)
			}
			return &body
		}
	}
	second := `<Relationship Id="rIdSecond" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`
	for _, c := range []struct {
		name, doc string
		// omitted is the format the omitted form uses, or its error
		// code and a part of its message.
		omitted, message string
		// named is the format named beside it, and namedCode the error
		// code that gives ("" for success).
		named, namedCode string
	}{
		{"a workbook called .docx", write(t, "report.docx", string(workbook)), "xlsx", "", "docx", cli.CodeInvalidDocument},
		{"no extension", write(t, "report", string(workbook)), "xlsx", "", "xlsx", ""},
		{"a .docm", retype(t, files, "docx", docm, "in.docm"), cli.CodeUsage, "cannot recognise the format of", "docx", ""},
		{"an OLE compound file", write(t, "in.doc", "\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"+strings.Repeat("\x00", 504)), cli.CodeInvalidDocument, "OLE compound file", "docx", cli.CodeInvalidDocument},
		{"a text file", write(t, "in.docx", "hello"), cli.CodeInvalidDocument, "the file is not a zip package", "docx", cli.CodeInvalidDocument},
		{"no package relationships", rewrite(t, files["xlsx"], "in.xlsx", drop(relsPart)), cli.CodeInvalidDocument, "the package names no main document", "xlsx", cli.CodeInvalidDocument},
		{"two main relationships", rewrite(t, files["docx"], "in.docx", edit(relsPart, "</Relationships>", second)), cli.CodeInvalidDocument, "the package has 2 main-document relationships; it may have one", "docx", cli.CodeInvalidDocument},
		{"a main part that is not there", rewrite(t, files["docx"], "in.docx", drop("word/document.xml")), cli.CodeInvalidDocument, "", "docx", cli.CodeInvalidDocument},
		{"no content types", rewrite(t, files["docx"], "in.docx", drop(typesPart)), cli.CodeUsage, "name the format", "docx", ""},
		{"no file", filepath.Join(t.TempDir(), "absent.docx"), cli.CodeIO, "read the document: ", "docx", cli.CodeIO},
	} {
		t.Run(c.name, func(t *testing.T) {
			code, stdout, stderr := exec("read", c.doc)
			if slices.Contains(formatNames, c.omitted) {
				if code != cli.ExitOK || resultFormat(t, stdout) != c.omitted {
					t.Errorf("omitted: exit %d, %.200s %s; want format %s", code, stdout, stderr, c.omitted)
				}
			} else {
				wantExit := cli.ExitFailed
				if c.omitted == cli.CodeUsage {
					wantExit = cli.ExitUsage
				}
				format, e := errorObject(t, stderr)
				if code != wantExit || stdout != "" || format != "" || e.Code != c.omitted || !strings.Contains(e.Message, c.message) {
					t.Errorf("omitted: exit %d, stdout %.200q, %s; want %s %q and no format", code, stdout, stderr, c.omitted, c.message)
				}
			}
			code, stdout, stderr = exec(c.named, "read", c.doc)
			if c.namedCode == "" {
				if code != cli.ExitOK || resultFormat(t, stdout) != c.named {
					t.Errorf("%s: exit %d, %.200s %s", c.named, code, stdout, stderr)
				}
				return
			}
			if format, e := errorObject(t, stderr); code != cli.ExitFailed || format != c.named || e.Code != c.namedCode {
				t.Errorf("%s: exit %d, %s; want %s", c.named, code, stderr, c.namedCode)
			}
		})
	}
	// A named format that disagrees says what the package states it is.
	_, _, stderr := exec("docx", "read", files["xlsx"])
	if _, e := errorObject(t, stderr); !strings.Contains(e.Detail, "the package states its main part is a spreadsheet workbook (xlsx)") {
		t.Errorf("docx read of a workbook: %s", stderr)
	}
}

// errorObject decodes a failure's stderr: its format ("" when the key is
// absent) and its one error.
func errorObject(t *testing.T, stderr string) (string, cli.Error) {
	t.Helper()
	var v struct {
		Format *string     `json:"format"`
		Errors []cli.Error `json:"errors"`
	}
	dec := json.NewDecoder(strings.NewReader(stderr))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&v); err != nil || len(v.Errors) != 1 || v.Format != nil && *v.Format == "" {
		t.Errorf("stderr is not one errors object with one error: %v\n%s", err, stderr)
		return "", cli.Error{}
	}
	if v.Format == nil {
		return "", v.Errors[0]
	}
	return *v.Format, v.Errors[0]
}

// TestFormatWithoutTheCommand: a recognised or named format that lacks
// the command says so, as usage, with the format (design section 2.2).
func TestFormatWithoutTheCommand(t *testing.T) {
	files := fixtures(t)
	for _, c := range []struct{ format, command string }{{"xlsx", "render"}, {"pptx", "media"}, {"vsdx", "diff"}} {
		for _, args := range [][]string{{c.command, files[c.format]}, {c.format, c.command, files[c.format]}} {
			code, stdout, stderr := exec(args...)
			format, e := errorObject(t, stderr)
			if code != cli.ExitUsage || stdout != "" || format != c.format || e.Code != cli.CodeUsage || e.Message != c.format+" has no command "+c.command || e.Hint == "" || strings.Contains(e.Hint, " help") {
				t.Errorf("%v: exit %d, %s", args[:len(args)-1], code, stderr)
			}
		}
	}
}

// TestEveryMissingCommandHasAnAnswer: a command that a format has not and
// another has is in the format's table of what to use instead, and one the
// format has is not.
func TestEveryMissingCommandHasAnAnswer(t *testing.T) {
	apps := program().Apps
	for _, a := range apps {
		has := map[string]bool{}
		for _, c := range a.Commands {
			has[c.Name] = true
			if a.Instead[c.Name] != "" {
				t.Errorf("%s has %s, and says what to use instead", a.Tool, c.Name)
			}
		}
		for _, b := range apps {
			for _, c := range b.Commands {
				// The Go pptx has no create, which the program that ships has.
				if !c.Hidden && !has[c.Name] && c.Name != "create" && a.Instead[c.Name] == "" {
					t.Errorf("%s has no %s, and does not say what to use instead", a.Tool, c.Name)
				}
			}
		}
	}
}

// TestCreateNeedsAFormat: create has no document to recognise; the error
// lists the formats that create.
func TestCreateNeedsAFormat(t *testing.T) {
	code, _, stderr := exec("create", "plan.json", "-o", filepath.Join(t.TempDir(), "out.xlsx"))
	if format, e := errorObject(t, stderr); code != cli.ExitUsage || format != "" || e.Message != "create needs a format: `documentdriver docx|xlsx|vsdx create`" {
		t.Errorf("exit %d, %s", code, stderr)
	}
}

// TestHelpOfEveryTopic: `help <format> <topic>` and `<format> help
// <topic>` are one text for every command and topic, and the program's
// help names every command of every format.
func TestHelpOfEveryTopic(t *testing.T) {
	_, overview, _ := exec("help")
	for _, a := range program().Apps {
		topics := []string{}
		for _, c := range a.Commands {
			topics = append(topics, c.Name)
			if !strings.Contains(overview, " "+c.Name) {
				t.Errorf("the overview lacks %s %s", a.Tool, c.Name)
			}
		}
		for topic := range a.Topics {
			topics = append(topics, topic)
		}
		for _, topic := range topics {
			code, one, _ := exec("help", a.Tool, topic)
			_, two, _ := exec(a.Tool, "help", topic)
			if code != cli.ExitOK || one == "" || one != two {
				t.Errorf("help %s %s: exit %d, %d and %d bytes", a.Tool, topic, code, len(one), len(two))
			}
		}
	}
}

// TestVersion: one version, whichever format is named, with the formats.
func TestVersion(t *testing.T) {
	const want = `{"tool":"documentdriver","version":"0.0.0","contract":1,"formats":["docx","pptx","vsdx","xlsx"]}` + "\n"
	for _, args := range [][]string{{"--version"}, {"docx", "--version"}, {"pptx", "--version"}, {"xlsx", "--version"}, {"vsdx", "--version"}} {
		if code, out, _ := exec(args...); code != cli.ExitOK || out != want {
			t.Errorf("%v: exit %d, %s", args, code, out)
		}
	}
}

// TestExamplesAreOperations checks that the page of each operation shows its
// example, and that a plan takes it: what is refused is only what the
// example's addresses name, which the file lacks.
func TestExamplesAreOperations(t *testing.T) {
	files := fixtures(t)
	for f, examples := range map[string]string{"docx": docs.DocxExamples, "pptx": docs.PptxExamples, "vsdx": docs.VsdxExamples, "xlsx": docs.XlsxExamples} {
		_, table, _ := exec(f, "help", "ops")
		for line := range strings.Lines(examples) {
			line = strings.TrimSpace(line)
			op := strings.Split(line, `"`)[3]
			if _, page, _ := exec(f, "help", op); !strings.Contains(page, "\n\nexample:\n  "+line+"\n") || !strings.Contains(table, "\n"+op+" ") {
				t.Errorf("%s: no page with the example of %s", f, op)
			}
			plan := write(t, "plan.json", `{"ops": [`+line+`]}`)
			if f == "docx" {
				plan = write(t, "plan.json", `{"change_mode": "direct", "author": "Ann", "ops": [`+line+`]}`)
			}
			code, _, stderr := exec(f, "apply", "--dry-run", files[f], plan)
			if code != cli.ExitOK && strings.Count(stderr, `"code":`) != strings.Count(stderr, `"code":"not_found"`) {
				t.Errorf("%s: %s", op, stderr)
			}
		}
	}
}

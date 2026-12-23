package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestHintsSayWhatThereIs checks the hint of a command line that leaves out
// an argument, or a part of the document that a flag needs: what the
// argument is, or the parts the file has.
func TestHintsSayWhatThereIs(t *testing.T) {
	files := fixtures(t)
	for line, want := range map[string]string{
		"docx find FILE":                     "the query is the text to look for: `documentdriver docx find <file> <text>`",
		"pptx find FILE":                     "the query is the text to look for: `documentdriver pptx find <file> <text>`",
		"vsdx find FILE":                     "the query is the text to look for: `documentdriver vsdx find <file> <text>`",
		"xlsx find FILE":                     "the query is the text to look for: `documentdriver xlsx find <file> <text>`",
		"xlsx find":                          "run `documentdriver xlsx help find`",
		"pptx xml FILE":                      "`documentdriver pptx read <file> <slideN>` shows the address of each object of a slide",
		"vsdx xml FILE":                      "`documentdriver vsdx read <file> <pageN>` shows the address of each object of a page",
		"vsdx media FILE":                    "`documentdriver vsdx read <file> <pageN>` shows the address of each object of a page",
		"pptx read FILE --detail full":       "slides of the file: slide1",
		"pptx render FILE -o x.png":          "slides of the file: slide1",
		"pptx render none.pptx -o x.png":     "",
		"vsdx read FILE --ids page0/s1":      "pages of the file: page0",
		"vsdx read FILE --format svg":        "pages of the file: page0",
		"vsdx render FILE -o x.png":          "pages of the file: page0",
		"xlsx read FILE --view formulas":     "sheets of the file: sheet:Sheet1",
		"xlsx read FILE --sheet Budget:Cost": "sheets of the file: sheet:Sheet1",
		"xlsx read FILE --range A1:D4":       "sheets of the file: sheet:Sheet1",
		"xlsx read none.xlsx --limit 3":      "",
		"xlsx read FILE --kind names":        "without --kind, read lists the workbook's sheets, names and tables; --detail styles shows the formats of cells",
	} {
		args := strings.Fields(line)
		for i := range args {
			if args[i] == "FILE" {
				args[i] = files[args[0]]
			}
		}
		code, stdout, stderr := exec(args...)
		if _, e := errorObject(t, stderr); code != cli.ExitUsage || stdout != "" || e.Hint != want {
			t.Errorf("%s: exit %d, hint %q, want %q", line, code, e.Hint, want)
		}
	}
}

// TestHelpOnAField checks the hint of help on a field of a plan: which
// operations have it. A command is no near name for one.
func TestHelpOnAField(t *testing.T) {
	const run = ": run `documentdriver "
	for line, want := range map[string]string{
		"pptx help kind":     "kind is a field of object.add" + run + "pptx help <operation>`",
		"vsdx help line":     "line is a field of object.add, object.set" + run + "vsdx help <operation>`",
		"vsdx help fromGlue": "from_glue is a field of object.add, object.set" + run + "vsdx help <operation>`",
		"pptx help glue":     "from_glue is a field of object.add, object.set" + run + "pptx help <operation>`",
		"docx help kind":     "kind is a field of header.set, header.delete, footer.set and 1 more" + run + "docx help <operation>`",
		"xlsx help kind":     "run `documentdriver xlsx help`",
		"pptx help widths":   "run `documentdriver pptx help`",
		"docx help row":      "did you mean row.delete, row.format or row.insert? run `documentdriver docx help ops` for the list",
	} {
		_, _, stderr := exec(strings.Fields(line)...)
		if _, e := errorObject(t, stderr); e.Hint != want {
			t.Errorf("%s: hint %q, want %q", line, e.Hint, want)
		}
	}
}

// TestNearCommands checks the hint of a command there is none of.
func TestNearCommands(t *testing.T) {
	for line, want := range map[string]string{
		"view in.docx":        "did you mean read or render? run `documentdriver help`",
		"docx view in.docx":   "did you mean read? run `documentdriver docx help`",
		"pptx show in.pptx":   "did you mean read or render? run `documentdriver pptx help`",
		"vsdx help view":      "did you mean read or render? run `documentdriver vsdx help`",
		"docx export in.docx": "run `documentdriver docx help`",
		"xlsx render in.xlsx": "LibreOffice can convert the file to PDF, which shows it drawn",
	} {
		_, _, stderr := exec(strings.Fields(line)...)
		if _, e := errorObject(t, stderr); e.Hint != want {
			t.Errorf("%s: hint %q, want %q", line, e.Hint, want)
		}
	}
}

// TestCellParagraphHint checks the hint of an operation on a paragraph that
// names a cell of what an earlier one made: the alias of its paragraph.
func TestCellParagraphHint(t *testing.T) {
	files := fixtures(t)
	plan := filepath.Join(t.TempDir(), "plan.json")
	for at, want := range map[string]string{
		"$n/row:2/cell:3": "the paragraph of that cell is $n_r2c3",
		"$n/row:0/cell:1": "",
		"$n/row:1":        "",
	} {
		text := `{"change_mode":"direct","ops":[{"op":"paragraph.replace","at":"` + at + `","html":"<p>x</p>"}]}`
		if err := os.WriteFile(plan, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
		_, _, stderr := exec("docx", "apply", files["docx"], plan, "--dry-run")
		if _, e := errorObject(t, stderr); e.Path != "ops[0].at" || e.Hint != want {
			t.Errorf("%s: %s, hint %q, want %q", at, e.Path, e.Hint, want)
		}
	}
}

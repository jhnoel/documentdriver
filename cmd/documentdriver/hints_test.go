package main

import (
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

package sdkwords

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// python is the Python SDK's language.
var python = Lang{Name: pytext.Ident, DryRun: "apply_dry_run()", Set: "=", True: "True"}

// say returns what the Python SDK says for text in a command of a format.
func say(t *testing.T, format, command, text string) (string, error) {
	t.Helper()
	for _, f := range tables.Formats() {
		if f.Name != format {
			continue
		}
		var c *cli.Command
		if i := slices.IndexFunc(f.App.Commands, func(c *cli.Command) bool { return c.Name == command }); i >= 0 {
			c = f.App.Commands[i]
		}
		return words{python, f}.line(c, text)
	}
	t.Fatalf("no format %s", format)
	return "", nil
}

// TestWords turns command lines and flags into calls and options, and
// refuses what has no words.
func TestWords(t *testing.T) {
	for _, tt := range []struct{ format, command, text, want string }{
		{"docx", "read", "as documentdriver docx read shows", "as `read()` shows"},
		{"docx", "read", "documentdriver docx xml <file> <id> gives", "`xml(id)` gives"},
		{"docx", "", "`read --kind\nrevisions` lists", "`read(kind=\"revisions\")` lists"},
		{"docx", "", "`documentdriver docx help <op>` or read", "`docx.help(op)` or read"},
		{"xlsx", "read", "With --sheet Budget or --range: x", "With `sheet=\"Budget\"` or `range`: x"},
		{"xlsx", "create", "as apply --recalc", "as `apply(recalc=True)`"},
		{"vsdx", "read", "With --format svg, --units\nin.", "With `read_svg()`, `units=\"in\"`."},
	} {
		got, err := say(t, tt.format, tt.command, tt.text)
		if err != nil || got != tt.want {
			t.Errorf("%s %s: %q is %q, %v; want %q", tt.format, tt.command, tt.text, got, err, tt.want)
		}
	}
	for _, text := range []string{"--pretty", "--dry-run", "with -o it", "from stdin", "documentdriver docx fly", "--colour"} {
		if got, err := say(t, "docx", "read", text); err == nil {
			t.Errorf("%q is accepted as %q", text, got)
		}
	}
}

// TestNothingLeft holds every command's help in the SDK's words to
// saying nothing of the command line.
func TestNothingLeft(t *testing.T) {
	formats, err := Translate(python, tables.Formats())
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range formats {
		for _, c := range f.App.Commands {
			if !shown(c) {
				continue
			}
			if err := check(c.Help); err != nil {
				t.Errorf("%s %s: %v", f.Name, c.Name, err)
			}
		}
	}
}

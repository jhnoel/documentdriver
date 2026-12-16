package archtest

import (
	"go/ast"
	"go/token"
	"regexp"
	"strconv"
	"strings"
	"testing"
)

// spelledCommand matches a command line written out in a text: a format
// and one of its commands ("xlsx read"), or the program's name before
// anything a command line starts with.
var spelledCommand = regexp.MustCompile(`(^|[^\w/.-])((docx|pptx|xlsx|vsdx) (read|find|apply|create|diff|validate|xml|media|render|help|debug)\b|documentdriver (docx|pptx|xlsx|vsdx|read|find|apply|create|help)\b)`)

// spelledGrandfathered lists the files that still spell a command. It
// only shrinks: a file that no longer does fails the test.
var spelledGrandfathered = map[string]string{
	"internal/docx/ops/plan.go": "the docx operations are being changed on another branch; one hint to move to cli.Spell",
}

// spelledCommands returns the string literals of f that spell a command.
// Struct tags count: a field's doc text is printed by help <op>.
func spelledCommands(fset *token.FileSet, rel string, f *ast.File) []dupViolation {
	var out []dupViolation
	ast.Inspect(f, func(n ast.Node) bool {
		lit, ok := n.(*ast.BasicLit)
		if !ok || lit.Kind != token.STRING {
			return true
		}
		v, err := strconv.Unquote(lit.Value)
		if err != nil {
			return true
		}
		if m := spelledCommand.FindString(v); m != "" {
			out = append(out, dupViolation{rel, dupLine(fset, lit.Pos()), "spells the command " + strconv.Quote(strings.TrimSpace(m)) + ": build it with cli.Spell, so it names a command that exists"})
		}
		return true
	})
	return out
}

// TestCommandsSpelledOnce fails on a string in the shipped code that
// writes a command line out instead of building it with cli.Spell: a
// missed one prints a command that does not exist.
func TestCommandsSpelledOnce(t *testing.T) {
	scan := dupUnits(t)
	var violations []dupViolation
	for _, u := range scan.units {
		for i, f := range u.files {
			if rel := u.names[i]; strings.HasPrefix(rel, "internal/") || strings.HasPrefix(rel, "cmd/") {
				violations = append(violations, spelledCommands(scan.fset, rel, f)...)
			}
		}
	}
	dupCheckViolations(t, "commands through cli.Spell", violations, nil, spelledGrandfathered)
}

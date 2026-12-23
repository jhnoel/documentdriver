// Package tables gathers the facts the Python package is generated
// from, one Format per format of the program: its commands and flags
// (the format's cli.App), its operations as help prints them (the
// format's OpDocs) and its plan-wide settings. Both generators of
// tools/pysdkgen read them here and nowhere else.
package tables

import (
	"reflect"

	"github.com/jhnoel/documentdriver/internal/cli"
	docxcli "github.com/jhnoel/documentdriver/internal/docx/cli"
	docxops "github.com/jhnoel/documentdriver/internal/docx/ops"
	pptxcli "github.com/jhnoel/documentdriver/internal/pptx/cli"
	vsdxcli "github.com/jhnoel/documentdriver/internal/vsdx/cli"
	xlsxcli "github.com/jhnoel/documentdriver/internal/xlsx/cli"
)

// Format is one format of the program.
type Format struct {
	// Name is the format's name on the command line ("docx").
	Name string
	// App holds the commands, their flags and the help topics.
	App *cli.App
	// Ops are the operations `help ops` lists, with their fields.
	Ops []cli.OpDoc
	// Settings are the plan's top-level fields besides ops, base and
	// contract (docs/contract.md, section 3), in the order a plan
	// builder takes them.
	Settings []cli.FieldDoc
}

// Formats returns the four formats, sorted by name.
func Formats() []Format {
	return []Format{
		{Name: "docx", App: docxcli.App(""), Ops: docxcli.OpDocs(), Settings: docxSettings()},
		{Name: "pptx", App: pptxcli.App(""), Ops: pptxcli.OpDocs(), Settings: unitsSetting("emu")},
		{Name: "vsdx", App: vsdxcli.App(""), Ops: vsdxcli.OpDocs(), Settings: unitsSetting("in")},
		{Name: "xlsx", App: xlsxcli.App(""), Ops: xlsxcli.OpDocs()},
	}
}

// docxSettings returns the settings of a docx plan. No table of the
// program lists a plan's settings (each format's ParsePlan names them
// in code), so they are written here and TestSettings holds them to
// what each format's ParsePlan takes and refuses.
func docxSettings() []cli.FieldDoc {
	styles := cli.FieldDoc{Name: "styles", Type: "list of object",
		Doc: "New Word styles a direct plan defines before its operations."}
	for _, f := range cli.FieldDocs(reflect.TypeFor[docxops.StyleDefinition](), nil) {
		f.Name = "styles[]." + f.Name
		styles.Fields = append(styles.Fields, f)
	}
	return []cli.FieldDoc{
		{Name: "change_mode", Type: "string", Required: true, Enum: []string{"track", "direct"},
			Doc: "track records revisions; direct changes the document without them."},
		{Name: "author", Type: "string",
			Doc: "The name on tracked changes and comments; not empty. Needed when change_mode is track or the plan has a comment operation."},
		{Name: "redline", Type: "string", Default: "auto", Enum: []string{"auto", "exact"},
			Doc: "How text.replace, text.revise, paragraph.replace, header.set and footer.set mark a tracked replacement: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. An operation's own redline overrides it. No effect in direct mode."},
		styles,
	}
}

// unitsSetting returns the units setting of a pptx or vsdx plan: pt,
// the default, or other.
func unitsSetting(other string) []cli.FieldDoc {
	return []cli.FieldDoc{{Name: "units", Type: "string", Default: "pt", Enum: []string{"pt", other},
		Doc: "The unit of lengths in the plan and in its result."}}
}

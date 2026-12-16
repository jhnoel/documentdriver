package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// contractRun parses a plan of one operation in change mode mode through
// the contract's entry point (ops.ParsePlan) and writes it into the
// document at path. It returns the committed result, or the first error
// as "code path" and its message.
func contractRun(t *testing.T, path, mode, op string) (r *Result, refused, message string) {
	t.Helper()
	p, errs := ops.ParsePlan([]byte(`{"author":"Ann","change_mode":"` + mode + `","ops":[` + op + `]}`))
	if errs != nil {
		return nil, errs[0].Code + " " + errs[0].Path, errs[0].Message
	}
	p.Base = ops.SourceHash(cli.Hash(mustRead(t, path)))
	opt := Options{View: viewOpt, gate: lazyIsEager, crossCheck: true}
	r, err := Run(path, p, opt)
	if err != nil {
		t.Fatalf("%s: %v", op, err)
	}
	if r.Outcome == Rejected {
		return nil, r.Diagnostic.Code + " " + r.Diagnostic.Path, r.Diagnostic.Message
	}
	opt.Commit, opt.Now = r.PreviewKey, "2026-01-01T00:00:00Z"
	if r, err = Run(path, p, opt); err != nil {
		t.Fatalf("%s: %v", op, err)
	}
	if r.Outcome == Rejected {
		t.Fatalf("%s: refused only when written: %+v", op, r.Diagnostic)
	}
	return r, "", ""
}

// ruleBody holds what the rule examples address: paragraph 0000000A and
// a table of one row and one cell.
const ruleBody = `<w:p w14:paraId="0000000A"><w:r><w:t>x</w:t></w:r></w:p>` +
	`<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="0000000B"/></w:tc></w:tr></w:tbl>`

// TestStoredRuleExamples: the example of each rule that only the target
// can judge (Rule.Stored) is refused when the operation runs, with the
// rule's code, path and message, in both change modes.
func TestStoredRuleExamples(t *testing.T) {
	n := 0
	for _, d := range ops.Ops {
		for i, r := range d.Rules {
			if !r.Stored {
				continue
			}
			n++
			p, errs := ops.ParsePlan([]byte(`{"change_mode":"direct","ops":[` + r.Example + `]}`))
			if errs != nil {
				t.Errorf("%s rule %d: %v", d.Name, i, errs)
				continue
			}
			msg, path := r.Msg, r.Path
			if r.Explain != nil {
				msg, path = r.Explain(p.Ops[0].Spec)
			}
			for _, mode := range []string{"direct", "track"} {
				_, refused, got := contractRun(t, writeDocx(t, ruleBody), mode, r.Example)
				if refused != "invalid_operation "+cli.Join("ops[0]", path) || got != msg {
					t.Errorf("%s rule %d, %s: %q %q, want invalid_operation at %s: %s", d.Name, i, mode, refused, got, path, msg)
				}
			}
		}
	}
	if n == 0 {
		t.Error("no stored rules")
	}
}

// storedCase is an operation over a body with the attributes the document
// must then hold, or the refusal ("code path").
type storedCase struct {
	name, body, op, refused string
	has                     string
	noop                    bool
}

// checkStored runs each case in both change modes.
func checkStored(t *testing.T, cases []storedCase) {
	t.Helper()
	for _, c := range cases {
		for _, mode := range []string{"direct", "track"} {
			path := writeDocx(t, c.body)
			before := mainXML(t, path)
			r, refused, msg := contractRun(t, path, mode, c.op)
			after := mainXML(t, path)
			switch {
			case refused != c.refused:
				t.Errorf("%s, %s: refused %q (%s), want %q", c.name, mode, refused, msg, c.refused)
			case c.refused != "" || c.noop:
				if before != after {
					t.Errorf("%s, %s: the document changed:\n%s", c.name, mode, after)
				}
				if r != nil && len(r.Parts) > 0 {
					t.Errorf("%s, %s: wrote %v, want nothing", c.name, mode, r.Parts)
				}
			case !strings.Contains(after, c.has):
				t.Errorf("%s, %s: no %s in\n%s", c.name, mode, c.has, after)
			}
		}
	}
}

// indented is a paragraph holding w:ind with attrs.
func indented(attrs string) string {
	return `<w:p w14:paraId="0000000A"><w:pPr><w:ind ` + attrs + `/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
}

// TestIndentBound: an indent is at most 1584 points either way, as
// spacing and margins are; a longer one the paragraph already holds is
// kept when sent back (contract section 3, docx lengths; rulings B64,
// R4).
func TestIndentBound(t *testing.T) {
	plain := `<w:p w14:paraId="0000000A"><w:r><w:t>x</w:t></w:r></w:p>`
	set := func(field, v string) string {
		return `{"op":"paragraph.format","at":"0000000A","` + field + `":` + v + `}`
	}
	checkStored(t, []storedCase{
		{name: "left at the bound", body: plain, op: set("indent_left", "1584"), has: `w:left="31680"`},
		{name: "right at the lower bound", body: plain, op: set("indent_right", "-1584"), has: `w:right="-31680"`},
		{name: "hanging at the bound", body: plain, op: set("first_line_indent", "-1584"), has: `w:hanging="31680"`},
		{name: "left over", body: plain, op: set("indent_left", "1584.1"), refused: "invalid_operation ops[0].indent_left"},
		{name: "left under", body: plain, op: set("indent_left", "-1584.1"), refused: "invalid_operation ops[0].indent_left"},
		{name: "right over", body: plain, op: set("indent_right", "1584.1"), refused: "invalid_operation ops[0].indent_right"},
		{name: "first line over", body: plain, op: set("first_line_indent", "1584.1"), refused: "invalid_operation ops[0].first_line_indent"},
		{name: "first line under", body: plain, op: set("first_line_indent", "-1584.1"), refused: "invalid_operation ops[0].first_line_indent"},
		{name: "far over", body: plain, op: set("indent_left", "1e300"), refused: "invalid_operation ops[0].indent_left"},
		{name: "far under", body: plain, op: set("first_line_indent", "-1e300"), refused: "invalid_operation ops[0].first_line_indent"},
		{name: "stored left sent back", body: indented(`w:left="40000"`), op: set("indent_left", "2000"), noop: true},
		{name: "stored left changed", body: indented(`w:left="40000"`), op: set("indent_left", "2001"), refused: "invalid_operation ops[0].indent_left"},
		{name: "stored hanging sent back", body: indented(`w:hanging="40000"`), op: set("first_line_indent", "-2000"), noop: true},
		{name: "stored hanging as a first line", body: indented(`w:hanging="40000"`), op: set("first_line_indent", "2000"), refused: "invalid_operation ops[0].first_line_indent"},
		{name: "not a number", body: plain, op: set("indent_left", `"NaN"`), refused: "invalid_plan ops[0].indent_left"},
		{name: "a new list level over", body: plain, op: `{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","indent_left":1584.1}]}`,
			refused: "invalid_operation ops[0].levels[0].indent_left"},
		{name: "a new list level at the bound", body: plain, op: `{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","indent_left":1584}]}`,
			has: `<w:numPr>`},
	})
	// read shows the stored value, so what is sent back is what it showed.
	if m := readMarkup(t, writeDocx(t, indented(`w:left="40000"`))); !strings.Contains(m, "margin-left:2000pt") {
		t.Errorf("read does not show the stored indent: %s", m)
	}
}

// TestStoredValues: a line spacing is at most 1584 points or 132 lines,
// and more than no line; a table, row or cell length at most 1584 points.
// A value past the bound the document already holds is kept when sent
// back (contract section 3, docx lengths; rulings B81, R4).
func TestStoredValues(t *testing.T) {
	para := func(spacing string) string {
		return `<w:p w14:paraId="0000000A"><w:pPr><w:spacing ` + spacing + `/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
	}
	line := func(mode, v string) string {
		return `{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"` + mode + `","value":` + v + `}}`
	}
	plain, single := `<w:p w14:paraId="0000000A"><w:r><w:t>x</w:t></w:r></w:p>`, "invalid_operation ops[0].line_spacing.value"
	table := func(tblPr, grid, trPr, tcPr string) string {
		return `<w:tbl><w:tblPr>` + tblPr + `</w:tblPr><w:tblGrid><w:gridCol w:w="` + grid + `"/></w:tblGrid><w:tr><w:trPr>` + trPr +
			`</w:trPr><w:tc><w:tcPr>` + tcPr + `</w:tcPr><w:p w14:paraId="0000000B"/></w:tc></w:tr></w:tbl>`
	}
	big := table(`<w:tblW w:w="40000" w:type="dxa"/>`, "40000", `<w:trHeight w:val="40000"/>`, `<w:tcW w:w="40000" w:type="dxa"/><w:tcMar><w:top w:w="40000" w:type="dxa"/></w:tcMar>`)
	small := table(`<w:tblW w:w="5000" w:type="dxa"/>`, "5000", "", "")
	op := func(name, at, format string) string {
		return `{"op":"` + name + `","at":"` + at + `","format":{` + format + `}}`
	}
	width := func(v string) string { return `"width":{"unit":"points","value":` + v + `}` }
	checkStored(t, []storedCase{
		{name: "0 lines", body: plain, op: line("multiple", "0"), refused: single},
		{name: "a multiple no 240th holds", body: plain, op: line("multiple", "0.001"), refused: single},
		{name: "132.1 lines", body: plain, op: line("multiple", "132.1"), refused: single},
		{name: "1e16 lines", body: plain, op: line("multiple", "1e16"), refused: single},
		{name: "1e300 lines", body: plain, op: line("multiple", "1e300"), refused: single},
		{name: "132 lines", body: plain, op: line("multiple", "132"), has: `w:line="31680" w:lineRule="auto"`},
		{name: "1.15 lines", body: plain, op: line("multiple", "1.15"), has: `w:line="276" w:lineRule="auto"`},
		{name: "exact at the bound", body: plain, op: line("exact", "1584"), has: `w:line="31680" w:lineRule="exact"`},
		{name: "exact past it", body: plain, op: line("exact", "1584.05"), refused: single},
		{name: "at_least past it", body: plain, op: line("at_least", "1584.05"), refused: single},
		{name: "the multiple read shows", body: para(`w:line="320"`), op: line("multiple", "1.3333333333333333"), noop: true},
		{name: "the same with its rule", body: para(`w:line="320" w:lineRule="auto"`), op: line("multiple", "1.3333333333333333"), noop: true},
		{name: "a stored multiple past the bound", body: para(`w:line="36000"`), op: line("multiple", "150"), noop: true},
		{name: "another one", body: para(`w:line="36000"`), op: line("multiple", "151"), refused: single},
		{name: "a stored zero", body: para(`w:line="0"`), op: line("multiple", "0"), noop: true},
		{name: "a stored height past the bound", body: para(`w:line="40000" w:lineRule="exact"`), op: line("exact", "2000"), noop: true},
		{name: "the same height under another rule", body: para(`w:line="40000" w:lineRule="exact"`), op: line("at_least", "2000"), refused: single},
		{name: "a multiple over an exact height", body: para(`w:line="280" w:lineRule="exact"`), op: line("multiple", "2"), has: `w:line="480" w:lineRule="auto"`},

		{name: "table width at the bound", body: small, op: op("table.format", "table:1", width("1584")), has: `<w:tblW w:w="31680" w:type="dxa"/>`},
		{name: "table width past it", body: small, op: op("table.format", "table:1", width("1584.05")), refused: "invalid_operation ops[0].format.width.value"},
		{name: "stored table width", body: big, op: op("table.format", "table:1", width("2000")), noop: true},
		{name: "another table width", body: big, op: op("table.format", "table:1", width("2001")), refused: "invalid_operation ops[0].format.width.value"},
		{name: "stored column widths", body: big, op: op("table.format", "table:1", `"column_widths":[2000]`), noop: true},
		{name: "another column width", body: big, op: op("table.format", "table:1", `"column_widths":[2001]`), refused: "invalid_operation ops[0].format.column_widths[0]"},
		{name: "cell spacing past it", body: small, op: op("table.format", "table:1", `"cell_spacing":1584.05`), refused: "invalid_operation ops[0].format.cell_spacing"},
		{name: "stored row height", body: big, op: op("row.format", "table:1/row:1", `"height":2000`), noop: true},
		{name: "another row height", body: big, op: op("row.format", "table:1/row:1", `"height":2001`), refused: "invalid_operation ops[0].format.height"},
		{name: "stored cell width", body: big, op: op("cell.format", "table:1/row:1/cell:1", width("2000")), noop: true},
		{name: "stored cell padding", body: big, op: op("cell.format", "table:1/row:1/cell:1", `"padding":{"top":2000}`), noop: true},
		{name: "another cell padding", body: big, op: op("cell.format", "table:1/row:1/cell:1", `"padding":{"top":2001}`), refused: "invalid_operation ops[0].format.padding.top"},

		{name: "an occurrence past the last match", body: plain, op: `{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":4294967296}`,
			refused: "not_found ops[0].occurrence"},
	})
}

// TestListStartsAtZero: list.set start 0 is written as 0, for a list of
// the template's levels and for a level of its own; left out, the level
// starts at 1 (contract section 3: "start is 0 to 2147483647").
func TestListStartsAtZero(t *testing.T) {
	for _, c := range []struct{ fields, want string }{
		{`"start":0`, `<w:lvl w:ilvl="0"><w:start w:val="0"/>`},
		{`"levels":[{"format":"decimal","label":"%1.","start":0}]`, `<w:lvl w:ilvl="0"><w:start w:val="0"/>`},
		{`"levels":[{"format":"decimal","label":"%1."}]`, `<w:lvl w:ilvl="0"><w:start w:val="1"/>`},
		{`"start":0`, `<w:lvl w:ilvl="1"><w:start w:val="1"/>`},
	} {
		path := writeDocx(t, ruleBody)
		if _, refused, msg := contractRun(t, path, "direct", `{"op":"list.set","at":["0000000A"],`+c.fields+`}`); refused != "" {
			t.Errorf("%s: %s: %s", c.fields, refused, msg)
			continue
		}
		if got := string(zipEntries(t, mustRead(t, path))["word/numbering.xml"]); !strings.Contains(got, c.want) {
			t.Errorf("%s: no %s in %s", c.fields, c.want, got)
		}
	}
}

// TestContractVerdictsOfTheDocument holds the plans of ops'
// TestContractVerdicts that only the document can judge: an indent or a
// line spacing past its range, which no paragraph here holds (contract
// section 3, docx values; rulings B64, B81).
func TestContractVerdictsOfTheDocument(t *testing.T) {
	const body = `<w:p w14:paraId="0000000A"><w:r><w:t>x</w:t></w:r></w:p>`
	row := func(name, fields, at string) storedCase {
		return storedCase{name: name, body: body, op: `{"op":"paragraph.format","at":"0000000A",` + fields + `}`, refused: "invalid_operation ops[0]." + at}
	}
	checkStored(t, []storedCase{
		row("serde/116", `"indent_left":100000.05`, "indent_left"),
		row("serde/117", `"indent_left":-100001`, "indent_left"),
		row("valid/48", `"indent_left":100000,"indent_right":-100000,"first_line_indent":0.05`, "indent_left"),
		row("valid/45", `"line_spacing":{"mode":"multiple","value":1e+16}`, "line_spacing.value"),
		row("valid/47", `"line_spacing":{"mode":"multiple","value":123456789012345.6}`, "line_spacing.value"),
	})
}

// TestUnheldParagraphID: an address of the right form that no paragraph
// holds is not_found at its field, whatever its range (contract section
// 6: "A well-formed address that names nothing in the document is
// not_found at that same field").
func TestUnheldParagraphID(t *testing.T) {
	for _, id := range []string{"00000000", "80000000", "87654321", "0000000C"} {
		_, refused, _ := contractRun(t, writeDocx(t, ruleBody), "direct", `{"op":"paragraph.format","at":"`+id+`","alignment":"center"}`)
		if refused != "not_found ops[0].at" {
			t.Errorf("%s: %q, want not_found ops[0].at", id, refused)
		}
	}
}

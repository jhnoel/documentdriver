package apply

import (
	"bytes"
	"errors"
	"maps"
	"net/url"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Cell hyperlinks: read shows them in hyperlinks, range.set_hyperlink
// and range.delete_hyperlink write them, and the write takes back what
// read shows.

// hlBook is the hyperlink workbook. Budget holds a URL link on A1
// (rIdL1), an internal link on B2:B3 with a tooltip, a mailto link on
// A5 (rIdL2), and two links on C7 and D7 sharing rIdL3; Other is a
// second sheet; Rate a defined name.
func hlBook() xlsxtest.Book {
	return xlsxtest.Book{
		DefinedNames: `<definedName name="Rate">0.2</definedName>`,
		Sheets: []xlsxtest.Sheet{
			{Name: "Budget", Dimension: "A1:D7",
				Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>Docs</t></is></c></row>` +
					`<row r="2"><c r="B2"><v>1</v></c></row><row r="7"><c r="C7"><v>7</v></c></row>`,
				Tail: `<hyperlinks><hyperlink display="Docs" ref="A1" r:id="rIdL1"/><hyperlink ref="B2:B3" location="Other!A1" tooltip="Go &amp; see"/>` +
					`<hyperlink ref="A5" r:id="rIdL2"/><hyperlink ref="C7" r:id="rIdL3"/><hyperlink ref="D7" r:id="rIdL3"/></hyperlinks>`,
				Rels: []string{
					`<Relationship Id="rIdL1" Type="` + ctypes.RelHyperlink + `" Target="https://example.com/a?x=1&amp;y=2" TargetMode="External"/>`,
					`<Relationship Id="rIdL2" Type="` + ctypes.RelHyperlink + `" Target="mailto:ada@example.com" TargetMode="External"/>`,
					`<Relationship Id="rIdL3" Type="` + ctypes.RelHyperlink + `" Target="http://example.org/" TargetMode="External"/>`,
				}},
			{Name: "Other", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>5</v></c></row>`},
		}}
}

// hlWrite writes hlBook (or b) and returns its path and bytes.
func hlWrite(t *testing.T, b xlsxtest.Book) (string, []byte) {
	t.Helper()
	p, err := b.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(p) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	return p, data
}

// linksOf is read --range rng's hyperlinks, as JSON.
func linksOf(t *testing.T, data []byte, rng string) string {
	t.Helper()
	c, err := read.Cells(data, read.CellsRequest{Range: rng}, read.Options{})
	if err != nil {
		return "error: " + err.Error()
	}
	b, err := cli.Marshal(c.Hyperlinks)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// partOf is the text of part name (no leading slash) of data, "" when
// it has none.
func partOf(t *testing.T, data []byte, name string) string {
	t.Helper()
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	return string(parts[name])
}

const hlRels = "xl/worksheets/_rels/sheet1.xml.rels"

// TestHyperlinksRead: read lists every hyperlink that intersects the
// range, unclipped, in document order, with the URL of its
// relationship.
func TestHyperlinksRead(t *testing.T) {
	_, data := hlWrite(t, hlBook())
	for rng, want := range map[string]string{
		"Budget!A1:D7": `[{"at":"Budget!A1","url":"https://example.com/a?x=1&y=2","display":"Docs"},{"at":"Budget!B2:B3","location":"Other!A1","tooltip":"Go & see"},` +
			`{"at":"Budget!A5","url":"mailto:ada@example.com"},{"at":"Budget!C7","url":"http://example.org/"},{"at":"Budget!D7","url":"http://example.org/"}]`,
		"Budget!B3":    `[{"at":"Budget!B2:B3","location":"Other!A1","tooltip":"Go & see"}]`,
		"Budget!E1:F9": `[]`,
		"Other!A1":     `[]`,
	} {
		if got := linksOf(t, data, rng); got != want {
			t.Errorf("%s:\n got %s\nwant %s", rng, got, want)
		}
	}
}

// TestHyperlinksReadDefects: a link whose relationship is missing or
// not external, or whose range does not parse, is left out with a
// note; the others are read.
func TestHyperlinksReadDefects(t *testing.T) {
	b := hlBook()
	b.Sheets[0].Tail = `<hyperlinks><hyperlink ref="A1" r:id="rIdNone"/><hyperlink ref="A2" r:id="rIdInt"/><hyperlink ref="bad" location="Other!A1"/>` +
		`<hyperlink ref="A3" location="Other!A1"/></hyperlinks>`
	b.Sheets[0].Rels = []string{`<Relationship Id="rIdInt" Type="` + ctypes.RelHyperlink + `" Target="../x.xml"/>`}
	_, data := hlWrite(t, b)
	c, err := read.Cells(data, read.CellsRequest{Range: "Budget!A1:D7"}, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	got, _ := cli.Marshal(c.Hyperlinks)
	if string(got) != `[{"at":"Budget!A3","location":"Other!A1"}]` {
		t.Errorf("hyperlinks %s", got)
	}
	notes := 0
	for _, n := range c.Notes {
		if strings.Contains(n.Reason, "hyperlink") {
			notes++
		}
	}
	if notes != 3 {
		t.Errorf("notes %+v, want 3 hyperlink notes", c.Notes)
	}
}

type hlCase struct {
	name string
	plan *ops.Plan
	// links is read --range Budget!A1:H20's hyperlinks after the plan.
	links string
	// rels are substrings the sheet's relationships part must hold,
	// and norels those it must not; relsSame says the part is unchanged.
	rels, norels []string
	relsSame     bool
}

// hlCases are the writing cases of TestHyperlinksWrite.
func hlCases() []hlCase {
	const (
		a1  = `{"at":"Budget!A1","url":"https://example.com/a?x=1&y=2","display":"Docs"}`
		b2  = `{"at":"Budget!B2:B3","location":"Other!A1","tooltip":"Go & see"}`
		a5  = `{"at":"Budget!A5","url":"mailto:ada@example.com"}`
		c7  = `{"at":"Budget!C7","url":"http://example.org/"}`
		d7  = `{"at":"Budget!D7","url":"http://example.org/"}`
		all = a1 + "," + b2 + "," + a5 + "," + c7 + "," + d7
	)
	return []hlCase{
		{name: "new url link", plan: ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F1"), URL: ops.Ptr("https://example.com/new"), Tooltip: ops.Ptr("New <one>")}),
			links: "[" + all + `,{"at":"Budget!F1","url":"https://example.com/new","tooltip":"New <one>"}]`,
			rels:  []string{`Id="rId1" Type="` + ctypes.RelHyperlink + `" Target="https://example.com/new" TargetMode="External"`, `rIdL1`}},
		{name: "new internal link on an area", plan: ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F2:G3"), Location: ops.Ptr("'Other'!$A$1"), Display: ops.Ptr("Other")}),
			links: "[" + all + `,{"at":"Budget!F2:G3","location":"'Other'!$A$1","display":"Other"}]`, relsSame: true},
		{name: "link to a defined name", plan: ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F4"), Location: ops.Ptr("rate")}),
			links: "[" + all + `,{"at":"Budget!F4","location":"rate"}]`, relsSame: true},
		{name: "new url replaces the old one", plan: ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!A1"), URL: ops.Ptr("https://example.com/b")}),
			links:  `[{"at":"Budget!A1","url":"https://example.com/b"},` + b2 + "," + a5 + "," + c7 + "," + d7 + "]",
			rels:   []string{`Target="https://example.com/b"`, `rIdL2`, `rIdL3`},
			norels: []string{`rIdL1`}},
		{name: "same url, new display keeps the relationship", plan: ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!A1"), URL: ops.Ptr("https://example.com/a?x=1&y=2"), Display: ops.Ptr("Read me")}),
			links:    `[{"at":"Budget!A1","url":"https://example.com/a?x=1&y=2","display":"Read me"},` + b2 + "," + a5 + "," + c7 + "," + d7 + "]",
			relsSame: true},
		{name: "url over an internal link", plan: ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!B2:B3"), URL: ops.Ptr("HTTPS://example.com/c")}),
			links: "[" + a1 + `,{"at":"Budget!B2:B3","url":"HTTPS://example.com/c"},` + a5 + "," + c7 + "," + d7 + "]",
			rels:  []string{`Target="HTTPS://example.com/c"`}},
		{name: "an area replaces the links inside it", plan: ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!A1:B5"), Location: ops.Ptr("Budget!H20")}),
			links:  `[{"at":"Budget!A1:B5","location":"Budget!H20"},` + c7 + "," + d7 + "]",
			norels: []string{`rIdL1`, `rIdL2`}, rels: []string{`rIdL3`}},
		{name: "delete one", plan: ops.NewPlan(&ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!A1")}),
			links: "[" + b2 + "," + a5 + "," + c7 + "," + d7 + "]", norels: []string{`rIdL1`}, rels: []string{`rIdL2`}},
		{name: "delete a link whose relationship another uses", plan: ops.NewPlan(&ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!C7")}),
			links: "[" + a1 + "," + b2 + "," + a5 + "," + d7 + "]", relsSame: true},
		{name: "delete both users of a relationship", plan: ops.NewPlan(&ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!C7:D7")}),
			links: "[" + a1 + "," + b2 + "," + a5 + "]", norels: []string{`rIdL3`}},
		{name: "delete all", plan: ops.NewPlan(&ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!A1:H20")}),
			links: `[]`, norels: []string{`rIdL1`, `rIdL2`, `rIdL3`}},
		{name: "row.insert moves a link the plan wrote", plan: ops.NewPlan(
			&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F1"), URL: ops.Ptr("https://example.com/f")},
			&ops.RowInsert{At: ops.AtRows("Budget!1:1"), Position: ops.Before}),
			links: `[{"at":"Budget!A2","url":"https://example.com/a?x=1&y=2","display":"Docs"},{"at":"Budget!B3:B4","location":"Other!A1","tooltip":"Go & see"},` +
				`{"at":"Budget!A6","url":"mailto:ada@example.com"},{"at":"Budget!C8","url":"http://example.org/"},{"at":"Budget!D8","url":"http://example.org/"},` +
				`{"at":"Budget!F2","url":"https://example.com/f"}]`,
			rels: []string{`Target="https://example.com/f"`}},
		{name: "column.delete then a link in the shifted place", plan: ops.NewPlan(
			&ops.ColumnDelete{At: ops.AtCols("Budget!A:A")},
			&ops.RangeSetHyperlink{At: ops.AtRange("Budget!A2:A3"), Location: ops.Ptr("Other!A1")}),
			links:    `[{"at":"Budget!A2:A3","location":"Other!A1"},{"at":"Budget!B7","url":"http://example.org/"},{"at":"Budget!C7","url":"http://example.org/"}]`,
			relsSame: true},
	}
}

// TestHyperlinksWrite: each writing case through Run with the real gate:
// read after write, the relationships part, untouched parts byte for
// byte, atomicity under injected save faults, determinism.
func TestHyperlinksWrite(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range hlCases() {
			t.Run(c.name, func(t *testing.T) {
				in, before := hlWrite(t, hlBook())
				out := filepath.Join(t.TempDir(), "out.xlsx")
				res, err := Run(in, c.plan, Options{Out: out})
				if err != nil {
					t.Fatal(err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				if got := linksOf(t, written, "Budget!A1:H20"); got != c.links {
					t.Errorf("hyperlinks:\n got %s\nwant %s", got, c.links)
				}
				rels := partOf(t, written, hlRels)
				for _, s := range c.rels {
					if !strings.Contains(rels, s) {
						t.Errorf("relationships lack %s:\n%s", s, rels)
					}
				}
				for _, s := range c.norels {
					if strings.Contains(rels, s) {
						t.Errorf("relationships keep %s:\n%s", s, rels)
					}
				}
				if same := rels == partOf(t, before, hlRels); same != c.relsSame {
					t.Errorf("relationships unchanged %v, want %v", same, c.relsSame)
				}
				checkUntouched(t, before, written, res.Parts)
				checkUnitsRoundTrip(t, written, res)
				for _, h := range res.Hazards {
					if h.Kind == "stale-values" && !strings.Contains(c.name, "row.insert") && !strings.Contains(c.name, "column.delete") {
						t.Errorf("a hyperlink write reported stale-values")
					}
				}
				again := filepath.Join(t.TempDir(), "again.xlsx")
				if _, err := Run(in, c.plan, Options{Out: again}); err != nil {
					t.Fatal(err)
				}
				if b, _ := os.ReadFile(again); !bytes.Equal(b, written) { //nolint:gosec // test output
					t.Error("a second run wrote different bytes")
				}
				checkAtomic(t, in, before, c.plan)
			})
		}
	})
}

// TestHyperlinksIdentity: every link read shows, sent back as
// range.set_hyperlink, and a delete over cells without links, write
// nothing.
func TestHyperlinksIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, hlBook())
		c, err := read.Cells(before, read.CellsRequest{Range: "Budget!A1:H20"}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		var specs []ops.Spec
		for _, h := range c.Hyperlinks {
			specs = append(specs, sendBack(h))
		}
		specs = append(specs, &ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!E1:H6")}, &ops.RangeDeleteHyperlink{At: ops.AtRange("Other!A1:C3")},
			// A link set and deleted in one plan leaves nothing.
			&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F1"), URL: ops.Ptr("https://example.com/tmp")},
			&ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!F1")})
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, ops.NewPlan(specs...), Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		if res.Saved != "" || len(res.Parts) != 0 || len(res.Changed) != 0 {
			t.Errorf("identity write: saved %q parts %v changed %s", res.Saved, res.Parts, res.Changed)
		}
		if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
			t.Error("an identity write wrote a file")
		}
	})
}

// TestHyperlinksRelNamedElsewhere: a removed link's relationship that
// another element of the sheet names (here a legacyDrawingHF holding
// the same id) stays.
func TestHyperlinksRelNamedElsewhere(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := hlBook()
		b.Sheets[0].End = `<legacyDrawingHF r:id="rIdL1"/>`
		in, before := hlWrite(t, b)
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(&ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!A1:A5")}), Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		rels := partOf(t, written, hlRels)
		if !strings.Contains(rels, `"rIdL1"`) || strings.Contains(rels, `"rIdL2"`) || rels == partOf(t, before, hlRels) {
			t.Errorf("relationships:\n%s", rels)
		}
	})
}

// TestHyperlinksDanglingLocation: a link the input stores to a sheet
// it does not have takes a new tooltip (its location is kept as it
// is), while a new link to that sheet is refused (contract section 10).
func TestHyperlinksDanglingLocation(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := hlBook()
		b.Sheets[0].Tail = `<hyperlinks><hyperlink ref="A1" location="Gone!A1"/></hyperlinks>`
		b.Sheets[0].Rels = nil
		in, _ := hlWrite(t, b)
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!A1"), Location: ops.Ptr("Gone!A1"), Tooltip: ops.Ptr("old")}), Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if got := linksOf(t, written, "Budget!A1"); got != `[{"at":"Budget!A1","location":"Gone!A1","tooltip":"old"}]` {
			t.Errorf("hyperlinks %s", got)
		}
		_, err = Run(in, ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!A2"), Location: ops.Ptr("Gone!A1")}), Options{DryRun: true})
		if code, path := errCodePath(err); code != cli.CodeNotFound || path != "ops[0].location" {
			t.Errorf("a new dangling link: %v", err)
		}
	})
}

// sendBack is the range.set_hyperlink that writes h as read shows it.
func sendBack(h read.HyperlinkEntry) *ops.RangeSetHyperlink {
	o := &ops.RangeSetHyperlink{At: ops.AtRange(h.At)}
	for _, f := range []struct {
		v string
		p **string
	}{{h.URL, &o.URL}, {h.Location, &o.Location}, {h.Display, &o.Display}, {h.Tooltip, &o.Tooltip}} {
		if f.v != "" {
			*f.p = ops.Ptr(f.v)
		}
	}
	return o
}

// TestHyperlinksRefused: what the ops refuse, with the code and path.
func TestHyperlinksRefused(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, hlBook())
		strict := hlBook()
		strict.Strict = true
		strict.Sheets[0].Tail, strict.Sheets[0].Rels = "", nil
		strictIn, _ := hlWrite(t, strict)
		for _, c := range []struct {
			name, in, plan, code, path string
		}{
			{"javascript", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!A1","url":"javascript:alert(1)"}]}`, cli.CodeInvalidOperation, "ops[0].url"},
			{"file", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!A1","url":"file:///etc/passwd"}]}`, cli.CodeInvalidOperation, "ops[0].url"},
			{"data", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!A1","url":"data:text/html,x"}]}`, cli.CodeInvalidOperation, "ops[0].url"},
			{"relative", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!A1","url":"Book2.xlsx"}]}`, cli.CodeInvalidOperation, "ops[0].url"},
			{"no host", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!A1","url":"https:/x"}]}`, cli.CodeInvalidOperation, "ops[0].url"},
			{"neither", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!A1","display":"x"}]}`, cli.CodeInvalidOperation, "ops[0]"},
			{"whole column", in, `{"ops":[{"op":"range.delete_hyperlink","at":"Budget!A:A"}]}`, cli.CodeInvalidOperation, "ops[0].at"},
			{"cuts a link", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!B3","location":"Other!A1"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"delete cuts a link", in, `{"ops":[{"op":"range.delete_hyperlink","at":"Budget!B1:B2"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"missing sheet", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!F1","location":"Gone!A1"}]}`, cli.CodeNotFound, "ops[0].location"},
			{"missing name", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!F1","location":"Nope"}]}`, cli.CodeNotFound, "ops[0].location"},
			{"bad reference", in, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!F1","location":"Other!ZZZZ"}]}`, cli.CodeInvalidOperation, "ops[0].location"},
			{"no such sheet at", in, `{"ops":[{"op":"range.set_hyperlink","at":"Gone!F1","url":"https://example.com/"}]}`, cli.CodeNotFound, "ops[0].at"},
			{"strict url", strictIn, `{"ops":[{"op":"range.set_hyperlink","at":"Budget!F1","url":"https://example.com/"}]}`, cli.CodeOperationFailed, "ops[0].url"},
		} {
			t.Run(c.name, func(t *testing.T) {
				p, errs := ops.ParsePlan([]byte(c.plan))
				var err error
				if len(errs) > 0 {
					err = errs
				} else {
					_, err = Run(c.in, p, Options{DryRun: true})
				}
				code, path := errCodePath(err)
				if code != c.code || path != c.path {
					t.Errorf("got %s at %s (%v), want %s at %s", code, path, err, c.code, c.path)
				}
			})
		}
		// A location link on a Strict workbook needs no relationship.
		p := ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F1"), Location: ops.Ptr("Other!A1")})
		if _, err := Run(strictIn, p, Options{DryRun: true}); err != nil {
			t.Errorf("strict location: %v", err)
		}
	})
}

// errCodePath is the first contract error's code and path in err.
func errCodePath(err error) (string, string) {
	var es cli.Errors
	if errors.As(err, &es) && len(es) > 0 {
		return es[0].Code, es[0].Path
	}
	var e *cli.Error
	if errors.As(err, &e) {
		return e.Code, e.Path
	}
	return "", ""
}

// TestHyperlinksLibreOffice: LibreOffice, converting a written workbook
// to xlsx again (a render check, not a validity check: no Office app
// is run), keeps the links the plan wrote and the ones it kept, and
// drops the one it deleted. LibreOffice attaches a link to a cell's
// text, so it keeps links on cells with values only (it drops the
// fixture's links on the empty B3 and D7): the plan writes values
// under its new links. Needs DD_SOFFICE or soffice.
func TestHyperlinksLibreOffice(t *testing.T) {
	bin := soffice.Find(os.Getenv("DD_SOFFICE"), "soffice", soffice.DefaultPaths...)
	if bin == "" {
		t.Skip("no LibreOffice (set DD_SOFFICE)")
	}
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, hlBook())
		dir := t.TempDir()
		out := filepath.Join(dir, "written.xlsx")
		p := ops.NewPlan(
			&ops.RangeSet{At: ops.AtRange("Budget!F1:F2"), Values: ops.Grid{{ops.Str("New")}, {ops.Str("Go")}}},
			&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F1"), URL: ops.Ptr("https://example.com/new?q=1&r=2"), Tooltip: ops.Ptr("New")},
			&ops.RangeSetHyperlink{At: ops.AtRange("Budget!F2"), Location: ops.Ptr("Other!A1"), Display: ops.Ptr("Other")},
			&ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!A5")})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		profile := (&url.URL{Scheme: "file", Path: filepath.ToSlash(filepath.Join(dir, "profile"))}).String()
		conv := filepath.Join(dir, "conv")
		if b, err := soffice.Run(soffice.Within(t, 2*time.Minute), "", bin, "-env:UserInstallation="+profile, "--headless", "--norestore", "--nologo",
			"--nodefault", "--nolockcheck", "--convert-to", "xlsx", "--outdir", conv, out); err != nil {
			t.Fatalf("soffice: %v: %s", err, b)
		}
		data, err := os.ReadFile(filepath.Join(conv, "written.xlsx")) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		got := linksOf(t, data, "Budget!A1:H20")
		t.Logf("LibreOffice's hyperlinks: %s", got)
		for _, want := range []string{`"at":"Budget!F1","url":"https://example.com/new?q=1&r=2"`, `"at":"Budget!A1","url":"https://example.com/a?x=1&y=2"`, `"at":"Budget!F2"`, `Other`} {
			if !strings.Contains(got, want) {
				t.Errorf("LibreOffice lost %s", want)
			}
		}
		if strings.Contains(got, "mailto:ada@example.com") {
			t.Error("LibreOffice kept the deleted link")
		}
	})
}

// TestHyperlinksNewRelsPart: a URL link on a sheet with no
// relationships part yet (Other) creates the part, a change the plan
// declares, and reads back. Its content types name each relationships
// part by an Override, as some writers do, so the new part adds one.
func TestHyperlinksNewRelsPart(t *testing.T) {
	xlsxtest.Skip(t, func() {
		_, orig := hlWrite(t, hlBook())
		parts, err := xlsxtest.Parts(orig)
		if err != nil {
			t.Fatal(err)
		}
		var over strings.Builder
		for _, name := range slices.Sorted(maps.Keys(parts)) {
			if strings.HasSuffix(name, ".rels") {
				over.WriteString(`<Override PartName="/` + name + `" ContentType="` + ctypes.CTPackageRelationships + `"/>`)
			}
		}
		ct := string(parts["[Content_Types].xml"])
		dflt := `<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>`
		if !strings.Contains(ct, dflt) {
			t.Fatalf("fixture content types lack %s", dflt)
		}
		members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: strings.Replace(strings.Replace(ct, dflt, "", 1), "</Types>", over.String()+"</Types>", 1)}}
		for _, name := range slices.Sorted(maps.Keys(parts)) {
			if name != "[Content_Types].xml" {
				members = append(members, opc.ZipMember{Name: name, Body: string(parts[name])})
			}
		}
		before, err := opc.BuildZip(members...)
		if err != nil {
			t.Fatal(err)
		}
		in := filepath.Join(t.TempDir(), "in.xlsx")
		if err := os.WriteFile(in, before, 0o600); err != nil {
			t.Fatal(err)
		}
		p := ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Other!A1"), URL: ops.Ptr("https://example.com/o")})
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, p, Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if got, want := linksOf(t, written, "Other!A1"), `[{"at":"Other!A1","url":"https://example.com/o"}]`; got != want {
			t.Errorf("hyperlinks %s, want %s", got, want)
		}
		checkUntouched(t, before, written, res.Parts)
		checkAtomic(t, in, before, p)
	})
}

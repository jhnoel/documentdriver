package apply

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// drawingRels is the drawing relationships part of drawingLinkBook.
const drawingRels = "xl/drawings/_rels/drawing1.xml.rels"

// drawingRelsPart is drawingRels as a result's parts list names it.
const drawingRelsPart = "/" + drawingRels

// drawingLinkBook is a workbook whose sheet Other holds a drawing with one
// shape per target: each shape's click hyperlink (a:hlinkClick) is a
// relationship of the drawing with that target, external (TargetMode
// External) when it starts with "http" or with "ext:", which is cut.
func drawingLinkBook(old string, targets ...string) xlsxtest.Book {
	var shapes, rels strings.Builder
	for i, target := range targets {
		id := "rIdH" + string(rune('1'+i))
		mode := ""
		if rest, ok := strings.CutPrefix(target, "ext:"); ok || strings.HasPrefix(target, "http") {
			target, mode = rest, ` TargetMode="External"`
		}
		rels.WriteString(`<Relationship Id="` + id + `" Type="` + ctypes.RelHyperlink + `" Target="` + xmlscan.EscapeAttr(target, '"') + `"` + mode + `/>`)
		shapes.WriteString(`<xdr:oneCellAnchor><xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from>` +
			`<xdr:ext cx="100" cy="100"/><xdr:sp macro="" textlink=""><xdr:nvSpPr><xdr:cNvPr id="` + string(rune('2'+i)) + `" name="Link"><a:hlinkClick r:id="` + id + `"/></xdr:cNvPr><xdr:cNvSpPr/></xdr:nvSpPr>` +
			`<xdr:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></xdr:spPr></xdr:sp><xdr:clientData/></xdr:oneCellAnchor>`)
	}
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	return xlsxtest.Book{
		Sheets: []xlsxtest.Sheet{
			{Name: old, Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			{Name: "Other", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`,
				Rels: []string{`<Relationship Id="rIdDw" Type="` + ctypes.RelDrawing + `" Target="../drawings/drawing1.xml"/>`},
				End:  `<drawing r:id="rIdDw"/>`},
		},
		Parts: []xlsxtest.Part{
			{Name: "xl/drawings/drawing1.xml", ContentType: ctypes.CTDrawing, Body: decl +
				`<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="` + xlsxtest.NSRel + `">` +
				shapes.String() + `</xdr:wsDr>`},
			{Name: drawingRels, ContentType: ctypes.CTPackageRelationships, Body: decl +
				`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` + rels.String() + `</Relationships>`},
		},
	}
}

// relTargets returns the Target attribute values of a relationships
// part's text, in order.
func relTargets(t *testing.T, src string) []string {
	t.Helper()
	var out []string
	for i := 0; i < len(src); {
		tok, err := xmlscan.Next(src, i)
		if err != nil {
			t.Fatal(err)
		}
		i = tok.End
		if (tok.Kind == xmlscan.StartTag || tok.Kind == xmlscan.EmptyTag) && tok.Local(src) == "Relationship" {
			v, _ := xmlscan.FindAttr(src, tok, "Target")
			out = append(out, xmlscan.DecodeAttr(v.Raw(src)))
		}
	}
	return out
}

// TestRenameDrawingLinks is ruling C8: sheet.rename rewrites the
// internal "#location" target of a drawing hyperlink that names the
// sheet (quotes added or removed as the new name requires, C7), lists
// the drawing's relationships part in parts, and changes no other byte
// of that part; external hyperlinks and links to other sheets are
// untouched; renaming there and back writes nothing; a target that
// names the sheet and does not lex cleanly refuses, as before.
func TestRenameDrawingLinks(t *testing.T) {
	for _, tc := range []struct {
		name, old, to string
		targets, want []string
		noBack        bool // the name is spelt in another case: back writes the sheet's own
	}{
		{"plain", "Old", "New",
			[]string{"#Old!A1", "#Other!B2", "https://example.com/#Old!A1", "#Old!$C$3", "ext:#Old!A1"},
			[]string{"#New!A1", "#Other!B2", "https://example.com/#Old!A1", "#New!$C$3", "#Old!A1"}, false},
		{"other case", "Old", "New", []string{"#old!A1"}, []string{"#New!A1"}, true},
		{"quotes removed", "Old Sheet", "New",
			[]string{"#'Old Sheet'!A1"}, []string{"#New!A1"}, false},
		{"quotes added", "Old", "New Sheet",
			[]string{"#Old!A1:B2"}, []string{"#'New Sheet'!A1:B2"}, false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			in, err := drawingLinkBook(tc.old, tc.targets...).Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			out := filepath.Join(t.TempDir(), "out.xlsx")
			got, err := Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:" + tc.old), Name: tc.to}), Options{Out: out})
			if err != nil {
				t.Fatal(err)
			}
			if !slices.Contains(got.Parts, drawingRelsPart) {
				t.Errorf("parts %v lack %s", got.Parts, drawingRelsPart)
			}
			before, err := os.ReadFile(in) //nolint:gosec // test input
			if err != nil {
				t.Fatal(err)
			}
			after, err := os.ReadFile(out) //nolint:gosec // test output
			if err != nil {
				t.Fatal(err)
			}
			checkUntouched(t, before, after, got.Parts)
			bp, err := xlsxtest.Parts(before)
			if err != nil {
				t.Fatal(err)
			}
			ap, err := xlsxtest.Parts(after)
			if err != nil {
				t.Fatal(err)
			}
			if targets := relTargets(t, string(ap[drawingRels])); !slices.Equal(targets, tc.want) {
				t.Errorf("targets %q, want %q", targets, tc.want)
			}
			// Only the Target values changed.
			was := string(bp[drawingRels])
			for i, target := range tc.targets {
				target = strings.TrimPrefix(target, "ext:")
				was = strings.Replace(was, `Target="`+xmlscan.EscapeAttr(target, '"')+`"`, `Target="`+xmlscan.EscapeAttr(tc.want[i], '"')+`"`, 1)
			}
			if string(ap[drawingRels]) != was {
				t.Errorf("relationships part:\n got %s\nwant %s", ap[drawingRels], was)
			}
			if tc.noBack {
				return
			}
			// There and back writes nothing (R2).
			back, err := Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:" + tc.old), Name: tc.to},
				&ops.SheetRename{At: ops.AtSheet("sheet:" + tc.to), Name: tc.old}), Options{Out: filepath.Join(t.TempDir(), "back.xlsx")})
			if err != nil {
				t.Fatal(err)
			}
			if back.Saved != "" || len(back.Parts) != 0 {
				t.Errorf("there and back wrote %v", back.Parts)
			}
		})
	}
}

// TestRenameDrawingLinkRefusals: a drawing hyperlink target that names
// the sheet and does not lex cleanly refuses (operation_failed at at,
// nothing written), as does a link naming the sheet whose relationship id
// an earlier relationship of its part also has (the id would rewrite
// the other one); one that does not lex but names no sheet the rename
// touches does not stop the rename and is kept.
func TestRenameDrawingLinkRefusals(t *testing.T) {
	in, err := drawingLinkBook("Old", "#Old!A1)").Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(t.TempDir(), "out.xlsx")
	_, err = Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Old"), Name: "New"}), Options{Out: out})
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != "ops[0].at" {
		t.Fatalf("err = %v, want operation_failed at ops[0].at", err)
	}
	if _, err := os.Stat(out); !os.IsNotExist(err) {
		t.Errorf("a refused plan wrote %s", out)
	}

	dup := drawingLinkBook("Old", "#Other!A1", "#Old!A1")
	dup.Parts[1].Body = strings.Replace(dup.Parts[1].Body, `Id="rIdH2"`, `Id="rIdH1"`, 1)
	in, err = dup.Write(t.TempDir(), "dup.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	_, err = Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Old"), Name: "New"}), Options{Out: out})
	if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != "ops[0].at" {
		t.Fatalf("duplicate id: err = %v, want operation_failed at ops[0].at", err)
	}

	in, err = drawingLinkBook("Old", "#Else!A1)").Write(t.TempDir(), "in2.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	got, err := Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Old"), Name: "New"}), Options{Out: out})
	if err != nil {
		t.Fatal(err)
	}
	if slices.Contains(got.Parts, drawingRelsPart) {
		t.Errorf("a link to another sheet was rewritten: parts %v", got.Parts)
	}
}

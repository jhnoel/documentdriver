package revise

import (
	"testing"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// extended are changes of properties beside an extension the schema does
// not name (w14:ligatures in run properties): the new properties go
// ahead of it, the change record ends the container.
var extended = []authoring{
	{
		name:  "the record of run properties ends them, after an extension",
		body:  `<w:p><w:r><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr><w:t>a</w:t></w:r></w:p>`,
		run:   addTo("rPr", "b"),
		track: `<w:p><w:r><w:rPr><w:b/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>`,
	},
	{
		name:  "a second change of run properties goes ahead of the extension",
		body:  `<w:p><w:r><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr><w:t>a</w:t></w:r></w:p>`,
		run:   addTo("rPr", "b", "strike"),
		track: `<w:p><w:r><w:rPr><w:b/><w:i/><w:strike/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>`,
	},
	{
		name:  "a change of run properties with an extension and a foreign record",
		body:  `<w:p><w:r><w:rPr><w:i/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>`,
		run:   addTo("rPr", "strike"),
		track: `<w:p><w:r><w:rPr><w:i/><w:strike/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>`,
	},
	{
		name:  "a change of run properties with only an extension and a foreign record",
		body:  `<w:p><w:r><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>`,
		run:   addTo("rPr", "b"),
		track: `<w:p><w:r><w:rPr><w:b/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr><w:t>a</w:t></w:r></w:p>`,
	},
	{
		name:  "the record of paragraph properties ends them",
		body:  `<w:p><w:pPr><w:keepNext/><x:e xmlns:x="urn:x"/></w:pPr></w:p>`,
		run:   addTo("pPr", "keepLines"),
		track: `<w:p><w:pPr><w:keepNext/><w:keepLines/><x:e xmlns:x="urn:x"/><w:pPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:pPr><w:keepNext/><x:e xmlns:x="urn:x"/></w:pPr></w:pPrChange></w:pPr></w:p>`,
	},
	{
		name:  "the record of table properties ends them",
		body:  `<w:tbl><w:tblPr><w:tblStyle w:val="T"/><x:e xmlns:x="urn:x"/></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`,
		run:   addTo("tblPr", "bidiVisual"),
		track: `<w:tbl><w:tblPr><w:tblStyle w:val="T"/><w:bidiVisual/><x:e xmlns:x="urn:x"/><w:tblPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:tblPr><w:tblStyle w:val="T"/><x:e xmlns:x="urn:x"/></w:tblPr></w:tblPrChange></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`,
	},
	{
		name:  "the record of row properties ends them",
		body:  `<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr><w:hidden/><x:e xmlns:x="urn:x"/></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`,
		run:   dropFrom("trPr", "hidden"),
		track: `<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr><x:e xmlns:x="urn:x"/><w:trPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:trPr><w:hidden/><x:e xmlns:x="urn:x"/></w:trPr></w:trPrChange></w:trPr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`,
	},
	{
		name:  "the record of cell properties ends them",
		body:  `<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr><w:hMerge/><x:e xmlns:x="urn:x"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`,
		run:   addTo("tcPr", "noWrap"),
		track: `<w:tbl><w:tblPr></w:tblPr><w:tr><w:trPr></w:trPr><w:tc><w:tcPr><w:hMerge/><w:noWrap/><x:e xmlns:x="urn:x"/><w:tcPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:tcPr><w:hMerge/><x:e xmlns:x="urn:x"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`,
	},
	{
		name:  "the record of section properties ends them",
		body:  `<w:p/><w:sectPr><w:titlePg/><x:e xmlns:x="urn:x"/></w:sectPr>`,
		run:   addTo("sectPr", "bidi"),
		track: `<w:p/><w:sectPr><w:titlePg/><w:bidi/><x:e xmlns:x="urn:x"/><w:sectPrChange w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:sectPr><w:titlePg/><x:e xmlns:x="urn:x"/></w:sectPr></w:sectPrChange></w:sectPr>`,
	},
	{
		name: "a deleted paragraph mark with an extension and a foreign record",
		body: `<w:p><w:pPr><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p><w:p/>`,
		run: func(_ *testing.T, r *Reviser, h *edit.Handle, x *model.XML) error {
			_, err := r.MarkParagraph(h, paras(x)[0], "del")
			return err
		},
		track: `<w:p><w:pPr><w:rPr><w:del w:id="8" w:author="Ann" w:date="2026-01-02T03:04:05Z"/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/><w:rPrChange w:id="7" w:author="Bob" w:date="2025-01-01T00:00:00Z"><w:rPr><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="all"/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p><w:p/>`,
	},
}

// addTo returns an authoring that adds the children, each in a change of
// its own, to the first property container bag of the body.
func addTo(bag string, children ...string) func(*testing.T, *Reviser, *edit.Handle, *model.XML) error {
	return func(_ *testing.T, r *Reviser, h *edit.Handle, x *model.XML) error {
		e := model.Descendants(x.Body(), func(n *tree.Node) bool { return model.IsW(n, bag) })[0]
		for _, c := range children {
			if _, err := r.Property(h, e, func() error {
				_, err := h.EnsureIn(e, docxedit.W(c))
				return err
			}); err != nil {
				return err
			}
		}
		return nil
	}
}

// dropFrom returns an authoring that removes child from the first
// property container bag of the body.
func dropFrom(bag, child string) func(*testing.T, *Reviser, *edit.Handle, *model.XML) error {
	return func(_ *testing.T, r *Reviser, h *edit.Handle, x *model.XML) error {
		e := model.Descendants(x.Body(), func(n *tree.Node) bool { return model.IsW(n, bag) })[0]
		_, err := r.Property(h, e, func() error { return h.RemoveNode(model.ChildW(e, child)) })
		return err
	}
}

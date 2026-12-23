package ops

import (
	"errors"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// The content and the aliases of new table cells, for table.insert and
// row.insert.

// cellHTML parses the html s of a new cell, given at field; "" is an
// empty cell. An equation is a new one, whatever address it was read at.
func cellHTML(s, field string) (paragraphHTML, error) {
	if s == "" {
		return paragraphHTML{}, nil
	}
	h, err := parseParagraphHTML(s)
	if err != nil {
		if at, ok := errors.AsType[*html.AttrError](err); ok {
			field += "@" + at.Attr
		}
		return paragraphHTML{}, reject("invalid_operation", field, "%s", err.Error())
	}
	for i, a := range h.Atoms {
		if a.Kind == html.AtomEquation && a.AtomObject != nil && a.Ref != "" {
			obj := *a.AtomObject
			obj.Ref = ""
			h.Atoms[i].AtomObject = &obj
		}
	}
	return h, nil
}

// cellOptions is how the content of new cells is built.
func (env *Env) cellOptions() build.Options {
	return build.Options{CharacterStyle: env.characterStyle, Link: env.hyperlink, LinkAnchor: build.LinkSplitter(env.WS, env.WS.DocumentPart())}
}

// fillCell writes ct, the html given at field, into the empty paragraph
// p of a new cell. The groups are what a tracked insertion records.
func fillCell(h *core.Handle, p *tree.Node, ct paragraphHTML, opt build.Options, field string) ([][]*tree.Node, error) {
	if ct.Attrs != nil {
		if err := build.Properties(h, p, *ct.Attrs); err != nil {
			return nil, buildRejection(err, field)
		}
	}
	if len(ct.Atoms) == 0 && ct.Attrs == nil {
		return nil, nil
	}
	content, err := build.Inline(h, p, nil, ct.Atoms, opt)
	if err != nil {
		return nil, buildRejection(err, field)
	}
	return content.Groups, nil
}

// cellAlias names the paragraph of new row r, column c (from 0) of what
// alias names.
func cellAlias(alias string, r, c int) string {
	return alias + "_r" + strconv.Itoa(r+1) + "c" + strconv.Itoa(c+1)
}

// cellAliasesFree refuses alias, which names a new kind ("table",
// "row"), when one of the names of its rows x cols cells is taken.
func (env *Env) cellAliasesFree(kind, alias string, rows, cols int) error {
	for r := range rows {
		for c := range cols {
			if name := cellAlias(alias, r, c); env.WS.Registry().Taken(name) {
				return reject("invalid_operation", "as", "cell alias %q of %s alias %q is already defined", name, kind, alias)
			}
		}
	}
	return nil
}

// cellIDs gives the paragraphs paras of new cells of part their ids, so
// that later operations address them.
func (env *Env) cellIDs(h *core.Handle, part string, paras []*tree.Node) ([]string, error) {
	if err := env.WS.Core().EnsureRootNamespace(part, docxedit.W14.Prefix, docxedit.W14.URIs[0], true); err != nil {
		return nil, err
	}
	ids, err := env.WS.ParaIDs(part, env.Index, 1, len(paras))
	if err != nil {
		return nil, err
	}
	for i, p := range paras {
		if err := h.SetNodeAttr(p, docxedit.W14.Prefix+":paraId", ids[i]); err != nil {
			return nil, err
		}
		env.WS.Registry().BindParagraph(ids[i], p)
	}
	return ids, nil
}

// nameCells defines the aliases of new cells' paragraphs ids, row by row
// of cols (cellAlias).
func (env *Env) nameCells(alias string, ids []string, cols int) error {
	for i, id := range ids {
		if err := env.WS.Registry().DefineAlias(cellAlias(alias, i/cols, i%cols), id); err != nil {
			return reject("invalid_operation", "as", "%s", err.Error())
		}
	}
	return nil
}

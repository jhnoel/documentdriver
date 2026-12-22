package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Keeping the input's spelling through a plan's renames (rulings R2,
// R4). formula.Rename keeps quotes a reference chose when the new name
// needs none, but a name between that needs quotes erases the choice:
// 'Sheet1'!A1 renamed to 'Q 1'!A1 and back reads Sheet1!A1, and a
// reference spelt in another case than its sheet (sayfa2! for Sayfa2)
// comes back in the sheet's case. So a rename of a sheet that an
// earlier operation of the plan renamed compares each text it rewrites
// with the input's: when they differ only in how sheet prefixes are
// spelt (formula.SameReferences) and in nothing else, the input's bytes
// are written, and the edit layer then sees the input and writes
// nothing for it.

// renameRestore is that comparison for one sheet.rename: fold says the
// rename gives the sheet its input name back, so names are compared
// ignoring case (a reference may spell the sheet in another case than
// the sheet entry does).
type renameRestore struct {
	env  *Env
	fold bool
}

// newRenameRestore returns the restorer for the rename of sheet ref to
// name, or nil when ref still has its input name (or none, being new
// in this plan): then no earlier rename of this sheet changed a
// spelling there is to restore.
func newRenameRestore(env *Env, ref edit.SheetRef, name string) (*renameRestore, error) {
	h, err := env.WS.WorkbookHandle()
	if err != nil {
		return nil, err
	}
	sheets := sml.MainChild(h.Elem(0), "sheets")
	if sheets == nil {
		return nil, nil
	}
	i := 0
	for e := range sheets.ElementsSeq() {
		if !e.Is(sheets.Space(), "sheet") {
			continue
		}
		if i == ref.Index {
			was, ok := h.OriginalAttr(e, "name")
			if !ok || was == ref.Name {
				return nil, nil
			}
			return &renameRestore{env: env, fold: was == name}, nil
		}
		i++
	}
	return nil, nil
}

// text returns out, the rename of a formula whose input text was in,
// or in when the two differ only in how sheet prefixes are spelt.
func (r *renameRestore) text(in, out string) string {
	if r != nil && in != out && formula.SameReferences(in, out, r.fold) {
		return in
	}
	return out
}

// cells writes the cell rewrites of sheet s. With r set and a part the
// input had: a rewrite whose input formula differs from it only in
// spelling is written as the input's formula text, and as the input
// cell's bytes when the cell now differs from the input cell only in
// the text of its <f>. The others are written with SetFormulaText.
func (r *renameRestore) cells(s *edit.Sheet, rewrites []FormulaRename) error {
	var input map[formula.Cell]string
	if r != nil && len(rewrites) > 0 {
		src, ok, err := r.inputPart(s.PartName())
		if err != nil {
			return err
		}
		if ok {
			input = inputCells(src, rewrites)
		}
	}
	for _, f := range rewrites {
		if was, ok := input[formula.Cell{Row: f.Row, Col: f.Col}]; ok {
			cur, err := s.Cell(f.Row, f.Col)
			if err != nil {
				return err
			}
			if r.sameCell(was, cur.XML, f.Text) {
				if err := s.SetCell(f.Row, f.Col, was); err != nil {
					return err
				}
				continue
			}
			if wf, _, _, ok := cellFormula(was); ok {
				f.Text = r.text(wf, f.Text)
			}
		}
		if err := s.SetFormulaText(f.Row, f.Col, f.Text); err != nil {
			return err
		}
	}
	return nil
}

// inputPart returns part's input bytes; ok is false for a part the
// input did not have.
func (r *renameRestore) inputPart(part string) (string, bool, error) {
	pkg := r.env.WS.Package()
	if !pkg.Has(part) {
		return "", false, nil
	}
	pt, err := pkg.Part(part)
	if err != nil {
		return "", false, err
	}
	return pt.OriginalString()
}

// sameCell reports whether input cell was (its <c> bytes) and the cell
// now (cur) differ only in their <f> text, and the input's formula
// differs from out, the rename of cur's, only in spelling.
func (r *renameRestore) sameCell(was, cur, out string) bool {
	wf, wa, wb, ok := cellFormula(was)
	if !ok {
		return false
	}
	_, ca, cb, ok := cellFormula(cur)
	if !ok || was[:wa]+was[wb:] != cur[:ca]+cur[cb:] {
		return false
	}
	return r.text(wf, out) == wf
}

// cellFormula returns the decoded text of cell element c's <f> and the
// span of its raw content; ok is false when c has no <f> with text
// only (CDATA or markup in it, or none at all).
func cellFormula(c string) (text string, start, end int, ok bool) {
	root, err := xmlscan.Next(c, 0)
	if err != nil || root.Kind != xmlscan.StartTag {
		return "", 0, 0, false
	}
	for i := root.End; i < len(c); {
		t, err := xmlscan.Next(c, i)
		if err != nil {
			return "", 0, 0, false
		}
		if t.Kind == xmlscan.StartTag && t.Local(c) == "f" {
			contentEnd, _, err := xmlscan.ElementEnd(c, t)
			if err != nil || strings.ContainsAny(c[t.End:contentEnd], "<") {
				return "", 0, 0, false
			}
			return xmlscan.DecodeText(c[t.End:contentEnd]), t.End, contentEnd, true
		}
		if t.Kind == xmlscan.StartTag {
			if _, end, err := xmlscan.ElementEnd(c, t); err == nil {
				i = end
				continue
			}
			return "", 0, 0, false
		}
		i = t.End
	}
	return "", 0, 0, false
}

// inputCells returns the <c> elements of worksheet text src at the
// cells of rewrites, by cell, as stored. A cell without an r attribute
// that formula.ParseCell reads is not found (it is then written by
// SetFormulaText).
func inputCells(src string, rewrites []FormulaRename) map[formula.Cell]string {
	want := make(map[formula.Cell]bool, len(rewrites))
	for _, f := range rewrites {
		want[formula.Cell{Row: f.Row, Col: f.Col}] = true
	}
	out := map[formula.Cell]string{}
	for i := 0; i < len(src) && len(out) < len(want); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			break
		}
		if t.Kind != xmlscan.StartTag || t.Local(src) != "c" {
			i = t.End
			continue
		}
		_, end, err := xmlscan.ElementEnd(src, t)
		if err != nil {
			break
		}
		if a, ok := xmlscan.FindAttr(src, t, "r"); ok {
			if c, ok := formula.ParseCell(a.Value(src)); ok && want[formula.Cell{Row: c.Row, Col: c.Col}] {
				out[formula.Cell{Row: c.Row, Col: c.Col}] = src[t.Start:end]
			}
		}
		i = end
	}
	return out
}

// element returns out, the renamed top-level element local of sheet s,
// or the sheet's base element when the two differ only in the spelling
// of their formulas; open and closing wrap both for the walk, as
// RenameElement takes them ("" for extLst).
func (r *renameRestore) element(s *edit.Sheet, local, out, open, closing string) string {
	if r == nil {
		return out
	}
	base, ok := s.BaseElement(local)
	if !ok {
		return out
	}
	if r.sameFormulas(local, open+base+closing, open+out+closing) {
		return base
	}
	return out
}

// sameFormulas reports whether a and b, two texts of element run local
// (conditionalFormatting, dataValidations, hyperlinks, extLst, or a
// "table" part), are the same but for the texts of their formulas, and
// those differ only in spelling.
func (r *renameRestore) sameFormulas(local, a, b string) bool {
	sa, fa, ok := formulaSkeleton(local, a)
	if !ok {
		return false
	}
	sb, fb, ok := formulaSkeleton(local, b)
	if !ok || sa != sb || len(fa) != len(fb) {
		return false
	}
	for i := range fa {
		if r.text(fa[i], fb[i]) != fa[i] {
			return false
		}
	}
	return true
}

// formulaSkeleton returns xml with the text of every formula of element
// run local emptied, and those texts in order; ok is false when xml
// cannot be walked.
func formulaSkeleton(local, xml string) (string, []string, bool) {
	var texts []string
	collect := func(text string) (string, error) {
		texts = append(texts, text)
		return "\x00", nil // never a formula text: every one is an edit
	}
	var edits []xmlscan.Edit
	var err error
	switch local {
	case "hyperlinks":
		v := &renameElementVisitor{src: xml, fn: func(text string) string {
			texts = append(texts, text)
			return "\x00"
		}}
		err = tree.ScanString(xml, v)
		edits = v.edits
	case "extLst":
		edits, err = sheet.ExtLstFormulas(xml, collect)
	case "table":
		edits, err = formulaEdits(local, xml, 0, collect)
	default:
		edits, err = elementFormulaEdits(local, xml, collect)
	}
	if err != nil {
		return "", nil, false
	}
	for i := range edits {
		edits[i].Text = ""
	}
	out, err := xmlscan.Apply(xml, edits)
	if err != nil {
		return "", nil, false
	}
	return out, texts, true
}

// names returns, for the renamed texts of the defined names (by index
// in document order, ascending, as Run collects them), each text or the
// input's text of that definedName when the two differ only in
// spelling: one walk of the definedName elements for all of them.
func (r *renameRestore) names(texts []edit.NameText) error {
	if r == nil || len(texts) == 0 {
		return nil
	}
	h, err := r.env.WS.WorkbookHandle()
	if err != nil {
		return err
	}
	c := sml.MainChild(h.Elem(0), "definedNames")
	if c == nil {
		return nil
	}
	k, j := 0, 0
	for e := range c.ElementsSeq() {
		if j == len(texts) {
			break
		}
		if !e.Is(c.Space(), "definedName") {
			continue
		}
		if k == texts[j].Index {
			if was, ok := inputNameText(h.Original(e)); ok {
				texts[j].Text = r.text(was, texts[j].Text)
			}
			j++
		}
		k++
	}
	return nil
}

// inputNameText returns the decoded text of a definedName element's
// input bytes orig (ok false from Original: an element the plan made),
// when its content is text only.
func inputNameText(orig string, ok bool) (string, bool) {
	if !ok {
		return "", false
	}
	start, err := xmlscan.Next(orig, 0)
	if err != nil || start.Kind != xmlscan.StartTag {
		return "", false
	}
	contentEnd, _, err := xmlscan.ElementEnd(orig, start)
	if err != nil || strings.Contains(orig[start.End:contentEnd], "<") {
		return "", false
	}
	return xmlscan.DecodeText(orig[start.End:contentEnd]), true
}

// table returns changed, the renamed text of table part part, or the
// part's input bytes when the two differ only in the spelling of their
// column formulas.
func (r *renameRestore) table(part, changed string) (string, error) {
	if r == nil {
		return changed, nil
	}
	src, ok, err := r.inputPart(part)
	if err != nil || !ok {
		return changed, err
	}
	if r.sameFormulas("table", src, changed) {
		return src, nil
	}
	return changed, nil
}

package ops

import (
	"errors"
	"maps"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/emit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/text"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Run implements text.set: it replaces the shape's shown text with the
// HTML's body, when the body already shows the HTML (as read renders
// it) it writes nothing, when the HTML is what read showed for the
// input it puts back the input's own Text and Character and Paragraph
// sections (ruling A5), and a shape showing its master's text gains
// a local Text with local rows only where the HTML differs from the
// inherited ones. The HTML must account for every field of the shown
// text (contract section 7, chunk CC11): sent back, or listed in
// delete (a listed field is removed from the Text and its Field row
// deleted, and is in the result's deleted; a field both sent back and
// listed is deleted), else operation_failed at html with the addresses
// left out in detail. A field placeholder whose shape is not the target,
// or whose number is past the shape's fields, is not_found at html; a
// Foreign or guide shape and a master shape are operation_failed at
// at; a page whose part cannot be edited is unreadable_target.
func (s *TextSetSpec) Run(ws *edit.Workspace, aliases map[string]string, _ string, _ ids.Source) (string, []string, []string, string, error) {
	resolved, addr, err := textSetAddress(s.At, aliases)
	if err != nil {
		return "", nil, nil, "", err
	}
	body, formats, err := text.ParseHTML(s.HTML)
	if err != nil {
		return "", nil, nil, "", cli.Errorf(cli.CodeInvalidOperation, "html", "%s", err)
	}
	st, err := loadTextShape(ws, addr, resolved)
	if err != nil {
		return "", nil, nil, "", err
	}
	if err := shapeRefusal(st.res, st.shape, resolved, "at", false); err != nil {
		return "", nil, nil, "", err
	}
	if err := resolveTextFields(&body, st.fields, addr, resolved); err != nil {
		return "", nil, nil, "", err
	}
	deleted, err := resolveTextDeletes(s.Delete, aliases, st.fields, addr, resolved)
	if err != nil {
		return "", nil, nil, "", err
	}
	if err := checkTextFieldAccounting(&body, st, deleted, resolved); err != nil {
		return "", nil, nil, "", err
	}
	stripTextDeletes(&body, deleted)
	if text.Render(st.body, st.form, resolved) == text.Render(body, formats, resolved) {
		return "", nil, nil, "", nil
	}
	// The html read showed for the input puts the input's text back,
	// byte for byte, rather than the canonical text XML.
	if len(deleted) == 0 {
		restored, err := textRestoreInput(ws, st, body, formats, resolved)
		if err != nil {
			return "", nil, nil, "", err
		}
		if restored {
			return "", []string{resolved}, nil, "", nil
		}
	}
	if len(deleted) == 0 {
		if kept, ok := textSetKeepRows(st, body, formats); ok {
			textEl, err := emit.TextElement(kept)
			if err != nil {
				return "", nil, nil, "", cli.Errorf(cli.CodeOperationFailed, "html", "%s", err)
			}
			if err := ws.ReplaceText(resolved, textEl); err != nil {
				return "", nil, nil, "", err
			}
			return "", []string{resolved}, nil, "", nil
		}
	}
	body, formats = text.Renumber(body, formats)
	filtered, err := textSetFilter(st, formats)
	if err != nil {
		return "", nil, nil, "", err
	}
	sections, textEl, err := emit.CanonicalTextXML(body, filtered, textBase(st.res, st.shape))
	if err != nil {
		return "", nil, nil, "", cli.Errorf(cli.CodeOperationFailed, "html", "%s", err)
	}
	if err := ws.SetText(resolved, sections, textEl); err != nil {
		return "", nil, nil, "", err
	}
	if len(deleted) > 0 && !st.masterText {
		ixs := make([]int, len(deleted))
		for i, n := range deleted {
			ixs[i] = st.fields[n-1].ix
		}
		if err := ws.DeleteFieldRows(resolved, ixs); err != nil {
			return "", nil, nil, "", err
		}
	}
	var deletedAddrs []string
	if len(deleted) > 0 {
		deletedAddrs = make([]string, len(deleted))
		for i, n := range deleted {
			deletedAddrs[i] = vsd.FieldID(resolved, n)
		}
	}
	return "", []string{resolved}, deletedAddrs, "", nil
}

// textSetAddress resolves an `at` of text.set to a shape address and
// its parsed form: an alias is looked up in aliases (with what may
// follow it, $p/s5), a master shape and a stencil are refused here
// (the edit layer would otherwise have no master to check against),
// and anything else is not_found at at.
func textSetAddress(at string, aliases map[string]string) (string, vsd.Address, error) {
	resolved, err := ResolveAlias(at, aliases, "at")
	if err != nil {
		return "", vsd.Address{}, err
	}
	a, err := vsd.Parse(resolved)
	if err != nil || a.Kind != vsd.KindShape {
		return "", vsd.Address{}, cli.Errorf(cli.CodeOperationFailed, "at", "%s is not a shape address", resolved)
	}
	if a.InMaster {
		e := cli.Errorf(cli.CodeOperationFailed, "at", "%s is a master shape: masters cannot be edited", resolved)
		return "", vsd.Address{}, e
	}
	return resolved, a, nil
}

// textShape holds what text.set reads of its target before writing:
// the shape and its owner (itself, or its master shape when it shows
// the master's Text) as resolver shapes, the shown body and formats,
// masterText whether the shown Text is the master's (its Field rows
// live on the master shape, so text.set deletes no local row for a
// field it drops), and the shown fields in text order.
type textShape struct {
	res        *inherit.Resolver
	shape      *inherit.Shape
	body       text.Body
	form       text.Formats
	masterText bool
	// fields is the shown Text's fld elements in order: the IX of the
	// n-th field and its cached text.
	fields []textField
}

// textField is one fld of a shown Text: its Field row IX and the text
// stored in the element.
type textField struct {
	ix   int
	text string
}

// loadTextShape reads the target shape of address a from the working
// tree of its page: the shape node from the core's tree (so a prior
// op's text is visible), indexed through inherit against the
// workspace's document (ws.Doc: pages an earlier op added included;
// masters and styles as opened, which no op changes). It refuses stencils, Foreign and guide shapes, and
// reports a missing page or shape as not_found at at and an unreadable
// page part as unreadable_target.
func loadTextShape(ws *edit.Workspace, a vsd.Address, resolved string) (*textShape, error) {
	// The workspace's document has the pages earlier operations
	// added; doc.Open of the package does not.
	d := ws.Doc()
	if d.Kind == doc.Stencil {
		return nil, cli.Errorf(cli.CodeOperationFailed, "at", "%s is in a stencil: stencils cannot be edited", resolved)
	}
	var entry *doc.PageEntry
	depth := 0
	for i := range d.Pages {
		p := &d.Pages[i]
		if p.ID != a.Container {
			continue
		}
		depth++
		if depth == a.PageDup {
			entry = p
			break
		}
	}
	if entry == nil {
		return nil, cli.Errorf(cli.CodeNotFound, "at", "no %s: not found", vsd.PageID(a.Container, a.PageDup))
	}
	if entry.Part == "" {
		return nil, &edit.Unreadable{Target: vsd.PageID(entry.ID, depth), Detail: "it has no part"}
	}
	coreDoc, err := ws.Core().Tree(entry.Part)
	if err != nil {
		return nil, &edit.Unreadable{Target: vsd.PageID(entry.ID, depth), Detail: err.Error()}
	}
	root := coreDoc.Root()
	if root == nil || !vsd.IsMain(root.Space()) || root.Local() != vsd.ElemPageContents {
		return nil, &edit.Unreadable{Target: vsd.PageID(entry.ID, depth), Detail: "it is not a " + vsd.ElemPageContents + " part"}
	}
	node := findTextShape(root, a.Shape, a.Dup)
	if node == nil {
		return nil, cli.Errorf(cli.CodeNotFound, "at", "no %s: not found", resolved)
	}
	if typ, _ := node.Attr("Type"); typ == vsd.ShapeTypeForeign || typ == vsd.ShapeTypeGuide {
		return nil, cli.Errorf(cli.CodeOperationFailed, "at", "%s is a %s shape: text cannot be set", resolved, typ)
	}
	st := &textShape{res: inherit.New(d), shape: textShapeOf(node)}
	fillShownText(st)
	return st, nil
}

// fillShownText sets the body, formats, masterText and fields of st
// from the text its shape shows (its own Text, else its master's).
func fillShownText(st *textShape) {
	r, sh := st.res, st.shape
	eff, origin := r.Text(sh)
	if eff == nil {
		st.body, st.form = text.Body{}, text.Formats{}
		return
	}
	st.masterText = origin == inherit.Master
	st.body, _ = text.Parse(eff)
	st.form = textSetFormats(r, sh)
	st.fields = textSetFields(eff)
}

// textRestoreInput puts back the input's own Text and Character and
// Paragraph sections of the shape at resolved when body and formats
// render as the text read showed for the input (ruling A5, R2(b)), and
// reports whether it did. A shape the plan made, or whose input text
// the edit layer did not record (edit.ErrNoInputText), is left to the
// caller's write.
func textRestoreInput(ws *edit.Workspace, st *textShape, body text.Body, formats text.Formats, resolved string) (bool, error) {
	orig, ok, err := ws.InputShape(resolved)
	if err != nil || !ok {
		return false, err
	}
	in := *st.shape
	in.Sheet, _ = sheet.Index(orig)
	ist := &textShape{res: st.res, shape: &in}
	fillShownText(ist)
	if text.Render(ist.body, ist.form, resolved) != text.Render(body, formats, resolved) {
		return false, nil
	}
	if err := ws.RestoreText(resolved); err != nil {
		if errors.Is(err, edit.ErrNoInputText) {
			return false, nil
		}
		return false, err
	}
	return true, nil
}

// findTextShape returns the dup-th Shape with stored ID id under root
// in document order, or nil. It walks the tree once.
func findTextShape(root *tree.Node, id uint32, dup int) *tree.Node {
	var found *tree.Node
	seen := 0
	root.Walk(func(n *tree.Node) bool {
		if found != nil {
			return false
		}
		if n.Kind() == tree.ElementNode && vsd.IsMain(n.Space()) && n.Local() == vsd.ElemShape {
			if vsd.Deleted(n) {
				return false
			}
			if v, ok := n.Attr("ID"); ok {
				if u, err := strconv.ParseUint(v, 10, 32); err == nil && uint32(u) == id {
					seen++
					if seen == dup {
						found = n
						return false
					}
				}
			}
		}
		return true
	})
	return found
}

// textShapeOf builds the resolver shape of a shape node: its sheet,
// its style attributes and its master, inherited from the nearest
// enclosing shape that stores one (a group child's master).
func textShapeOf(node *tree.Node) *inherit.Shape {
	sh := &inherit.Shape{}
	sh.Sheet, _ = sheet.Index(node)
	for name, value := range node.AttrsSeq() {
		switch name {
		case "Master":
			if u, err := strconv.ParseUint(value, 10, 32); err == nil {
				sh.Master, sh.HasMaster = uint32(u), true
			}
		case "MasterShape":
			if u, err := strconv.ParseUint(value, 10, 32); err == nil {
				sh.MasterShape, sh.HasMShape = uint32(u), true
			}
		case "LineStyle":
			if u, err := strconv.ParseUint(value, 10, 32); err == nil {
				sh.Styles[0], sh.HasStyle[0] = uint32(u), true
			}
		case "FillStyle":
			if u, err := strconv.ParseUint(value, 10, 32); err == nil {
				sh.Styles[1], sh.HasStyle[1] = uint32(u), true
			}
		case "TextStyle":
			if u, err := strconv.ParseUint(value, 10, 32); err == nil {
				sh.Styles[2], sh.HasStyle[2] = uint32(u), true
			}
		}
	}
	if sh.HasMaster {
		return sh
	}
	for p := node.Parent(); p != nil; p = p.Parent() {
		if p.Kind() != tree.ElementNode || p.Local() != vsd.ElemShape {
			continue
		}
		if v, ok := p.Attr("Master"); ok {
			if u, err := strconv.ParseUint(v, 10, 32); err == nil {
				sh.Master, sh.HasMaster = uint32(u), true
				break
			}
		}
	}
	return sh
}

// textSetFields returns the fld elements of a shown Text in text
// order, with their IX and cached text.
func textSetFields(eff *tree.Node) []textField {
	var out []textField
	for c := range eff.ChildrenSeq() {
		if c.Kind() != tree.ElementNode || c.Local() != vsd.ElemField {
			continue
		}
		v, ok := c.Attr("IX")
		ix, err := strconv.Atoi(v)
		if !ok || err != nil || ix < 0 {
			continue
		}
		out = append(out, textField{ix: ix, text: c.Text()})
	}
	return out
}

// resolveTextFields maps every field placeholder of body to the IX and
// cached text of the shape's n-th fld, leaving Ref as written: a
// placeholder whose shape is not the target, or whose number is past
// the shape's fields, is not_found at html.
func resolveTextFields(body *text.Body, fields []textField, addr vsd.Address, resolved string) error {
	for i := range body.Paras {
		for j := range body.Paras[i].Runs {
			run := &body.Paras[i].Runs[j]
			if run.Ref == "" {
				continue
			}
			ref, err := vsd.Parse(run.Ref)
			if err != nil || ref.Kind != vsd.KindField || ref.InMaster ||
				ref.Container != addr.Container || ref.PageDup != addr.PageDup ||
				ref.Shape != addr.Shape || ref.Dup != addr.Dup {
				return cli.Errorf(cli.CodeNotFound, "html", "field %s is not in %s: not found", run.Ref, resolved)
			}
			if ref.N < 1 || ref.N > len(fields) {
				return cli.Errorf(cli.CodeNotFound, "html", "field %s is not in %s: not found", run.Ref, resolved)
			}
			run.Field = fields[ref.N-1].ix
			run.Text = fields[ref.N-1].text
		}
	}
	return nil
}

// resolveTextDeletes resolves the delete list to the 1-based field
// numbers (in text order) of the shape's shown fields it names: a raw
// is resolved through aliases, and one that is not a field of the
// target shape (or past its fields) is not_found at delete. Listed
// twice counts once.
func resolveTextDeletes(list []string, aliases map[string]string, fields []textField, addr vsd.Address, resolved string) ([]int, error) {
	if len(list) == 0 {
		return nil, nil
	}
	want := make(map[int]bool, len(list))
	for _, raw := range list {
		target, err := ResolveAlias(raw, aliases, "delete")
		if err != nil {
			return nil, err
		}
		ref, err := vsd.Parse(target)
		if err != nil || ref.Kind != vsd.KindField || ref.InMaster ||
			ref.Container != addr.Container || ref.PageDup != addr.PageDup ||
			ref.Shape != addr.Shape || ref.Dup != addr.Dup ||
			ref.N < 1 || ref.N > len(fields) {
			return nil, cli.Errorf(cli.CodeNotFound, "delete", "field %s is not in %s: not found", raw, resolved)
		}
		want[ref.N] = true
	}
	out := make([]int, 0, len(want))
	for i := range fields {
		if want[i+1] {
			out = append(out, i+1)
		}
	}
	return out, nil
}

// checkTextFieldAccounting refuses a text.set whose body leaves a
// shown field out without listing it in delete: every field of the
// shown text is either sent back (its placeholder is in body) or
// deleted, and one left out is operation_failed at html with the
// addresses left out in detail, in text order.
func checkTextFieldAccounting(body *text.Body, st *textShape, deleted []int, resolved string) error {
	kept := make(map[int]bool, len(st.fields))
	for i := range body.Paras {
		for _, run := range body.Paras[i].Runs {
			if run.Ref == "" {
				continue
			}
			if ref, err := vsd.Parse(run.Ref); err == nil && ref.Kind == vsd.KindField {
				kept[ref.N] = true
			}
		}
	}
	gone := make(map[int]bool, len(deleted))
	for _, n := range deleted {
		gone[n] = true
	}
	var leftOut []string
	for i := range st.fields {
		if n := i + 1; !kept[n] && !gone[n] {
			leftOut = append(leftOut, vsd.FieldID(resolved, n))
		}
	}
	if len(leftOut) > 0 {
		e := cli.Errorf(cli.CodeOperationFailed, "html", "html must send back every field of %s or list it in delete", resolved)
		e.Detail = strings.Join(leftOut, ", ")
		return e
	}
	return nil
}

// stripTextDeletes removes the placeholders of the deleted fields
// from body: a field both sent back and listed for deletion is
// deleted, so its run does not reach the written Text.
func stripTextDeletes(body *text.Body, deleted []int) {
	if len(deleted) == 0 {
		return
	}
	gone := make(map[int]bool, len(deleted))
	for _, n := range deleted {
		gone[n] = true
	}
	for i := range body.Paras {
		runs := body.Paras[i].Runs
		kept := runs[:0]
		for _, run := range runs {
			if run.Ref != "" {
				if ref, err := vsd.Parse(run.Ref); err == nil && ref.Kind == vsd.KindField && gone[ref.N] {
					continue
				}
			}
			kept = append(kept, run)
		}
		body.Paras[i].Runs = kept
	}
}

// textSetFormats builds the formats the HTML shows for the text of
// shape owner, as read shows them (ruling B78): the rows owner has
// through its own sheet or its master shape, whichever sheet owns the
// Text, with their effective cells (textSetPair), each field shown
// when it differs from the shape's text style chain, as model.formats
// does (ruling B90); a value the style already shows (12 pt spelled
// either way) is shown as nothing.
func textSetFormats(r *inherit.Resolver, owner *inherit.Shape) text.Formats {
	if r == nil || owner == nil {
		return text.Formats{}
	}
	below := r.StyleBase(owner)
	var out text.Formats
	for _, row := range r.Rows(owner, vsd.SectionCharacter) {
		if row.Origin == inherit.Style || row.Key.RowIX < 0 {
			continue
		}
		if out.Char == nil {
			out.Char = make(map[int]text.CharFormat)
		}
		out.Char[row.Key.RowIX] = textSetChar(r, owner, &below, row.Key)
	}
	for _, row := range r.Rows(owner, vsd.SectionParagraph) {
		if row.Origin == inherit.Style || row.Key.RowIX < 0 {
			continue
		}
		if out.Para == nil {
			out.Para = make(map[int]text.ParaFormat)
		}
		out.Para[row.Key.RowIX] = textSetPara(r, owner, &below, row.Key)
	}
	return out
}

// textSetCellPair is the own and inherited cells of one row cell, as
// the shown formats read them.
type textSetCellPair struct {
	own, inh       sheet.Cell
	hasOwn, hasInh bool
}

// textSetPair returns the pair of owner and below at key: the own cell
// when owner holds it through its own sheet or its master shape
// (inherit.Resolver.ShapeCell), the text style chain's cell at key
// (below is owner's StyleBase; inherit.Resolver.StyleCell).
func textSetPair(r *inherit.Resolver, owner, below *inherit.Shape, key sheet.Key) textSetCellPair {
	var p textSetCellPair
	if own, _, ok := r.ShapeCell(owner, key); ok {
		p.own, p.hasOwn = own, true
	}
	p.inh, p.hasInh = r.StyleCell(below, key)
	return p
}

// textSetChar builds the shown character format of one local row.
func textSetChar(r *inherit.Resolver, owner, below *inherit.Shape, row sheet.Key) text.CharFormat {
	var f text.CharFormat
	if p := textSetPair(r, owner, below, row.WithCell("Style")); p.hasOwn {
		if n, ok := vsd.Number(p.own.V); ok {
			inhNum := 0
			if p.hasInh {
				if m, ok := vsd.Number(p.inh.V); ok {
					inhNum = int(m)
				}
			}
			ownInt := int(n)
			f.Bold = textSetOnOff(ownInt&1 != 0, inhNum&1 != 0)
			f.Italic = textSetOnOff(ownInt&2 != 0, inhNum&2 != 0)
			f.Underline = textSetOnOff(ownInt&4 != 0, inhNum&4 != 0)
		}
	}
	if p := textSetPair(r, owner, below, row.WithCell("Strikethru")); p.hasOwn {
		if on, ok := textSetBool(p.own.V); ok {
			inhOn := false
			if p.hasInh {
				inhOn = textSetIsOn(p.inh.V)
			}
			f.Strike = textSetOnOff(on, inhOn)
		}
	}
	if p := textSetPair(r, owner, below, row.WithCell("Size")); p.hasOwn {
		f.Size = textSetShown(p.own, p.inh, p.hasInh, textSetPoints)
	}
	if p := textSetPair(r, owner, below, row.WithCell("Color")); p.hasOwn {
		if hex, ok := r.Doc().Color(p.own.V); ok {
			match := false
			if p.hasInh {
				if inhHex, ok := r.Doc().Color(p.inh.V); ok && inhHex == hex {
					match = true
				}
			}
			if !match {
				f.Color = hex
			}
		}
	}
	if p := textSetPair(r, owner, below, row.WithCell("Font")); p.hasOwn {
		if p.own.V != "" && p.own.V != vsd.ValueThemed && !strings.Contains(p.own.V, ";") && !(p.hasInh && p.own.V == p.inh.V) {
			f.Font = p.own.V
		}
	}
	return f
}

// textSetPara builds the shown paragraph format of one local row.
func textSetPara(r *inherit.Resolver, owner, below *inherit.Shape, row sheet.Key) text.ParaFormat {
	var f text.ParaFormat
	if p := textSetPair(r, owner, below, row.WithCell("HorzAlign")); p.hasOwn {
		f.Align = textSetAlign(p.own, p.inh, p.hasInh)
	}
	if p := textSetPair(r, owner, below, row.WithCell("Bullet")); p.hasOwn {
		if textSetIsOn(p.own.V) && !(p.hasInh && textSetIsOn(p.inh.V) == textSetIsOn(p.own.V)) {
			f.Bullet = true
		}
	}
	if p := textSetPair(r, owner, below, row.WithCell("BulletStr")); p.hasOwn {
		if !p.hasInh || p.own.V != p.inh.V {
			f.BulletChar = p.own.V
		}
	}
	type length struct {
		cell string
		set  *string
	}
	for _, l := range []length{
		{"IndLeft", &f.MarginLeft}, {"IndRight", &f.MarginRight}, {"IndFirst", &f.Indent},
		{"SpBefore", &f.SpaceBefore}, {"SpAfter", &f.SpaceAfter},
	} {
		if p := textSetPair(r, owner, below, row.WithCell(l.cell)); p.hasOwn {
			*l.set = textSetShown(p.own, p.inh, p.hasInh, textSetLength)
		}
	}
	if p := textSetPair(r, owner, below, row.WithCell("SpLine")); p.hasOwn {
		f.LineHeight = textSetShown(p.own, p.inh, p.hasInh, textSetLineHeight)
	}
	return f
}

// textSetOnOff returns the shown form of a bit: "on" only locally, "off"
// only when the inherited one sets it, "" when they agree.
func textSetOnOff(own, inh bool) string {
	if own && !inh {
		return "on"
	}
	if !own && inh {
		return "off"
	}
	return ""
}

// textSetBool parses a stored boolean V: a Visio boolean spelling, or
// a number other than zero.
func textSetBool(v string) (bool, bool) {
	if b, ok := vsd.Bool(v); ok {
		return b, true
	}
	n, ok := vsd.Number(v)
	if !ok {
		return false, false
	}
	return n != 0, true
}

// textSetIsOn reports whether a stored V is set.
func textSetIsOn(v string) bool {
	on, ok := textSetBool(v)
	return ok && on
}

// textSetShown returns own's value as show spells it, or "" when own
// is not a number or shows as the inherited one does.
func textSetShown(own, inh sheet.Cell, inhOK bool, show func(float64) string) string {
	ownNum, ownOK := vsd.Number(own.V)
	if !ownOK {
		return ""
	}
	shown := show(ownNum)
	if !inhOK {
		return shown
	}
	inhNum, inhOK2 := vsd.Number(inh.V)
	if !inhOK2 || show(inhNum) != shown {
		return shown
	}
	return ""
}

// textSetAlign returns own's HorzAlign as shown, or "" when it is not
// 0 to 3 or stores the inherited number.
func textSetAlign(own, inh sheet.Cell, inhOK bool) string {
	n, ok := vsd.Number(own.V)
	if !ok || n != float64(int(n)) {
		return ""
	}
	if inhOK {
		if m, ok := vsd.Number(inh.V); ok && m == n {
			return ""
		}
	}
	switch int(n) {
	case 0:
		return "left"
	case 1:
		return "center"
	case 2:
		return "right"
	case 3:
		return "justify"
	}
	return ""
}

// textSetPoints returns inches in points, as Size shows it.
func textSetPoints(n float64) string {
	return geom.FormatNum(n * vsd.PointsPerInch)
}

// textSetLength returns inches in points with the unit, as indents
// and spacings show it.
func textSetLength(n float64) string {
	return geom.FormatNum(n*vsd.PointsPerInch) + "pt"
}

// textSetLineHeight returns a SpLine value as shown: a negative value
// as a percentage, otherwise in points.
func textSetLineHeight(n float64) string {
	if n >= 0 {
		return textSetLength(n)
	}
	return geom.FormatNum(-n*100) + "%"
}

// textSetKeepRows returns body with each run and paragraph pointed at
// a Character or Paragraph row the shape already shows with the
// html's format for it (st.form, the lowest such IX), and true when
// every one has such a row: text.set then writes only the Text and
// every row and cell stays as stored (a words-only change keeps the
// format; ruling B90). A plain run or paragraph may also take no
// marker when the shape shows nothing for row 0. It reports false when
// some format has no such row, and the caller writes the rows.
func textSetKeepRows(st *textShape, body text.Body, formats text.Formats) (text.Body, bool) {
	charRow := func(cf text.CharFormat) (int, bool) {
		for _, ix := range slices.Sorted(maps.Keys(st.form.Char)) {
			if st.form.Char[ix] == cf {
				return ix, true
			}
		}
		if _, ok := st.form.Char[0]; !ok && cf == (text.CharFormat{}) {
			return -1, true
		}
		return 0, false
	}
	paraRow := func(pf text.ParaFormat) (int, bool) {
		for _, ix := range slices.Sorted(maps.Keys(st.form.Para)) {
			if st.form.Para[ix] == pf {
				return ix, true
			}
		}
		if _, ok := st.form.Para[0]; !ok && pf == (text.ParaFormat{}) {
			return -1, true
		}
		return 0, false
	}
	out := text.Body{Terminated: body.Terminated, Paras: make([]text.Para, len(body.Paras))}
	for i, p := range body.Paras {
		pp, ok := paraRow(formats.Para[max(p.PP, 0)])
		if !ok {
			return text.Body{}, false
		}
		np := text.Para{PP: pp, Runs: make([]text.Run, len(p.Runs))}
		for j, r := range p.Runs {
			cp, ok := charRow(formats.Char[max(r.CP, 0)])
			if !ok {
				return text.Body{}, false
			}
			r.CP = cp
			np.Runs[j] = r
		}
		out.Paras[i] = np
	}
	return out, true
}

// textSetFilter returns the formats text.set writes for the html's
// formats in (renumbered): the effective format is what the html says,
// a field it leaves out meaning the text style's value (ruling B90;
// Visio unconfirmed). For each field of each row the wanted value is
// compared with what the shape shows there without a local cell
// (textBase: its master shape's row, then the styles): equal, the
// field is cleared and the writer keeps the cell in its inherited
// form; different, the field holds the wanted value, the html's form
// for a stated field and the style's stored value (emit.Stored) for an
// unstated one. Style is written as the value without a local cell
// with bits 1, 2 and 4 as wanted. A field the html leaves out that the
// style chain has no value for while the shape has one from its master
// is an error naming the field.
func textSetFilter(st *textShape, in text.Formats) (text.Formats, error) {
	w := textSetWriter{st: st, base: textBase(st.res, st.shape), style: st.res.StyleBase(st.shape)}
	out := text.Formats{}
	if len(in.Char) > 0 {
		out.Char = make(map[int]text.CharFormat, len(in.Char))
		for ix, cf := range in.Char {
			f, err := w.char(ix, cf)
			if err != nil {
				return text.Formats{}, err
			}
			out.Char[ix] = f
		}
	}
	if len(in.Para) > 0 {
		out.Para = make(map[int]text.ParaFormat, len(in.Para))
		for ix, pf := range in.Para {
			f, err := w.para(ix, pf)
			if err != nil {
				return text.Formats{}, err
			}
			out.Para[ix] = f
		}
	}
	return out, nil
}

// textSetWriter holds what textSetFilter compares a row's fields with:
// the values without a local cell (base) and the shape's text style
// chain (style, its inherit.Resolver.StyleBase).
type textSetWriter struct {
	st    *textShape
	base  emit.Base
	style inherit.Shape
}

// textSetNoStyle is the error for a field the html leaves out whose
// text style has no value: name is the field as the detail names it.
func textSetNoStyle(name string) error {
	e := cli.Errorf(cli.CodeInvalidOperation, "html", "a format the html leaves out is the text style's, and the text's style gives no %s", name)
	e.Detail = "the text's style gives no " + name + "; state one"
	return e
}

// styleValue returns the text style chain's stored value of cell in
// row ix of section (inherit.Resolver.StyleCell).
func (w *textSetWriter) styleValue(section string, ix int, cell string) (string, bool) {
	c, ok := w.st.res.StyleCell(&w.style, sheet.IndexedRowCell(section, -1, ix, cell))
	return c.V, ok
}

// decide returns the value field holds for cell of row ix: stated is
// the html's value ("" when left out) and statedNorm its normal form;
// norm puts a stored value in the same form. It returns "" when the
// wanted value equals the one without a local cell, stated when a
// stated value differs, and the style's value as emit.Stored when an
// unstated one does; name is the field for textSetNoStyle.
func (w *textSetWriter) decide(section string, ix int, cell, name, stated, statedNorm string, norm func(string) string) (string, error) {
	baseV, baseOK := w.base(section, ix, cell)
	want, out := statedNorm, stated
	if stated == "" {
		styleV, ok := w.styleValue(section, ix, cell)
		if !ok {
			if baseOK {
				return "", textSetNoStyle(name)
			}
			return "", nil
		}
		want, out = norm(styleV), emit.Stored(styleV)
	}
	if baseOK && norm(baseV) == want {
		return "", nil
	}
	return out, nil
}

// textSetStyleBits returns a stored Style value's bits, 0 when absent
// or not a number (Visio's default).
func textSetStyleBits(v string, ok bool) int {
	if !ok {
		return 0
	}
	n, ok := vsd.Number(v)
	if !ok {
		return 0
	}
	return int(n)
}

// textSetOn returns "on" when bit is set in bits, else "off".
func textSetOn(bits, bit int) string {
	if bits&bit != 0 {
		return "on"
	}
	return "off"
}

// char decides the cells of Character row ix for the html's cf.
func (w *textSetWriter) char(ix int, cf text.CharFormat) (text.CharFormat, error) {
	sec := vsd.SectionCharacter
	var out text.CharFormat
	without := textSetStyleBits(w.base(sec, ix, "Style"))
	styleBits := textSetStyleBits(w.styleValue(sec, ix, "Style"))
	want := without
	for _, b := range [...]struct {
		v   string
		bit int
	}{{cf.Bold, 1}, {cf.Italic, 2}, {cf.Underline, 4}} {
		on := styleBits&b.bit != 0
		if b.v != "" {
			on = b.v == "on"
		}
		want = textSetBit(want, b.bit, on)
	}
	if want != without {
		out.Bold, out.Italic, out.Underline = textSetOn(want, 1), textSetOn(want, 2), textSetOn(want, 4)
	}
	var err error
	if out.Size, err = w.decide(sec, ix, "Size", "font size", cf.Size, textSetSizeNorm(cf.Size), textSetStoredPoints); err != nil {
		return out, err
	}
	colorNorm := func(v string) string {
		if hex, ok := w.st.res.Doc().Color(v); ok {
			return hex
		}
		return v
	}
	statedColor := ""
	if hex, ok := vsd.Color(cf.Color); ok {
		statedColor = hex
	}
	if out.Color, err = w.decide(sec, ix, "Color", "font colour", cf.Color, statedColor, colorNorm); err != nil {
		return out, err
	}
	if out.Font, err = w.decide(sec, ix, "Font", "font", cf.Font, cf.Font, func(v string) string { return v }); err != nil {
		return out, err
	}
	out.Strike = w.flag(sec, ix, "Strikethru", cf.Strike)
	return out, nil
}

// flag decides a cell that is 0 when no sheet stores it (Strikethru):
// stated "on" or "off", else the style's; it returns the wanted
// "on"/"off" where it differs from the value without a local cell,
// else "".
func (w *textSetWriter) flag(section string, ix int, cell, stated string) string {
	baseV, baseOK := w.base(section, ix, cell)
	have := baseOK && textSetIsOn(baseV)
	want := stated == "on"
	if stated == "" {
		styleV, ok := w.styleValue(section, ix, cell)
		want = ok && textSetIsOn(styleV)
	}
	if want == have {
		return ""
	}
	if want {
		return "on"
	}
	return "off"
}

// para decides the cells of Paragraph row ix for the html's pf.
func (w *textSetWriter) para(ix int, pf text.ParaFormat) (text.ParaFormat, error) {
	sec := vsd.SectionParagraph
	var out text.ParaFormat
	var err error
	if out.Align, err = w.decide(sec, ix, "HorzAlign", "alignment", pf.Align, textSetAlignCode(pf.Align), textSetStoredNumber); err != nil {
		return out, err
	}
	stated := ""
	if pf.Bullet {
		stated = "on"
	}
	switch w.flag(sec, ix, "Bullet", stated) {
	case "on":
		out.Bullet = true
	case "off":
		out.BulletOff = true
	}
	if out.BulletChar, err = w.decide(sec, ix, "BulletStr", "bullet character", pf.BulletChar, pf.BulletChar, func(v string) string { return v }); err != nil {
		return out, err
	}
	for _, l := range [...]struct {
		cell, name string
		in         string
		set        *string
	}{
		{"IndLeft", "left margin", pf.MarginLeft, &out.MarginLeft},
		{"IndRight", "right margin", pf.MarginRight, &out.MarginRight},
		{"IndFirst", "first-line indent", pf.Indent, &out.Indent},
		{"SpBefore", "space before", pf.SpaceBefore, &out.SpaceBefore},
		{"SpAfter", "space after", pf.SpaceAfter, &out.SpaceAfter},
	} {
		norm := ""
		if l.in != "" {
			norm = textSetLengthPoints(l.in)
		}
		if *l.set, err = w.decide(sec, ix, l.cell, l.name, l.in, norm, textSetStoredLength); err != nil {
			return out, err
		}
	}
	lineNorm := ""
	if pf.LineHeight != "" {
		lineNorm = textSetLineHeightPoints(pf.LineHeight)
	}
	if out.LineHeight, err = w.decide(sec, ix, "SpLine", "line height", pf.LineHeight, lineNorm, textSetStoredLineHeight); err != nil {
		return out, err
	}
	return out, nil
}

// textSetBit returns style with bit set or cleared.
func textSetBit(style, bit int, on bool) int {
	if on {
		return style | bit
	}
	return style &^ bit
}

// textSetSizeNorm returns an html font size ("12pt" or "12") in the
// form textSetStoredPoints gives a stored Size, or the value itself
// when it is not a number ("" stays "").
func textSetSizeNorm(v string) string {
	if v == "" {
		return ""
	}
	n, err := strconv.ParseFloat(strings.TrimSuffix(v, "pt"), 64)
	if err != nil {
		return v
	}
	return geom.FormatNum(n)
}

// textSetStoredPoints returns a stored Size (inches) in points as
// read shows it, or the value itself when it is not a number.
func textSetStoredPoints(v string) string {
	if n, ok := vsd.Number(v); ok {
		return textSetPoints(n)
	}
	return v
}

// textSetStoredLength returns a stored indent or spacing (inches) as
// read shows it, or the value itself when it is not a number.
func textSetStoredLength(v string) string {
	if n, ok := vsd.Number(v); ok {
		return textSetLength(n)
	}
	return v
}

// textSetStoredLineHeight returns a stored SpLine as read shows it, or
// the value itself when it is not a number.
func textSetStoredLineHeight(v string) string {
	if n, ok := vsd.Number(v); ok {
		return textSetLineHeight(n)
	}
	return v
}

// textSetStoredNumber returns a stored number in canonical form, or
// the value itself when it is not a number.
func textSetStoredNumber(v string) string {
	if n, ok := vsd.Number(v); ok {
		return geom.FormatNum(n)
	}
	return v
}

// textSetAlignCode returns the HorzAlign number of an html alignment
// ("" for none or an unknown one).
func textSetAlignCode(align string) string {
	switch align {
	case "left":
		return "0"
	case "center":
		return "1"
	case "right":
		return "2"
	case "justify":
		return "3"
	}
	return ""
}

// textSetLengthPoints returns a point length as textSetLength spells
// it, or the value itself when it is not a number.
func textSetLengthPoints(value string) string {
	n, err := strconv.ParseFloat(strings.TrimSuffix(value, "pt"), 64)
	if err != nil {
		return value
	}
	return geom.FormatNum(n) + "pt"
}

// textSetLineHeightPoints returns a line height as textSetLineHeight
// spells it, or the value itself when it is not a number.
func textSetLineHeightPoints(value string) string {
	if before, ok := strings.CutSuffix(value, "%"); ok {
		n, err := strconv.ParseFloat(before, 64)
		if err != nil {
			return value
		}
		return geom.FormatNum(n) + "%"
	}
	return textSetLengthPoints(value)
}

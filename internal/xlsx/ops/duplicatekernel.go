package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The sheet.duplicate kernels: pure, strings in and out.

// DuplicateSheetXML returns a worksheet's text (src, as edit.Sheet.Text
// gives it) as its copy stores it: every sheetView of the sheetViews
// before sheetData loses tabSelected (the copy's tab is not selected;
// the source keeps its own), sheetPr loses codeName (a code name is
// unique in a workbook; Excel gives a sheet without one a name of its
// own when it needs one), and every per-object GUID outside sheetData
// is replaced by a fresh one from guid (an ids.Source's GUID): the uid
// attributes of Excel's revision namespaces (xr:uid, xr2:uid, xr3:uid,
// on the worksheet, autoFilter, dataValidation, hyperlink,
// sparklineGroup and any other element), the id of an x14:cfRule and
// the text of an x14:id. One source GUID gets one fresh GUID, so a main
// rule's x14:id and the x14:cfRule it names still match; braces and
// their absence are kept. Other GUIDs (an ext's uri, which names the
// extension; a customSheetView's guid, which the workbook's custom view
// of the same guid owns) stay. Nothing else changes: sheetData's bytes
// are copied as they are and never scanned, so the cost is the rest of
// the sheet plus one copy. Errors: markup the tokenizer refuses.
func DuplicateSheetXML(src string, guid func() string) (string, error) {
	dataStart, dataEnd, err := sheetDataSpan(src)
	if err != nil {
		return "", err
	}
	skel := src
	if dataStart >= 0 {
		skel = src[:dataStart] + src[dataEnd:]
	}
	v := &dupVisitor{src: skel, dataAt: dataStart, guids: guidMap{next: guid}}
	if dataStart < 0 {
		v.dataAt = len(skel) + 1
	}
	if err := tree.ScanString(skel, v); err != nil {
		return "", err
	}
	if dataStart >= 0 {
		for k := range v.edits {
			if v.edits[k].Start >= dataStart {
				v.edits[k].Start += dataEnd - dataStart
				v.edits[k].End += dataEnd - dataStart
			}
		}
	}
	return xmlscan.Apply(src, v.edits)
}

// sheetDataSpan returns the byte span of the worksheet's sheetData
// element in src (a child of the root, by local name), or -1, -1 when
// it has none. The walk reads only the root's start tag and skips each
// child whole. Errors: markup xmlscan cannot lex, and an element that
// does not close.
func sheetDataSpan(src string) (start, end int, err error) {
	depth := 0
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return 0, 0, err
		}
		i = t.End
		switch t.Kind {
		case xmlscan.StartTag:
			if depth == 0 {
				depth++
				continue
			}
		case xmlscan.EmptyTag:
			if depth == 0 {
				return -1, -1, nil
			}
		case xmlscan.EndTag:
			return -1, -1, nil
		default:
			continue
		}
		_, end, err := xmlscan.ElementEnd(src, t)
		if err != nil {
			return 0, 0, err
		}
		if t.Local(src) == "sheetData" {
			return t.Start, end, nil
		}
		i = end
	}
	return -1, -1, nil
}

// dupVisitor is DuplicateSheetXML's tree.Scan visitor over the sheet
// without its sheetData: it collects the tag and text edits the copy
// needs, at offsets of src.
type dupVisitor struct {
	src    string
	dataAt int // where sheetData was: views and sheetPr only before it
	ns     tree.NSStack
	path   []string // local names of the open elements
	inID   bool     // inside an x14:id
	guids  guidMap
	edits  []xmlscan.Edit
}

// Start edits element n's start tag when it carries a codeName or
// tabSelected to drop or a GUID to replace, and notes an x14:id.
func (v *dupVisitor) Start(n *tree.Node) error {
	v.ns.Push(n)
	local := n.Local()
	space := v.ns.Space(n)
	depth := len(v.path)
	v.path = append(v.path, local)
	at, _, _ := n.Span()
	var ae []xmlscan.AttrEdit
	if at < v.dataAt {
		if _, ok := n.Attr("codeName"); ok && depth == 1 && local == "sheetPr" {
			ae = append(ae, xmlscan.AttrEdit{Name: "codeName", Remove: true})
		}
		if _, ok := n.Attr("tabSelected"); ok && depth == 2 && local == "sheetView" && v.path[1] == "sheetViews" {
			ae = append(ae, xmlscan.AttrEdit{Name: "tabSelected", Remove: true})
		}
	}
	cfRule := space == sml.NSX14 && local == "cfRule"
	for _, a := range n.Attrs() {
		prefix, name, qualified := strings.Cut(a.Name, ":")
		switch {
		case a.Name == "xmlns" || prefix == "xmlns":
			continue
		case qualified && name == "uid":
			if uri, ok := v.ns.Lookup(prefix); !ok || !sml.IsRevision(uri) {
				continue
			}
		case cfRule && a.Name == "id":
		default:
			continue
		}
		if g, ok := v.guids.fresh(a.Value); ok {
			ae = append(ae, xmlscan.AttrEdit{Name: a.Name, Value: g})
		}
	}
	v.inID = space == sml.NSX14 && local == "id"
	if len(ae) == 0 {
		return nil
	}
	t, err := xmlscan.Next(v.src, at)
	if err != nil {
		return err
	}
	tag, err := xmlscan.EditTag(v.src, t, ae...)
	if err != nil {
		return err
	}
	v.edits = append(v.edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: tag})
	return nil
}

// End closes element n.
func (v *dupVisitor) End(*tree.Node) error {
	v.ns.Pop()
	v.path = v.path[:len(v.path)-1]
	v.inID = false
	return nil
}

// Leaf replaces the GUID an x14:id holds (its text, spaces around it
// kept).
func (v *dupVisitor) Leaf(n *tree.Node) error {
	if !v.inID || n.Kind() != tree.TextNode {
		return nil
	}
	s, e, ok := n.Span()
	if !ok {
		return nil
	}
	raw := v.src[s:e]
	core := strings.TrimSpace(raw)
	g, ok := v.guids.fresh(core)
	if !ok {
		return nil
	}
	lead := strings.Index(raw, core)
	v.edits = append(v.edits, xmlscan.Edit{Start: s + lead, End: s + lead + len(core), Text: g})
	return nil
}

// guidMap gives each GUID of a copied sheet one fresh GUID from next,
// so that references between two copied objects stay paired.
type guidMap struct {
	next func() string
	m    map[string]string
}

// fresh returns the fresh GUID for old, in old's form (braced or bare),
// and false when old is not a GUID (8-4-4-4-12 hex digits, optionally
// in braces), which stays as it is. Case does not tell GUIDs apart.
func (g *guidMap) fresh(old string) (string, bool) {
	core, braced := old, false
	if len(old) == 38 && old[0] == '{' && old[37] == '}' {
		core, braced = old[1:37], true
	}
	if !isGUID(core) {
		return "", false
	}
	key := ascii.Lower(core)
	n, ok := g.m[key]
	if !ok {
		n = strings.Trim(g.next(), "{}")
		if g.m == nil {
			g.m = map[string]string{}
		}
		g.m[key] = n
	}
	if braced {
		return "{" + n + "}", true
	}
	return n, true
}

// isGUID reports whether s is a GUID's 36 characters: hex digits in
// groups of 8, 4, 4, 4 and 12, joined by hyphens.
func isGUID(s string) bool {
	if len(s) != 36 {
		return false
	}
	for i, r := range s {
		switch i {
		case 8, 13, 18, 23:
			if r != '-' {
				return false
			}
		default:
			if !ascii.IsHex(r) {
				return false
			}
		}
	}
	return true
}

// DuplicateNameText returns the formula of a sheet-scoped defined name
// of sheet from as its copy on sheet to stores it: every reference
// qualified by from alone (Budget!A1, 'Budget'!$A$1:$C$9, Budget!Name)
// names to instead, so that the copy's print area, filter range and
// other names point at the copy, as Excel copies them. A 3-D span
// (Jan:Budget!A1), a reference to another workbook and text in strings
// stay as they are. ok is false when text does not lex cleanly
// (formula.Validate) and names from in its bytes, and when the rewrite
// would not read back as the same references (the caller refuses);
// text that does not lex and does not name from is returned as it is.
func DuplicateNameText(text, from, to string) (string, bool) {
	if formula.Validate(text) != nil {
		if nameInBytes(text, from) {
			return "", false
		}
		return text, true
	}
	toks := formula.Lex(text)
	var b strings.Builder
	changed := 0
	for _, t := range toks {
		if t.Kind == formula.Ref || t.Kind == formula.Name || t.Kind == formula.Func {
			p, rest, ok := formula.SplitQualified(t.Text)
			if ok && p.HasSheet() && !p.HasBook && !p.ThreeD() && strings.EqualFold(p.First, from) {
				b.WriteString(formula.SheetPrefix(to, ""))
				b.WriteString(rest)
				changed++
				continue
			}
		}
		b.WriteString(t.Text)
	}
	if changed == 0 {
		return text, true
	}
	out := b.String()
	// The rewrite must lex into the same tokens, the renamed ones now
	// qualified by to alone.
	again := formula.Lex(out)
	if formula.Validate(out) != nil || len(again) != len(toks) {
		return "", false
	}
	for k, t := range again {
		if t.Kind != toks[k].Kind {
			return "", false
		}
	}
	return out, true
}

package ops

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// The rename guard kernel (chunk K15): pure.

// RenameParts are the texts RenameGuard reads (the glue fills them with
// Workspace.PartText): every chart, chartEx, pivot cache definition,
// external link, drawing, form control (ctrlProp) and VML part of the
// workbook. A drawing's hyperlinks are not guarded: the rename rewrites
// them (RenameDrawingLinks).
type RenameParts struct {
	Charts, ChartExs, PivotCaches, ExternalLinks []string
	Drawings, CtrlProps, VMLs                    []string
}

// RenameGuard refuses renaming sheet old when a construct on
// renameRefuses names it: a chart's <c:f> or a chartEx's <cx:f> whose
// formula references old (namesSheet); a pivot cache whose
// worksheetSource@sheet, or whose rangeSet@sheet in this workbook, is old; an external link whose sheetNames list
// old; a drawing shape's textlink, a form control's fmlaLink, fmlaRange, fmlaGroup or fmlaTxbx (ctrlProp
// attributes, or the x:Fmla* elements of a legacy VML control) that
// references old. Each refusal is a Rejection, operation_failed at at,
// detail naming the construct and its part. A part that does not scan
// refuses too (what it names is unknown). Nothing naming old is
// never a refusal.
func RenameGuard(p RenameParts, old string) error {
	refuse := func(detail string) error {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet rename refused", Detail: detail}
	}
	for _, group := range []struct {
		parts       []string
		kind, label string
	}{
		{p.Charts, "chart", "chart"}, {p.ChartExs, "chart", "chartEx"},
		{p.PivotCaches, "pivot cache", "pivot cache"}, {p.ExternalLinks, "external link", "external link"},
		{p.Drawings, "drawing", "drawing (a shape's text link)"},
		{p.CtrlProps, "form control", "form control (ctrlProp)"},
	} {
		for i, src := range group.parts {
			v := &renameGuardVisitor{kind: group.kind, old: old}
			if err := tree.ScanString(src, v); err != nil {
				return refuse(fmt.Sprintf("%s part %d cannot be read, so whether it names sheet %q is unknown", group.label, i+1, old))
			}
			if v.found {
				return refuse(fmt.Sprintf("%s part %d names sheet %q", group.label, i+1, old))
			}
		}
	}
	for i, src := range p.VMLs {
		found, err := vmlNamesSheet(src, old)
		if err != nil {
			return refuse(fmt.Sprintf("legacy form control (VML) part %d cannot be read, so whether it names sheet %q is unknown", i+1, old))
		}
		if found {
			return refuse(fmt.Sprintf("legacy form control (VML) part %d names sheet %q", i+1, old))
		}
	}
	return nil
}

// vmlNamesSheet reports whether a VML part's x:Fmla* elements (the
// formulas of a legacy form control: FmlaLink, FmlaRange, FmlaGroup,
// FmlaTxbx, FmlaMacro) reference sheet old. VML as Excel writes it is
// not well-formed XML (unclosed <br>), so it is walked as xmlscan
// tokens, not as a tree: the text right after a Fmla* start tag is the
// formula.
func vmlNamesSheet(src, old string) (bool, error) {
	fmla := false
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return false, err
		}
		switch t.Kind {
		case xmlscan.StartTag:
			fmla = strings.HasPrefix(t.Local(src), "Fmla")
		case xmlscan.Text:
			if fmla && namesSheet(xmlscan.DecodeText(src[t.Start:t.End]), old) {
				return true, nil
			}
			fmla = false
		default:
			fmla = false
		}
		i = t.End
	}
	return false, nil
}

// namesSheet reports whether formula text f references sheet old
// (ignoring case) in a reference, a name or a function prefix of this
// workbook, either end of a 3-D span included.
func namesSheet(f, old string) bool {
	for _, token := range formula.Lex(f) {
		if token.Kind != formula.Ref && token.Kind != formula.Name && token.Kind != formula.Func {
			continue
		}
		prefix, _, ok := formula.SplitQualified(token.Text)
		if ok && !prefix.HasBook && (strings.EqualFold(prefix.First, old) || prefix.Last != "" && strings.EqualFold(prefix.Last, old)) {
			return true
		}
	}
	return false
}

// formControlAttrs are the formControlPr attributes that hold formulas.
var formControlAttrs = []string{"fmlaLink", "fmlaRange", "fmlaGroup", "fmlaTxbx"}

// renameGuardVisitor scans one part of a RenameGuard group (kind says
// which) for a construct naming sheet old.
type renameGuardVisitor struct {
	kind, old                       string
	depth, formulaDepth, namesDepth int
	text                            strings.Builder
	found                           bool
	ns                              tree.NSStack
}

// Start tracks nesting and notes references to the old sheet name.
func (v *renameGuardVisitor) Start(n *tree.Node) error {
	v.depth++
	v.ns.Push(n)
	switch v.kind {
	case "chart":
		if (n.Local() == "f" || n.Local() == "sqref") && v.formulaDepth == 0 {
			v.formulaDepth = v.depth
			v.text.Reset()
		}
	case "pivot cache":
		if pivotSource(&v.ns, n) {
			value, ok := n.Attr("sheet")
			v.found = v.found || ok && strings.EqualFold(value, v.old)
		}
	case "drawing":
		if value, ok := n.Attr("textlink"); ok && n.Local() == "sp" {
			v.found = v.found || namesSheet(value, v.old)
		}
	case "form control":
		if n.Local() == "formControlPr" {
			for _, a := range formControlAttrs {
				value, ok := n.Attr(a)
				v.found = v.found || ok && namesSheet(value, v.old)
			}
		}
	case "external link":
		if n.Local() == "sheetNames" {
			v.namesDepth = v.depth
		} else if v.namesDepth > 0 && n.Local() == "sheetName" {
			value, ok := n.Attr("val")
			v.found = v.found || ok && strings.EqualFold(value, v.old)
		}
	}
	return nil
}

// pivotSource reports whether n names a pivot cache's source by sheet or
// name: a worksheetSource, or a consolidation's rangeSet in this
// workbook (one with a relationship is in another).
func pivotSource(ns *tree.NSStack, n *tree.Node) bool {
	return n.Local() == "worksheetSource" || n.Local() == "rangeSet" && linkRID(ns, n) == ""
}

// End checks completed chart formulas for the old sheet name and unwinds nesting.
func (v *renameGuardVisitor) End(_ *tree.Node) error {
	if v.formulaDepth == v.depth {
		v.found = v.found || namesSheet(v.text.String(), v.old)
		v.formulaDepth = 0
	}
	if v.namesDepth == v.depth {
		v.namesDepth = 0
	}
	v.depth--
	v.ns.Pop()
	return nil
}

// Leaf appends text inside a chart formula to the visitor's buffer.
func (v *renameGuardVisitor) Leaf(n *tree.Node) error {
	if v.formulaDepth > 0 {
		v.text.WriteString(n.Data())
	}
	return nil
}

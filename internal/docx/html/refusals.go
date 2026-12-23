package html

import (
	"github.com/jhnoel/documentdriver/internal/htmlx"
)

// tableAttrErr refuses HTML's table formatting attribute attr on element
// tag in document HTML, naming the style property or operation that does
// what it asks.
func tableAttrErr(tag, attr string) error {
	return errorf("unsupported table formatting attribute %s on <%s>: %s", attr, tag, tableAttrInstead(tag, attr))
}

// tableAttrInstead says what to write for table formatting attribute attr
// on element tag.
func tableAttrInstead(tag, attr string) string {
	cell := tag == "td" || tag == "th"
	switch attr {
	case "style":
		return "write the style on each <tr>, <td> or <th>"
	case "class":
		if tag == "table" {
			return "a table style is set by table.format style"
		}
		return "write class on the paragraphs in the cells"
	case "border", "rules", "frame":
		return "write border:0.5pt solid #000000 in the style of the <table> (table.format borders) or of each <td> or <th> (cell.format borders)"
	case "cellpadding":
		return "write padding in the style of the <table> (table.format padding)"
	case "cellspacing":
		return "write border-collapse:separate;border-spacing:2pt in the style of the <table> (table.format cell_spacing)"
	case "width":
		return "write width in the style of the <table> (table.format width) or of the <td> or <th> (cell.format width)"
	case "height":
		return "write height in the style of the <tr> (row.format height)"
	case "align":
		if tag == "table" {
			return "write margin-left and margin-right in its style: auto auto (center), auto 0 (right) or 0 auto (left) (table.format alignment)"
		}
		if cell {
			return "write text-align in its style (paragraph.format alignment)"
		}
		return "write text-align in the style of each <td> or <th> (paragraph.format alignment)"
	case "valign":
		return "write vertical-align in the style of each <td> or <th> (cell.format vertical_alignment)"
	}
	// bgcolor and background.
	return "write background-color in the style of the <table> or of each <td> or <th> (cell.format fill)"
}

// StyleRefusals are the refusals of every style property and table
// attribute of document HTML input, in document order, each kind of
// fault once for an element; table gives those of the style of a table,
// row or cell element. Input that does not parse has none.
func StyleRefusals(input string, table func(tag, css string) []error) []error {
	root, err := parseHTML(input, true)
	if err != nil {
		return nil
	}
	r := refusals{table: table, seen: map[string]bool{}}
	r.node(root)
	return r.out
}

// refusals gathers the refusals of a tree.
type refusals struct {
	table func(tag, css string) []error
	seen  map[string]bool // element and message
	out   []error
}

// add keeps the refusals of element tag not kept yet.
func (r *refusals) add(tag string, errs ...error) {
	for _, err := range errs {
		key := tag + "\x00" + err.Error()
		if r.seen[key] {
			continue
		}
		r.seen[key] = true
		r.out = append(r.out, err)
	}
}

// node adds the refusals of n and of what is in it. The parser bounds the
// depth.
func (r *refusals) node(n *htmlx.Node) {
	if n.Tag == "head" || n.Tag == "opaque" {
		return // not content the lowering styles
	}
	styled := oneOf(n.Tag, "table", "tr", "td", "th")
	if styled || oneOf(n.Tag, "tbody", "thead", "tfoot") {
		for _, a := range n.Attrs {
			if oneOf(a.Name, tableFormattingAttrs...) && (a.Name != "style" || !styled) {
				r.add(n.Tag, tableAttrErr(n.Tag, a.Name))
			}
		}
	}
	if css, ok := n.Attr("style"); ok {
		switch {
		case styled:
			r.add(n.Tag, r.table(n.Tag, css)...)
		case isParagraphTag(n.Tag):
			r.add(n.Tag, eachDecl(css, paragraphStyleErr)...)
		case takesRunStyle(n):
			r.add(n.Tag, eachDecl(css, runStyleErr)...)
		}
	}
	for _, c := range n.Kids {
		r.node(c)
	}
}

// eachDecl is what check refuses of each declaration of css by itself, or
// the refusal of css as a whole when it does not parse.
func eachDecl(css string, check func(css string) error) []error {
	decls, err := Declarations(css)
	if err != nil {
		return []error{err}
	}
	var errs []error
	for _, d := range decls {
		if err := check(d.Name + ":" + d.Value); err != nil {
			errs = append(errs, err)
		}
	}
	return errs
}

// runStyleErr is the refusal of text style css.
func runStyleErr(css string) error {
	_, err := ApplyInlineCSS(Fmt{}, css)
	return err
}

// paragraphStyleErr is the refusal of css as a paragraph's style, its
// text formatting included.
func paragraphStyleErr(css string) error {
	if _, err := ParagraphProperties(css); err != nil {
		return err
	}
	decls, err := Declarations(css)
	if err != nil {
		return err
	}
	if run := paragraphRunCSS(decls); run != "" {
		return runStyleErr(run)
	}
	return nil
}

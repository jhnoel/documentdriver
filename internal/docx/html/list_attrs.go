package html

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/htmlx"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
)

// List attributes read writes (ruling B14): data-list names the numbering
// definition a list belongs to, data-level the level in it and
// data-format its number format when type cannot say it. They are
// lowered onto the list's paragraphs for the list builder; a value that
// cannot be built is refused at the attribute (AttrError).

// maxListLevel is the last level of a numbering definition (w:ilvl 0..8).
const maxListLevel = 8

// listAttributes completes li, a list element n's list (its id, format
// and start set) with its level, data-list, data-format and whether its
// start was given.
func (l *lower) listAttributes(n *htmlx.Node, li list) (list, error) {
	if len(l.lists) > 0 {
		li.level = l.lists[len(l.lists)-1].level + 1
	}
	if v, ok := n.Attr("data-level"); ok {
		lv, ok := parseU32(v)
		if !ok || lv > maxListLevel {
			return list{}, &AttrError{Attr: "data-level", Msg: strconv.Quote(v) + " is not a list level: data-level is a whole number from 0 to 8 (a list has nine levels)"}
		}
		li.level = int(lv)
	}
	if v, ok := n.Attr("data-format"); ok {
		f, err := listFormat(n, li.format, v)
		if err != nil {
			return list{}, err
		}
		li.format = f
	}
	if v, ok := n.Attr("data-list"); ok {
		li.key = Some(v)
	}
	_, li.startSet = n.Attr("start")
	return li, nil
}

// listFormat is the number format of list element n, whose tag and type
// give format, with data-format v: a format of w:ST_NumberFormat, on an
// <ol> other than bullet, agreeing with a type other than "1".
func listFormat(n *htmlx.Node, format, v string) (string, error) {
	fail := func(msg string) error { return &AttrError{Attr: "data-format", Msg: strconv.Quote(v) + " " + msg} }
	switch {
	case n.Tag == "ul" && v != "bullet":
		return "", fail("is a number format, for an <ol>: a <ul> is bulleted")
	case n.Tag == "ul":
		return format, nil
	case v == "bullet":
		return "", fail("is not a number format: a bulleted list is a <ul>")
	}
	st, _ := schema.SimpleType("w:ST_NumberFormat")
	if !slices.Contains(st.Enum, v) {
		return "", fail("is not a number format of WordprocessingML (w:ST_NumberFormat)")
	}
	if t, ok := n.Attr("type"); ok && t != "1" && v != format {
		return "", fail("disagrees with type=" + strconv.Quote(t) + " (" + format + "): give one of them")
	}
	return v, nil
}

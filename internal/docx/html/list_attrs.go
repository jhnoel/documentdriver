package html

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/htmlx"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// List attributes read writes (rulings B14, B18, B19): data-list names
// the numbering definition a list belongs to (its w:numId, a decimal
// from 1 to 2147483647), data-level the level in it, data-format its
// number format when type cannot say it and data-level-text the level's
// number text as stored (%n standing for level n's number). They are
// lowered onto the list's paragraphs for the list builder; a value that
// cannot be built is refused at the attribute (AttrError). data-marker
// is derived from the level text and ignored on input.

// maxListLevel is the last level of a numbering definition (w:ilvl 0..8).
const maxListLevel = 8

// listAttributes completes li, a list element n's list (its id, format
// and start set) with its level, data-list, data-format, data-level-text
// and whether its start was given.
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
		if !ListNumber(v) {
			return list{}, &AttrError{Attr: "data-list", Msg: strconv.Quote(v) + " is not a list number: data-list is the number read shows, a decimal from 1 to 2147483647 without leading zeros; leave it out for a list of its own"}
		}
		li.key = Some(v)
	}
	if v, ok := n.Attr("data-level-text"); ok {
		if err := checkLevelText(v, li.level); err != nil {
			return list{}, err
		}
		li.levelText = Some(v)
	}
	_, li.startSet = n.Attr("start")
	return li, nil
}

// ListNumber reports whether s is a list number data-list may carry: a
// w:numId as Word writes one, a decimal from 1 to 2147483647 with no
// sign and no leading zero.
func ListNumber(s string) bool {
	n, err := strconv.ParseUint(s, 10, 31)
	return err == nil && n != 0 && strconv.FormatUint(n, 10) == s
}

// checkLevelText checks data-level-text v of a list at level (0..8): XML
// characters only, and each % before a digit a level number %1..%9 no
// deeper than the list's own level (%<level+1>). A % before anything
// else is literal text, as read renders it.
func checkLevelText(v string, level int) error {
	fail := func(msg string) error { return &AttrError{Attr: "data-level-text", Msg: strconv.Quote(v) + " " + msg} }
	if !xmlscan.ValidChars(v) {
		return fail("holds a character a document cannot store")
	}
	own := "%" + strconv.Itoa(level+1)
	for i := 0; i < len(v); i++ {
		if v[i] != '%' {
			continue
		}
		j := i + 1
		for j < len(v) && '0' <= v[j] && v[j] <= '9' {
			j++
		}
		if j == i+1 {
			continue
		}
		n, err := strconv.Atoi(v[i+1 : j])
		switch {
		case err != nil || n < 1 || n > maxListLevel+1:
			return fail("names " + v[i:j] + ", which is no level: a level's number is %1 to %9")
		case n > level+1:
			return fail("names " + v[i:j] + " at level " + strconv.Itoa(level) + ": a level text shows the numbers of its own level and those above it, %1 to " + own)
		}
		i = j - 1
	}
	return nil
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

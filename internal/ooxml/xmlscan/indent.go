package xmlscan

import "strings"

// indentDeepest is the last level that is indented further: deeply nested
// source must not become mostly blanks.
const indentDeepest = 32

// Indent returns src with every element, comment and processing
// instruction on a line of its own, two blanks further in for each level.
// An element that holds no element, or holds character data of its own,
// or says xml:space="preserve", is copied as it is: a blank in it may
// count. Source that Next cannot read is returned as it is.
func Indent(src string) string {
	whole, ok := asWritten(src)
	if !ok {
		return src
	}
	var b strings.Builder
	b.Grow(len(src) + len(src)/4)
	depth, element, inside := 0, 0, 0
	line := func(level int, text string) {
		if s := b.String(); s != "" && s != BOM {
			b.WriteByte('\n')
		}
		b.WriteString(strings.Repeat("  ", min(level, indentDeepest)))
		b.WriteString(text)
	}
	for i := 0; i < len(src); {
		t, err := Next(src, i)
		if err != nil {
			return src
		}
		i = t.End
		text := src[t.Start:t.End]
		copied := inside > 0
		switch t.Kind {
		case StartTag:
			if copied || whole[element] {
				inside++
			}
			element++
			if !copied {
				line(depth, text)
			}
			depth++
		case EndTag:
			depth--
			if copied {
				inside--
			} else {
				line(depth, text)
			}
		case Text:
			if !copied && !blank(text) {
				b.WriteString(text)
			}
		default:
			if !copied {
				line(depth, text)
			}
		}
		if copied {
			b.WriteString(text)
		}
	}
	return b.String()
}

// asWritten says of each start tag of src, in order, whether Indent copies
// its element as it is; ok is false when src is not well formed.
func asWritten(src string) (whole []bool, ok bool) {
	var holds, keeps []bool // an element; character data, or its blanks
	var open []int
	for i := 0; i < len(src); {
		t, err := Next(src, i)
		if err != nil {
			return nil, false
		}
		i = t.End
		if len(open) > 0 {
			in := open[len(open)-1]
			holds[in] = holds[in] || t.IsElement()
			keeps[in] = keeps[in] || t.Kind == CData || t.Kind == Text && !blank(src[t.Start:t.End])
		}
		switch t.Kind {
		case StartTag:
			a, ok := FindAttr(src, t, "xml:space")
			open = append(open, len(holds))
			holds, keeps = append(holds, false), append(keeps, ok && a.Value(src) == "preserve")
		case EndTag:
			if len(open) == 0 {
				return nil, false
			}
			open = open[:len(open)-1]
		}
	}
	for i := range keeps {
		keeps[i] = keeps[i] || !holds[i]
	}
	return keeps, len(open) == 0
}

// blank reports whether s is XML whitespace only.
func blank(s string) bool { return strings.Trim(s, " \t\r\n") == "" }

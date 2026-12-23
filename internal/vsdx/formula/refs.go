package formula

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// Named is one reference of a formula to a shape or to a page by name.
type Named struct {
	// Page is the page named, "" for a reference without one: the name
	// in Pages[Name]!, the argument of GOTOPAGE("Name"), or, when Link
	// is set, the subaddress of HYPERLINK("","Name/Shape"), whole.
	Page string
	// Link is set for a HYPERLINK subaddress.
	Link bool
	// Sheet is the prefix before the "!" of the cell ("Sheet.5", or a
	// shape's name), "" when there is none.
	Sheet string
}

// References returns the references of f in order: the Sheet.N! and
// Name! prefixes, Pages[Name]! with the prefix after it, and the pages
// GOTOPAGE and HYPERLINK (with an empty address) name in a string
// literal. Text the lexer classifies as a string is otherwise never a
// reference. A page name in brackets may be in single quotes, a quote in
// it doubled. It never panics and is linear in f.
func References(f string) []Named {
	if !strings.ContainsAny(f, "!\"") {
		return nil
	}
	var out []Named
	for i := 0; i < len(f); {
		kind, end := next(f, i)
		switch {
		case kind == Ref && len(f)-i > len(pagesHead) && ascii.EqualFold(f[i:i+len(pagesHead)], pagesHead):
			if name, past, ok := bracketed(f, i+len(pagesHead)); ok {
				sheet, rest := sheetPrefix(f, past)
				out = append(out, Named{Page: name, Sheet: sheet})
				i = rest
				continue
			}
		case kind == Ref || f[i] == '\'':
			if sheet, rest := sheetPrefix(f, i); sheet != "" {
				out = append(out, Named{Sheet: sheet})
				end = rest
			}
		case kind == Func && ascii.EqualFold(f[i:end], "GOTOPAGE"):
			if name, _, ok := literalArg(f, end+1); ok {
				out = append(out, Named{Page: name})
			}
		case kind == Func && ascii.EqualFold(f[i:end], "HYPERLINK"):
			if address, past, ok := literalArg(f, end+1); ok && address == "" {
				if past = skipSpace(f, past); past < len(f) && f[past] == ',' {
					if sub, _, ok := literalArg(f, past+1); ok {
						out = append(out, Named{Page: sub, Link: true})
					}
				}
			}
		}
		i = end
	}
	return out
}

// pagesHead starts a reference to a cell of another page.
const pagesHead = "Pages["

// SheetID returns N of a sheet name Sheet.N.
func SheetID(sheet string) (uint32, bool) { return sheetPrefixID(sheet) }

// bracketed reads the page name at f[i:] up to its "]!" and returns it,
// unquoted, and the index past the "!".
func bracketed(f string, i int) (string, int, bool) {
	name, j, quoted := quotedName(f, i)
	if !quoted {
		n := strings.IndexAny(f[i:], "[]")
		if n <= 0 {
			return "", 0, false
		}
		name, j = f[i:i+n], i+n
	}
	if name == "" || !strings.HasPrefix(f[j:], "]!") {
		return "", 0, false
	}
	return name, j + len("]!"), true
}

// sheetPrefix reads the sheet prefix at f[i:] (Sheet.5!, Name!, 'My
// box'!) and returns its name, unquoted, and the index past the "!"; it
// returns "" and i when there is none.
func sheetPrefix(f string, i int) (string, int) {
	if name, j, ok := quotedName(f, i); ok && j < len(f) && f[j] == '!' {
		return name, j + 1
	}
	if i < len(f) && isNameStart(f[i]) {
		if past, ok := refPrefix(f, nameEnd(f, i)); ok {
			return f[i : past-1], past
		}
	}
	return "", i
}

// quotedName reads the name in single quotes at f[i:], a doubled quote
// standing for one, and returns it and the index past the closing quote.
func quotedName(f string, i int) (string, int, bool) {
	if i >= len(f) || f[i] != '\'' {
		return "", 0, false
	}
	for j := i + 1; j < len(f); j++ {
		if f[j] != '\'' {
			continue
		}
		if j+1 < len(f) && f[j+1] == '\'' {
			j++
			continue
		}
		return strings.ReplaceAll(f[i+1:j], "''", "'"), j + 1, true
	}
	return "", 0, false
}

// literalArg reads a function argument at f[i:] that is one string
// literal and nothing else, and returns its text and the index past it.
func literalArg(f string, i int) (text string, end int, ok bool) {
	i = skipSpace(f, i)
	if i >= len(f) || f[i] != '"' {
		return "", 0, false
	}
	kind, end := lexString(f, i)
	if after := skipSpace(f, end); kind != String || after >= len(f) || f[after] != ',' && f[after] != ')' {
		return "", 0, false
	}
	return strings.ReplaceAll(f[i+1:end-1], `""`, `"`), end, true
}

// skipSpace returns the index of the first byte of f from i on that is
// not white space.
func skipSpace(f string, i int) int {
	for i < len(f) && isSpace(f[i]) {
		i++
	}
	return i
}

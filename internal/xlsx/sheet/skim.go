package sheet

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// skim finishes a SkimAfterBand scan that the tokenizer left at the
// first row after the band (s.skimAt): it lexes the rest of sheetData
// for the cells that widen the used range, by the rules startRow,
// startCell and endCell apply, then tokenizes the root's start tag and
// everything after sheetData's end tag for the units. again is true
// when a tag in the lexed rows declares a namespace, which the lexer
// does not resolve: the caller scans the whole part again.
func (s *scanner) skim(src string) (again bool, err error) {
	end, again, err := s.skimRows(src)
	if err != nil || again {
		return again, err
	}
	root, err := xmlscan.Next(src, s.rootAt)
	if err != nil {
		return false, err
	}
	head := src[root.Start:root.End]
	s.shift = end - len(head)
	s.frames, s.ns, s.skip, s.section = s.frames[:0], tree.NSStack{}, 0, ""
	s.rowOpen, s.cellOpen, s.into, s.stopped = false, false, cNone, true
	return false, tree.ScanString(head+src[end:], s)
}

// skimRows lexes sheetData from s.skimAt to its end tag, adding each
// cell that holds a value, an inline string or a formula to the used
// range, and returns the offset just past sheetData's end tag. A row or
// cell the tokenized pass would skip is skipped (its order, grid and
// address rules), as is every element not in the main namespace.
func (s *scanner) skimRows(src string) (end int, again bool, err error) {
	depth := 0 // elements open inside sheetData
	rowOK, cellOK, cellHas := false, false, false
	lastRow, lastCol, row, col := s.lastRow, 0, 0, 0
	for i := s.skimAt; ; {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return 0, false, err
		}
		i = t.End
		switch t.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			if strings.Contains(src[t.Start:t.End], "xmlns") {
				return 0, true, nil
			}
			depth++
			switch {
			case depth == 1:
				rowOK = false
				if s.lexMain(src, t, "row") {
					row, rowOK = skimRow(src, t, lastRow)
					if rowOK {
						lastRow, lastCol = row, 0
					}
				}
			case depth == 2 && rowOK:
				cellOK = false
				if s.lexMain(src, t, "c") {
					col, cellOK = skimCell(src, t, row, lastCol)
					if cellOK {
						lastCol, cellHas = col, false
					}
				}
			case depth == 3 && cellOK:
				if s.lexMain(src, t, "v") || s.lexMain(src, t, "is") || s.lexMain(src, t, "f") {
					cellHas = true
				}
			}
			if t.Kind == xmlscan.EmptyTag {
				s.skimClose(depth, rowOK, &cellOK, cellHas, row, col)
				depth--
			}
		case xmlscan.EndTag:
			if depth == 0 {
				return t.End, false, nil
			}
			s.skimClose(depth, rowOK, &cellOK, cellHas, row, col)
			depth--
		}
	}
}

// skimClose ends the element at depth inside sheetData for skimRows: a
// cell that held a value, an inline string or a formula widens the
// used range, as endCell does.
func (s *scanner) skimClose(depth int, rowOK bool, cellOK *bool, cellHas bool, row, col int) {
	if depth == 2 && rowOK && *cellOK {
		if cellHas {
			s.ix.used.Add(row, col)
		}
		*cellOK = false
	}
}

// lexMain reports whether the lexed start tag t is the main-namespace
// element local, its prefix resolved in the scope the tokenized pass
// left (a tag that declares a namespace never reaches here).
func (s *scanner) lexMain(src string, t xmlscan.Token, local string) bool {
	if t.Local(src) != local {
		return false
	}
	name := t.Name(src)
	prefix := ""
	if len(name) > len(local) {
		prefix = name[:len(name)-len(local)-1]
	}
	uri, ok := s.ns.Lookup(prefix)
	return ok && sml.IsMain(uri)
}

// skimRow returns the number of the lexed row tag t after the row
// lastRow, and false when startRow would skip it (r that does not parse
// or is off the grid, or a number not after lastRow).
func skimRow(src string, t xmlscan.Token, lastRow int) (int, bool) {
	num := lastRow + 1
	if a, ok := xmlscan.FindAttr(src, t, "r"); ok {
		r, ok := sml.ParseIndex(a.Value(src))
		if !ok || r < 1 || r > formula.MaxRows {
			return 0, false
		}
		num = r
	}
	if num > formula.MaxRows || num <= lastRow {
		return 0, false
	}
	return num, true
}

// skimCell returns the column of the lexed cell tag t in row after
// column lastCol, and false when startCell would skip it (r that does
// not parse or names another row, a column off the grid or not after
// lastCol).
func skimCell(src string, t xmlscan.Token, row, lastCol int) (int, bool) {
	col := lastCol + 1
	if a, ok := xmlscan.FindAttr(src, t, "r"); ok {
		ref, ok := formula.ParseCell(a.Value(src))
		if !ok || ref.Row != row {
			return 0, false
		}
		col = ref.Col
	}
	if col < 1 || col > formula.MaxCols || col <= lastCol {
		return 0, false
	}
	return col, true
}

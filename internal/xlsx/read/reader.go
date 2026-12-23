package read

import "github.com/jhnoel/documentdriver/internal/xlsx/model"

// BookReader makes several reads of one workbook, which it opens once:
// each returns what Cells or Comments does. It holds the text of one
// sheet, and of the parts that sheet's relationships name, at a time.
type BookReader struct {
	input []byte
	opt   Options
	// book is the open workbook, nil before the first read and after one
	// that met a safety limit; opened are the notes of opening it.
	book   *Book
	opened *model.Notes
	// last is the sheet read last.
	last *SheetInfo
}

// NewBookReader returns the reader of input; nothing is opened yet.
func NewBookReader(input []byte, opt Options) *BookReader {
	return &BookReader{input: input, opt: opt}
}

// Close releases the workbook.
func (r *BookReader) Close() {
	if r.book != nil {
		r.book.Close()
	}
	r.book, r.opened, r.last = nil, nil, nil
}

// Cells is Cells of the reader's workbook.
func (r *BookReader) Cells(req CellsRequest) (*CellsResult, error) {
	return readShared(r, func(b *Book) (*CellsResult, error) {
		if t, err := b.resolve(req.Range, req.Sheet); err == nil {
			r.visit(t.sheet)
		}
		return b.cells(req, r.opt)
	})
}

// Comments is Comments of one sheet of the reader's workbook.
func (r *BookReader) Comments(sheetName string) (*CommentsResult, error) {
	return readShared(r, func(b *Book) (*CommentsResult, error) {
		if sh, ok := b.Sheet(sheetName); ok {
			r.visit(sh)
		}
		return b.comments(sheetName)
	})
}

// readShared runs read on r's workbook with the notes of a workbook just
// opened. The limits count everything read since the workbook was
// opened, so a read that passes one on a workbook read before is made
// again on one opened anew.
func readShared[T any](r *BookReader, read func(*Book) (T, error)) (T, error) {
	for {
		fresh := r.book == nil
		if fresh {
			b, err := openBook(r.input, r.opt)
			if err != nil {
				var none T
				return none, err
			}
			r.book, r.opened = b, b.Notes.Clone()
		}
		b := r.book
		b.Notes = r.opened.Clone()
		b.stylesNote.told, b.sstNote.told, b.metaNote.told = false, false, false
		b.tables = nil
		res, err := read(b)
		if b.Err() == nil {
			return res, err
		}
		r.Close()
		if fresh {
			return res, err
		}
	}
}

// visit makes sh the sheet being read and drops the cached texts of the
// one before: its part and the parts its relationships name.
func (r *BookReader) visit(sh *SheetInfo) {
	last := r.last
	r.last = sh
	if last == nil || last == sh || last.Part == "" {
		return
	}
	r.book.Forget(last)
	rels, err := r.book.pkg.Rels(last.Part)
	if err != nil {
		return
	}
	for _, rel := range rels.All() {
		if rel.External() {
			continue
		}
		name, err := rels.TargetPart(rel)
		if err != nil || !r.book.pkg.Has(name) {
			continue
		}
		if pt, err := r.book.pkg.Part(name); err == nil {
			pt.Forget()
		}
	}
}

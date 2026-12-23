use crate::*;
use gostd::Result;
use std::rc::Rc;

/// BookReader makes several reads of one workbook, which it opens once:
/// each returns what cells or comments does. It holds the text of one
/// sheet, and of the parts that sheet's relationships name, at a time.
pub struct BookReader<'a> {
    input: Rc<Vec<u8>>,
    opt: &'a Options,
    /// open is the open workbook, None before the first read and after one
    /// that met a safety limit.
    open: Option<OpenBook>,
}

/// OpenBook is a BookReader's open workbook.
struct OpenBook {
    book: Rc<Book>,
    /// opened are the notes of opening it.
    opened: xlsx_model::Notes,
    /// last is the place of the sheet read last.
    last: Option<i64>,
}

impl Drop for OpenBook {
    /// drop closes the package.
    fn drop(&mut self) {
        self.book.close();
    }
}

impl<'a> BookReader<'a> {
    /// new returns the reader of input; nothing is opened yet.
    pub fn new(input: &(impl opc::Input + ?Sized), opt: &'a Options) -> BookReader<'a> {
        BookReader {
            input: input.shared(),
            opt,
            open: None,
        }
    }

    /// cells is cells of the reader's workbook.
    pub fn cells(&mut self, req: &CellsRequest) -> Result<CellsResult> {
        let opt = self.opt;
        self.read(|open| {
            let book = open.book.clone();
            if let Ok(t) = book.resolve(&req.range, &req.sheet) {
                open.visit(t.sheet);
            }
            read_cells(&book, req, opt)
        })
    }

    /// comments is comments of one sheet of the reader's workbook.
    pub fn comments(&mut self, sheet_name: &str) -> Result<CommentsResult> {
        self.read(|open| {
            let book = open.book.clone();
            open.visit(book.sheet(sheet_name));
            book.comments(sheet_name)
        })
    }

    /// read runs f on the workbook with the notes of a workbook just
    /// opened. The limits count everything read since the workbook was
    /// opened, so a read that passes one on a workbook read before is made
    /// again on one opened anew.
    fn read<T>(&mut self, f: impl Fn(&mut OpenBook) -> Result<T>) -> Result<T> {
        loop {
            let fresh = self.open.is_none();
            let mut open = match self.open.take() {
                Some(open) => open,
                None => {
                    let book = open_book(&self.input, self.opt)?;
                    OpenBook {
                        opened: (*book.notes).clone(),
                        book,
                        last: None,
                    }
                }
            };
            let b = &open.book;
            b.notes.restore(&open.opened);
            for note in [&b.styles_note, &b.sst_note, &b.meta_note] {
                note.told.set(false);
            }
            b.tables.take();
            let res = f(&mut open);
            if open.book.err().is_ok() {
                self.open = Some(open);
                return res;
            }
            if fresh {
                return res;
            }
        }
    }
}

impl OpenBook {
    /// visit makes sh the sheet being read and drops the cached texts of
    /// the one before: its part and the parts its relationships name.
    fn visit(&mut self, sh: Option<&SheetInfo>) {
        let last = std::mem::replace(&mut self.last, sh.map(|sh| sh.pos));
        let b = &self.book;
        let Some(last) = last
            .filter(|_| last != self.last)
            .and_then(|pos| b.sheets.get(usize::try_from(pos).ok()?))
            .filter(|sh| !sh.part.is_empty())
        else {
            return;
        };
        b.forget(last);
        let Ok(rels) = b.pkg.rels(&last.part) else {
            return;
        };
        for r in rels.all().into_iter().filter(|r| !r.external()) {
            if let Ok(name) = rels.target_part(&r)
                && b.pkg.has(&name)
                && let Ok(pt) = b.pkg.part(&name)
            {
                pt.forget();
            }
        }
    }
}

//! The Rust side of each target; tools/difffuzz/_overlay/main.go is the Go side, and
//! the two write the same text.

use ooxml_tree::{Kind, Node};
use std::fmt::Write as _;

type Result<T> = gostd::Result<T>;

/// What one input may decompress or decode to, at most.
const MAX_OUTPUT: usize = 4 << 20;

/// The targets, by name.
pub const NAMES: &[&str] = &[
    "xml", "scan", "lex", "codec", "zip", "inflate", "deflate", "image", "html", "strict",
    "htmldoc", "xlsxfind", "utf16",
];

/// Runs one target on `b` and renders what came of it.
pub fn outcome(name: &str, b: &[u8]) -> Vec<u8> {
    let run = std::panic::AssertUnwindSafe(|| {
        let mut w = Vec::new();
        let done = match name {
            "xml" => run_xml(b, &mut w),
            "scan" => run_scan(b, &mut w),
            "lex" => run_lex(b, &mut w),
            "codec" => run_codec(b, &mut w),
            "zip" => run_zip(b, &mut w),
            "inflate" => run_inflate(b, &mut w),
            "deflate" => run_deflate(b, &mut w),
            "image" => run_image(b, &mut w),
            "html" => run_html(b, &mut w, false, false),
            "strict" => run_html(b, &mut w, false, true),
            "utf16" => run_utf16(b, &mut w),
            "xlsxfind" => run_xlsx_find(b, &mut w),
            _ => run_html(b, &mut w, true, false),
        };
        if let Err(e) = done {
            put(&mut w, format_args!("error: {e}"));
        }
        w
    });
    std::panic::catch_unwind(run).unwrap_or_else(|p| {
        let text = p
            .downcast_ref::<String>()
            .map(String::as_str)
            .or(p.downcast_ref::<&str>().copied());
        format!("panic: {}", text.unwrap_or("?")).into_bytes()
    })
}

/// Appends formatted text.
fn put(w: &mut Vec<u8>, a: std::fmt::Arguments) {
    let mut s = String::new();
    let _ = s.write_fmt(a); // a String takes any text
    w.extend_from_slice(s.as_bytes());
}

fn run_xml(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    let doc = ooxml_tree::parse(b);
    if doc.is_ok() != ooxml_tree::check(b).is_ok() {
        w.extend_from_slice(b"Parse and Check disagree\n");
    }
    let doc = doc?;
    let mut elements = Vec::new();
    doc.node().walk(&mut |n| {
        dump_node(w, n);
        if n.kind() == Kind::ElementNode {
            put(
                w,
                format_args!(" ns={} children={}", n.space(), n.children().len()),
            );
            elements.push(n);
        }
        w.push(b'\n');
        true
    });
    if doc.bytes() != b {
        w.extend_from_slice(b"the untouched tree writes other bytes\n");
    }
    for (i, n) in elements.iter().enumerate().step_by(7) {
        if let Err(e) = n.set_attr("fuzz", "<\"&'\n>") {
            put(w, format_args!("set attr: {e}\n"));
        }
        let set = n.set_text("a<b&c]]>");
        if let (Err(e), 1) = (set, i % 2) {
            put(w, format_args!("set text: {e}\n"));
        }
    }
    w.extend_from_slice(&doc.bytes());
    Ok(())
}

fn dump_node(w: &mut Vec<u8>, n: Node) {
    let (start, end) = n.span().unwrap_or_default();
    put(w, format_args!("{} {start} {end}", n.kind().string()));
    if n.kind() == Kind::ElementNode {
        put(w, format_args!(" {}", n.name()));
        for (name, value) in n.attrs_seq() {
            put(w, format_args!(" {name}={value}"));
            if n.attr(name) != Some(value) {
                w.extend_from_slice(b" (attr finds another)");
            }
        }
        return;
    }
    put(w, format_args!(" {}", n.data()));
}

struct Scanner<'a>(&'a mut Vec<u8>);

impl Scanner<'_> {
    fn line(&mut self, event: &str, n: Node) -> Result<()> {
        self.0.extend_from_slice(event.as_bytes());
        dump_node(self.0, n);
        self.0.push(b'\n');
        Ok(())
    }
}

impl ooxml_tree::Visitor for Scanner<'_> {
    fn start(&mut self, n: Node) -> Result<()> {
        self.line("start ", n)
    }
    fn end(&mut self, n: Node) -> Result<()> {
        self.line("end ", n)
    }
    fn leaf(&mut self, n: Node) -> Result<()> {
        self.line("leaf ", n)
    }
}

/// Scans b, and once more with nodes that borrow it, which must show the same.
fn run_scan(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    let done = ooxml_tree::scan(b, &mut Scanner(w));
    if let Ok(src) = std::str::from_utf8(b) {
        let mut again = Vec::new();
        let same = match (
            &done,
            ooxml_tree::scan_borrowed(src, &mut Borrower(&mut again)),
        ) {
            (Ok(()), Ok(())) => true,
            (Err(a), Err(b)) => a.to_string() == b.to_string(),
            _ => false,
        };
        if !same || again != *w {
            w.extend_from_slice(b"scan_borrowed shows something else\n");
        }
    }
    done
}

/// Scanner for a borrowing scan.
struct Borrower<'w>(&'w mut Vec<u8>);

impl Borrower<'_> {
    fn line(&mut self, event: &str, n: ooxml_tree::ScanNode) -> Result<()> {
        let (w, (start, end)) = (&mut *self.0, n.span());
        // scan's nodes have no end yet in start.
        let end = if event == "start " { 0 } else { end };
        put(
            w,
            format_args!("{event}{} {start} {end}", n.kind().string()),
        );
        if n.kind() == Kind::ElementNode {
            put(w, format_args!(" {}", n.name()));
            for (name, value) in n.attrs_seq() {
                put(w, format_args!(" {name}={value}"));
                if n.attr(name) != Some(value) {
                    w.extend_from_slice(b" (attr finds another)");
                }
            }
        } else {
            put(w, format_args!(" {}", n.data()));
        }
        w.push(b'\n');
        Ok(())
    }
}

impl<'a> ooxml_tree::ScanVisitor<'a> for Borrower<'_> {
    fn start(&mut self, n: ooxml_tree::ScanNode<'a>) -> Result<()> {
        self.line("start ", n)
    }
    fn end(&mut self, n: ooxml_tree::ScanNode<'a>) -> Result<()> {
        self.line("end ", n)
    }
    fn leaf(&mut self, n: ooxml_tree::ScanNode<'a>) -> Result<()> {
        self.line("leaf ", n)
    }
}

fn run_lex(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    let src = text(b);
    let mut i = 0;
    while i < src.len() as i64 {
        let t = ooxml_xmlscan::next(src, i)?;
        put(
            w,
            format_args!("{} {} {} {}", t.kind.string(), t.start, t.end, t.name(src)),
        );
        if t.is_element() {
            for a in ooxml_xmlscan::attrs(src, t) {
                put(w, format_args!(" {}={}", a.name(src), a.value(src)));
            }
            if t.start < 256 {
                let (at, failed) = match ooxml_xmlscan::element_end(src, t) {
                    Ok(at) => (at, false),
                    Err(_) => ((0, 0), true),
                };
                put(w, format_args!(" ends {} {} {failed}", at.0, at.1));
            }
        }
        w.push(b'\n');
        i = t.end;
    }
    Ok(())
}

/// The input of a target that takes text; the harness sends only valid UTF-8 there.
fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).expect("the harness sends text")
}

fn run_codec(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    use ooxml_xmlscan::*;
    let s = text(b);
    for v in [
        decode_text(s),
        decode_attr(s),
        escape_text(s),
        escape_attr(s, b'"'),
        escape_attr(s, b'\''),
        escape_attr_minimal(s, b'"'),
    ] {
        w.extend_from_slice(v.as_bytes());
        w.push(b'\n');
    }
    put(
        w,
        format_args!(
            "{} {} {}\n",
            invalid_char_at(s),
            valid_name(s),
            valid_q_name(s)
        ),
    );
    Ok(())
}

/// Decodes b, with a byte order mark put before it when it has none, and
/// parses the text.
fn run_utf16(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    use ooxml_xmlscan::{declare_utf8, decode_utf16, is_utf16, utf16_size};
    let marked = [&b"\xFF\xFE"[..], b].concat();
    let b = if is_utf16(b) { b } else { &marked };
    let Some(text) = decode_utf16(b) else {
        w.extend_from_slice(b"not UTF-16\n");
        return Ok(());
    };
    put(w, format_args!("{}\n", utf16_size(b).unwrap_or_default()));
    run_xml(declare_utf8(&text).as_bytes(), w)
}

fn run_zip(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    let limits = opc::Limits {
        max_part_size: MAX_OUTPUT as i64 / 4,
        max_total_size: MAX_OUTPUT as i64,
        max_entries: 1000,
        ..Default::default()
    };
    let p = opc::open_bytes(b, limits)?;
    for name in p.names() {
        let part = p.part(&name);
        let data = part
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|part| part.original());
        let (part, data) = match (part, data) {
            (Ok(part), Ok(data)) => (part, data),
            (_, Err(e)) | (Err(e), _) => {
                put(w, format_args!("{name}: {e}\n"));
                continue;
            }
        };
        put(
            w,
            format_args!("{name} {} {:x}\n", data.len(), gostd::hash::fnv64a(&data)),
        );
        match part.content_type() {
            Err(e) => put(w, format_args!(" type: {e}\n")),
            Ok(ct) => put(w, format_args!(" type {ct}\n")),
        }
        if p.is_xml(&name)
            && let Err(e) = part.tree()
        {
            put(w, format_args!(" tree: {e}\n"));
        }
        if !name.ends_with(".rels") {
            dump_rels(w, &p, &name);
        }
    }
    for note in p.notes() {
        put(w, format_args!("note {note}\n"));
    }
    let names = p.names();
    if let Some(name) = names.get(names.len() / 2)
        && let Ok(part) = p.part(name)
    {
        part.set_bytes(b"<changed/>");
    }
    let mut out = Vec::new();
    p.write_zip(&mut out)?;
    put(
        w,
        format_args!("archive {} {:x}", out.len(), gostd::hash::fnv64a(&out)),
    );
    Ok(())
}

fn dump_rels(w: &mut Vec<u8>, p: &std::rc::Rc<opc::Package>, name: &str) {
    let rels = match p.rels(name) {
        Ok(rels) => rels,
        Err(e) => return put(w, format_args!(" rels: {e}\n")),
    };
    for r in rels.all() {
        match rels.target_part(&r) {
            Ok(target) => put(w, format_args!(" rel {} {} {target}\n", r.id, r.type_)),
            Err(e) => put(w, format_args!(" rel {} {}  {e}\n", r.id, r.type_)),
        }
    }
}

fn run_inflate(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    let mut r = gostd::flate::Reader::new(b);
    let mut buf = [0; 32 << 10];
    while w.len() < MAX_OUTPUT {
        let max = buf.len().min(MAX_OUTPUT - w.len());
        let (n, err) = r.read(&mut buf[..max]);
        w.extend_from_slice(&buf[..n]);
        match err {
            Some(e) if e.is(&gostd::flate::err_eof()) => break,
            Some(e) => return Err(e),
            None => {}
        }
    }
    Ok(())
}

fn run_deflate(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    // The levels gostd has: Go's others are never used by the program.
    const LEVELS: [i64; 8] = [-2, -1, 0, 5, 6, 7, 8, 9];
    let level = LEVELS[(gostd::hash::fnv64a(b) % 8) as usize];
    w.extend_from_slice(&gostd::flate::deflate(b, level)?);
    Ok(())
}

fn run_image(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    let (cfg, format) = gostd::image::decode_config(b)?;
    put(w, format_args!("{format} {}x{}\n", cfg.width, cfg.height));
    if cfg.width < 0 || cfg.height < 0 || cfg.width > 2048 || cfg.height > 2048 {
        return Ok(());
    }
    let (m, _) = gostd::image::decode(b)?;
    let r = m.bounds();
    let mut pix = Vec::new();
    for y in r.min.y..r.max.y {
        for x in r.min.x..r.max.x {
            let (r, g, b, a) = m.at(x, y).rgba();
            for c in [r, g, b, a] {
                pix.extend_from_slice(&(c as u16).to_le_bytes());
            }
        }
    }
    put(
        w,
        format_args!(
            "{} {} {} {} {:x}",
            r.min.x,
            r.min.y,
            r.max.x,
            r.max.y,
            gostd::hash::fnv64a(&pix)
        ),
    );
    Ok(())
}

fn run_html(b: &[u8], w: &mut Vec<u8>, document: bool, strict: bool) -> Result<()> {
    let n = htmlx::parse_html(
        text(b),
        &htmlx::Options {
            document,
            strict,
            ..Default::default()
        },
    )?;
    w.extend_from_slice(htmlx::dump(&n).as_bytes());
    offsets(w, &n);
    Ok(())
}

/// Searches a workbook of one sheet. The input is a line of flags ("i"
/// ignores case, "f" searches formulas), a line with the query, and the
/// content of sheetData.
fn run_xlsx_find(b: &[u8], w: &mut Vec<u8>) -> Result<()> {
    let mut lines = text(b).splitn(3, '\n');
    let (flags, query, rows) = (
        lines.next().unwrap_or(""),
        lines.next().unwrap_or(""),
        lines.next().unwrap_or(""),
    );
    let members: Vec<_> = WORKBOOK
        .split("\n== ")
        .filter_map(|part| part.split_once('\n'))
        .map(|(name, body)| opc::ZipMember {
            name: name.into(),
            body: body.replace("ROWS", rows),
        })
        .collect();
    let req = xlsx_read::FindRequest {
        query: query.into(),
        ignore_case: flags.contains('i'),
        view: if flags.contains('f') {
            xlsx_model::VIEW_FORMULAS
        } else {
            xlsx_model::VIEW_VALUES
        },
        ..Default::default()
    };
    let res = xlsx_read::find(&opc::build_zip(&members)?, &req, &Default::default())?;
    for m in &res.matches {
        put(
            w,
            format_args!("{} {}\n", m.cell, String::from_utf8_lossy(&m.value.0)),
        );
    }
    for n in &res.notes {
        put(w, format_args!("note {}: {}\n", n.at, n.reason));
    }
    Ok(())
}

/// The workbook run_xlsx_find puts its rows in: a line "== name" before each
/// part.
const WORKBOOK: &str = include_str!("../../../tools/difffuzz/_overlay/workbook.txt");

/// Writes the source offsets of a tree; the parser bounds its depth.
fn offsets(w: &mut Vec<u8>, n: &htmlx::Node) {
    put(w, format_args!("{} {} {};", n.off, n.start, n.end));
    for k in &n.kids {
        offsets(w, k);
    }
}

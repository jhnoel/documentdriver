//! The parser targets. Each reads all it can of what the parser gives, so
//! that a fault in reading shows too, and checks what must hold of it.

use ooxml_tree::{Kind, Node};
use std::fmt::Write as _;

type Result<T> = gostd::Result<T>;

/// What one input may decompress or decode to, at most.
const MAX_OUTPUT: usize = 4 << 20;

/// The targets, by name.
pub const NAMES: &[&str] = &[
    "xml", "scan", "lex", "codec", "zip", "inflate", "deflate", "image", "html", "strict",
    "htmldoc", "xlsxfind", "utf16", "link", "font", "names",
];

/// A target that is not in NAMES: its cases 1 to 4 go wrong in the four ways
/// a parser can, for the test that each is found.
pub const FAULTY: &str = "faulty";

/// Runs a case of FAULTY.
fn run_faulty(b: &[u8]) -> Result<()> {
    match b {
        b"1" => panic!("a panic"),
        b"2" => std::process::abort(),
        b"3" => loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        },
        b"4" => {
            let mut all = Vec::new();
            loop {
                all.push(vec![1u8; 64 << 20]);
                std::hint::black_box(&all);
            }
        }
        _ => Ok(()),
    }
}

/// What came of one input.
#[derive(Default)]
pub struct Outcome {
    /// What went wrong; empty for a pass.
    pub faults: Vec<String>,
    /// The parser refused the input, which is as good.
    pub refused: bool,
}

/// Runs one target on `b`.
pub fn outcome(name: &str, b: &[u8]) -> Outcome {
    let run = std::panic::AssertUnwindSafe(|| {
        let mut w = Out::default();
        let done = match name {
            FAULTY => run_faulty(b),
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
            "link" => run_link(b, &mut w),
            "font" => run_font(b, &mut w),
            "names" => run_names(b, &mut w),
            _ => run_html(b, &mut w, true, false),
        };
        Outcome {
            faults: w.faults,
            refused: done.is_err(),
        }
    });
    std::panic::catch_unwind(run).unwrap_or_else(|p| {
        let text = p
            .downcast_ref::<String>()
            .map(String::as_str)
            .or(p.downcast_ref::<&str>().copied());
        Outcome {
            faults: vec![format!("panic: {}", text.unwrap_or("?"))],
            refused: false,
        }
    })
}

/// What a target read, as text, and the faults it found.
#[derive(Default)]
struct Out {
    text: Vec<u8>,
    faults: Vec<String>,
}

impl Out {
    /// Notes a fault, a few of a kind that comes with every node.
    fn fault(&mut self, what: impl Into<String>) {
        if self.faults.len() < 5 {
            self.faults.push(what.into());
        }
    }
}

/// Appends formatted text.
fn put(w: &mut Out, a: std::fmt::Arguments) {
    let mut s = String::new();
    let _ = s.write_fmt(a); // a String takes any text
    w.text.extend_from_slice(s.as_bytes());
}

/// Checks a link target the rule lets through against what it promises: no
/// control character, and one of the schemes in front.
fn run_link(b: &[u8], w: &mut Out) -> Result<()> {
    let s = String::from_utf8_lossy(b);
    if !linkurl::allowed(&s) {
        return Err(gostd::errorf!("refused"));
    }
    let low = s.trim_matches(' ').to_ascii_lowercase();
    if !["http:", "https:", "mailto:", "tel:"]
        .iter()
        .any(|p| low.starts_with(p))
    {
        w.fault("a target with another scheme is allowed");
    }
    if s.chars().any(char::is_control) {
        w.fault("a target with a control character is allowed");
    }
    Ok(())
}

/// Reads a font as the drawing of text does.
fn run_font(b: &[u8], w: &mut Out) -> Result<()> {
    let f = render_ttf::parse(b)?;
    put(
        w,
        format_args!("{} {} {}", f.units_per_em(), f.ascent(), f.descent()),
    );
    let glyphs = "Ag\u{2192}\u{e9}\u{1F600}".chars().map(|r| f.index(r));
    for g in glyphs.chain(-1..64).chain([65_535, i64::MAX]) {
        put(w, format_args!(" {}", f.advance(g)));
        if let Ok(contours) = f.outline(g) {
            let points: usize = contours.iter().map(Vec::len).sum();
            if points as i64 > render_ttf::MAX_POINTS {
                w.fault(format!("glyph {g} has {points} points"));
            }
        }
    }
    Ok(())
}

/// Checks that a name the tree takes for an element is one to `valid_q_name`.
fn run_names(b: &[u8], w: &mut Out) -> Result<()> {
    let name = String::from_utf8_lossy(b);
    let valid = ooxml_xmlscan::valid_q_name(&name);
    let doc = ooxml_tree::parse(format!("<{name}/>").as_bytes())?;
    if doc.root().is_some_and(|r| r.name() == name) && !valid {
        w.fault("the tree takes a name valid_q_name refuses");
    }
    Ok(())
}

fn run_xml(b: &[u8], w: &mut Out) -> Result<()> {
    let doc = ooxml_tree::parse(b);
    if doc.is_ok() != ooxml_tree::check(b).is_ok() {
        w.fault("parse and check disagree");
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
        w.text.push(b'\n');
        true
    });
    if doc.bytes() != b {
        w.fault("the untouched tree writes other bytes");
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
    let edited = doc.bytes();
    if let Err(e) = ooxml_tree::check(&edited) {
        w.fault(format!("the edited tree does not parse: {e}"));
    }
    w.text.extend_from_slice(&edited);
    Ok(())
}

fn dump_node(w: &mut Out, n: Node) {
    let (start, end) = n.span().unwrap_or_default();
    put(w, format_args!("{} {start} {end}", n.kind().string()));
    if n.kind() == Kind::ElementNode {
        put(w, format_args!(" {}", n.name()));
        for (name, value) in n.attrs_seq() {
            put(w, format_args!(" {name}={value}"));
            if n.attr(name) != Some(value) {
                w.fault("attr finds another attribute of the name");
            }
        }
        return;
    }
    put(w, format_args!(" {}", n.data()));
}

struct Scanner<'a>(&'a mut Out);

impl Scanner<'_> {
    fn line(&mut self, event: &str, n: Node) -> Result<()> {
        self.0.text.extend_from_slice(event.as_bytes());
        dump_node(self.0, n);
        self.0.text.push(b'\n');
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
fn run_scan(b: &[u8], w: &mut Out) -> Result<()> {
    let done = ooxml_tree::scan(b, &mut Scanner(w));
    if let Ok(src) = std::str::from_utf8(b) {
        let mut again = Out::default();
        let same = match (
            &done,
            ooxml_tree::scan_borrowed(src, &mut Borrower(&mut again)),
        ) {
            (Ok(()), Ok(())) => true,
            (Err(a), Err(b)) => a.to_string() == b.to_string(),
            _ => false,
        };
        if !same || again.text != w.text {
            w.fault("scan_borrowed shows something else");
        }
    }
    done
}

/// Scanner for a borrowing scan.
struct Borrower<'w>(&'w mut Out);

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
                    w.fault("attr finds another attribute of the name");
                }
            }
        } else {
            put(w, format_args!(" {}", n.data()));
        }
        w.text.push(b'\n');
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

fn run_lex(b: &[u8], w: &mut Out) -> Result<()> {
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
        w.text.push(b'\n');
        i = t.end;
    }
    Ok(())
}

/// The input of a target that takes text; the harness sends only valid UTF-8 there.
fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).expect("the harness sends text")
}

fn run_codec(b: &[u8], w: &mut Out) -> Result<()> {
    use ooxml_xmlscan::*;
    let s = text(b);
    if invalid_char_at(s) < 0 {
        let back = [
            decode_text(&escape_text(s)).into_owned(),
            decode_attr(&escape_attr(s, b'"')).into_owned(),
            decode_attr(&escape_attr(s, b'\'')).into_owned(),
            decode_attr(&escape_attr_minimal(s, b'"')).into_owned(),
        ];
        if back.iter().any(|t| t != s) {
            w.fault("an escaped text decodes to another");
        }
    }
    for v in [
        decode_text(s),
        decode_attr(s),
        escape_text(s),
        escape_attr(s, b'"'),
        escape_attr(s, b'\''),
        escape_attr_minimal(s, b'"'),
    ] {
        w.text.extend_from_slice(v.as_bytes());
        w.text.push(b'\n');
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
fn run_utf16(b: &[u8], w: &mut Out) -> Result<()> {
    use ooxml_xmlscan::{declare_utf8, decode_utf16, is_utf16, utf16_size};
    let marked = [&b"\xFF\xFE"[..], b].concat();
    let b = if is_utf16(b) { b } else { &marked };
    let Some(text) = decode_utf16(b) else {
        w.text.extend_from_slice(b"not UTF-16\n");
        return Ok(());
    };
    put(w, format_args!("{}\n", utf16_size(b).unwrap_or_default()));
    run_xml(declare_utf8(&text).as_bytes(), w)
}

fn run_zip(b: &[u8], w: &mut Out) -> Result<()> {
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

fn dump_rels(w: &mut Out, p: &std::rc::Rc<opc::Package>, name: &str) {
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

fn run_inflate(b: &[u8], w: &mut Out) -> Result<()> {
    w.text = inflate(b)?;
    Ok(())
}

/// The first MAX_OUTPUT bytes a DEFLATE stream holds.
fn inflate(b: &[u8]) -> Result<Vec<u8>> {
    let mut r = gostd::flate::Reader::new(b);
    let (mut out, mut buf) = (Vec::new(), [0; 32 << 10]);
    while out.len() < MAX_OUTPUT {
        let max = buf.len().min(MAX_OUTPUT - out.len());
        let (n, err) = r.read(&mut buf[..max]);
        out.extend_from_slice(&buf[..n]);
        match err {
            Some(e) if e.is(&gostd::flate::err_eof()) => break,
            Some(e) => return Err(e),
            None => {}
        }
    }
    Ok(out)
}

fn run_deflate(b: &[u8], w: &mut Out) -> Result<()> {
    // The levels gostd has: Go's others are never used by the program.
    const LEVELS: [i64; 8] = [-2, -1, 0, 5, 6, 7, 8, 9];
    let level = LEVELS[(gostd::hash::fnv64a(b) % 8) as usize];
    let packed = gostd::flate::deflate(b, level)?;
    if b.len() < MAX_OUTPUT && inflate(&packed).ok().as_deref() != Some(b) {
        w.fault(format!("level {level} does not unpack to the input"));
    }
    Ok(())
}

fn run_image(b: &[u8], w: &mut Out) -> Result<()> {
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

fn run_html(b: &[u8], w: &mut Out, document: bool, strict: bool) -> Result<()> {
    let n = htmlx::parse_html(
        text(b),
        &htmlx::Options {
            document,
            strict,
            ..Default::default()
        },
    )?;
    w.text.extend_from_slice(htmlx::dump(&n).as_bytes());
    offsets(w, &n);
    Ok(())
}

/// Searches a workbook of one sheet. The input is a line of flags ("i"
/// ignores case, "f" searches formulas), a line with the query, and the
/// content of sheetData.
fn run_xlsx_find(b: &[u8], w: &mut Out) -> Result<()> {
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
const WORKBOOK: &str = include_str!("workbook.txt");

/// Writes the source offsets of a tree; the parser bounds its depth.
fn offsets(w: &mut Out, n: &htmlx::Node) {
    put(w, format_args!("{} {} {};", n.off, n.start, n.end));
    for k in &n.kids {
        offsets(w, k);
    }
}

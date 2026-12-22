use ooxml_tree::{Kind, Node};

/// Body is a text body: its paragraphs in order, and whether the stored
/// text ended in \n (Terminated), which a P2 write reproduces as Visio
/// writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Body {
    pub paras: Vec<Para>,
    pub terminated: bool,
}

/// Para is one paragraph and the Paragraph row (pp IX) in force at its
/// start, -1 when no pp marker precedes it (row 0 applies, as Visio
/// does).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Para {
    pub pp: i64,
    pub runs: Vec<Run>,
}

/// Run is a stretch of text under one Character row (cp IX, -1 when no
/// marker precedes it), a line break (Br), or a field: Field >= 0 is the
/// Field row IX of a field read from the file, Text its cached text. A
/// field placeholder read from HTML (ParseHTML) is not resolved yet: Ref
/// is its data-ref as written ("page0/s5/field:2", the shape's second
/// field in text order, as Render numbers them) and Field is -1; the
/// operation that writes the text checks Ref's shape and sets Field to
/// the IX of that shape's n-th fld (docs/vsdx-design.md, K5 ruling).
/// A run is a field when Field >= 0 or Ref is set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Run {
    pub cp: i64,
    pub text: String,
    pub br: bool,
    pub field: i64,
    pub ref_: String,
}

/// MaxText bounds the characters one Text element may yield; a longer
/// one is cut with a note (the contract's output bound, as xlsx's
/// 32,767).
pub const MAX_TEXT: i64 = 1048576;

/// Parse reads a Text element into a body. Unknown child elements are
/// skipped and counted in skipped (a note). Chunk T1.
pub fn parse(el: impl Into<Option<Node>>) -> (Body, i64) {
    let Some(el) = el.into() else {
        return (Body::default(), 0);
    };
    let mut p = Parser {
        cp: -1,
        pp: -1,
        ..Parser::default()
    };
    for c in el.children_seq() {
        match c.kind() {
            Kind::TextNode | Kind::CDataNode => p.text_node(&c.data()),
            Kind::ElementNode => match c.local() {
                vsdx_vsd::ELEM_CHAR_MARK => {
                    p.flush();
                    p.cp = p.ix(c);
                }
                vsdx_vsd::ELEM_PARA_MARK => p.pp = p.ix(c),
                vsdx_vsd::ELEM_TAB_MARK => {}
                vsdx_vsd::ELEM_FIELD => {
                    let field = p.ix(c);
                    p.flush();
                    if !p.cut {
                        let text = p.take(&c.text());
                        p.ensure();
                        p.terminated = false;
                        p.push_run(Run {
                            cp: p.cp,
                            text,
                            field,
                            ..Run::default()
                        });
                    }
                }
                _ => p.skipped += 1,
            },
            _ => {}
        }
    }
    p.flush();
    if p.started && p.paras.last().is_some_and(|l| l.runs.is_empty()) {
        p.paras.pop();
    }
    (
        Body {
            paras: p.paras,
            terminated: p.terminated,
        },
        p.skipped,
    )
}

/// Plain returns the body's text as find matches it and read's text
/// shows it: each paragraph followed by "\n" except the last, a break as
/// "\n", a tab as "\t", a field as its cached text. It does not restore
/// a trailing "\n" the stored text had (the model has no paragraph for
/// it). Chunk T1.
pub fn plain(b: &Body) -> String {
    let mut sb = String::new();
    for (i, para) in b.paras.iter().enumerate() {
        if i > 0 {
            sb.push('\n');
        }
        for r in &para.runs {
            if r.br {
                sb.push('\n');
            } else {
                sb.push_str(&r.text);
            }
        }
    }
    sb
}

/// Parser is the state of one parse: the closures of Go's Parse.
#[derive(Default)]
struct Parser {
    paras: Vec<Para>,
    buf: String,
    cp: i64,
    pp: i64,
    runes: i64,
    started: bool,
    terminated: bool,
    cut: bool,
    skipped: i64,
}

impl Parser {
    /// ensure starts a paragraph if none is open, taking the pp row set
    /// for it.
    fn ensure(&mut self) {
        if !self.started {
            self.paras.push(Para {
                pp: self.pp,
                runs: Vec::new(),
            });
            self.pp = -1;
            self.started = true;
        }
    }

    /// push_run appends r to the current paragraph.
    fn push_run(&mut self, r: Run) {
        if let Some(last) = self.paras.last_mut() {
            last.runs.push(r);
        }
    }

    /// flush ends the buffered text as one run of the current paragraph
    /// under the cp row in force; text separated only by a marker that
    /// is not a run boundary (pp, tp, unknown) is one run.
    fn flush(&mut self) {
        if !self.buf.is_empty() {
            let text = std::mem::take(&mut self.buf);
            self.push_run(Run {
                cp: self.cp,
                text,
                field: -1,
                ..Run::default()
            });
        }
    }

    /// ix reads a marker's IX, returning -1 and counting a skip when it
    /// is missing or not a non-negative integer.
    fn ix(&mut self, n: Node) -> i64 {
        match n.attr("IX").and_then(|v| gostd::strconv::atoi(&v).ok()) {
            Some(i) if i >= 0 => i,
            _ => {
                self.skipped += 1;
                -1
            }
        }
    }

    /// take counts s against MAX_TEXT, returns its prefix within the
    /// bound, and cuts (counting one skip) when s runs past it.
    fn take(&mut self, s: &str) -> String {
        let rc = s.chars().count() as i64;
        if self.runes + rc <= MAX_TEXT {
            self.runes += rc;
            return s.to_string();
        }
        let kept = prefix(s, MAX_TEXT - self.runes).to_string();
        self.cut_here();
        kept
    }

    /// cut_here records that the text reached the bound: one skip.
    fn cut_here(&mut self) {
        self.runes = MAX_TEXT;
        self.cut = true;
        self.skipped += 1;
    }

    /// write appends s to the open run, starting a paragraph if needed.
    fn write(&mut self, s: &str) {
        if !s.is_empty() {
            self.ensure();
            self.terminated = false;
            self.buf.push_str(s);
        }
    }

    /// emit writes one segment of seg_runes runes, seg, lying between
    /// separators (or at the end of a text node), counting it against
    /// MAX_TEXT as take does and cutting (counting one skip) when it
    /// runs past the bound; the separator after an over-long segment
    /// is then not handled by the caller.
    fn emit(&mut self, seg: &str, seg_runes: i64) {
        if self.runes + seg_runes <= MAX_TEXT {
            self.runes += seg_runes;
            self.write(seg);
            return;
        }
        let kept = prefix(seg, MAX_TEXT - self.runes);
        self.cut_here();
        self.write(kept);
    }

    /// text_node makes one pass over the runes of a text node: a line
    /// feed ends the current segment and starts a new paragraph, a
    /// U+2028 ends it with a line break in the paragraph; seg_start and
    /// seg_runes delimit the segment so far.
    fn text_node(&mut self, s: &str) {
        if self.cut {
            return;
        }
        let (mut seg_start, mut seg_runes) = (0, 0);
        for (i, r) in s.char_indices() {
            if r != '\n' && r != '\u{2028}' {
                seg_runes += 1;
                continue;
            }
            self.emit(&s[seg_start..i], seg_runes);
            if self.cut {
                return;
            }
            if self.runes >= MAX_TEXT {
                self.cut = true;
                self.skipped += 1;
                return;
            }
            self.runes += 1;
            self.flush();
            self.ensure();
            if r == '\n' {
                self.started = false;
                self.terminated = true;
            } else {
                self.terminated = false;
                self.push_run(Run {
                    cp: self.cp,
                    br: true,
                    field: -1,
                    ..Run::default()
                });
            }
            seg_start = i + r.len_utf8();
            seg_runes = 0;
        }
        self.emit(&s[seg_start..], seg_runes);
    }
}

/// prefix returns the first n characters of s.
fn prefix(s: &str, n: i64) -> &str {
    match s.char_indices().nth(n.max(0) as usize) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

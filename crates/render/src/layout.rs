use crate::*;
use geom::Pt;
use gostd::math::{greatest, least};
use std::rc::Rc;

/// TextBox is text to lay out in a block: Frame maps the block's space
/// (points, y down, origin at its top-left corner, W by H) to the page;
/// Margin is left, top, right and bottom; VAlign "top", "middle" or
/// "bottom"; Background "#RRGGBB" ("" for none), filled behind the
/// text at BgOpacity (0 is read as 1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBox {
    pub frame: geom::Affine,
    pub w: f64,
    pub h: f64,
    pub margin: [f64; 4],
    pub v_align: String,
    pub paras: Vec<TextPara>,
    pub background: String,
    pub bg_opacity: f64,
}

/// TextPara is one paragraph: Align "left", "center", "right" or
/// "justify" (laid out as left), Bullet a bullet text ("" for none),
/// LineSpacing the line height as a multiple of the largest font size
/// on the line (0 for the default, 1.2) and its runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextPara {
    pub align: String,
    pub bullet: String,
    pub line_spacing: f64,
    pub runs: Vec<TextRun>,
}

/// TextRun is a stretch of text in one style, or a line break (Br):
/// Font is the face name ("" for the default face), Size in points (0
/// for DefaultTextSize), Color "#RRGGBB" ("" for black).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub br: bool,
    pub font: String,
    pub size: f64,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

/// DefaultTextSize is the size of a run whose size is not derived:
/// 12 pt, the size of Visio's default text style.
pub const DEFAULT_TEXT_SIZE: f64 = 12.0;

/// defaultLineSpacing is the line height as a multiple of the font
/// size when a paragraph sets none: Visio's SpLine of -120%.
const DEFAULT_LINE_SPACING: f64 = 1.2;

/// MaxLines bounds the lines one text box lays out.
pub const MAX_LINES: usize = 4096;

/// piece is a run of text on a line, measured.
struct Piece<'a> {
    run: &'a TextRun,
    text: String,
    width: f64,
}

/// textLine is one laid-out line.
///
/// (Go: `textLine`)
struct Line<'a> {
    pieces: Vec<Piece<'a>>,
    width: f64,
    size: f64,
    para: &'a TextPara,
}

impl<'a> Piece<'a> {
    /// A measured piece of a run.
    fn new(run: &'a TextRun, text: &str) -> Piece<'a> {
        let width = text_width(&run.font, run.bold, run.italic, run_size(run), text);
        Piece {
            run,
            text: text.to_string(),
            width,
        }
    }
}

/// runSize returns a run's size, DefaultTextSize when not set.
fn run_size(r: &TextRun) -> f64 {
    if r.size > 0.0 {
        r.size
    } else {
        DEFAULT_TEXT_SIZE
    }
}

/// LayoutText lays b out: each paragraph is wrapped greedily at spaces
/// (a word wider than the line is cut between characters) to the
/// block's width less its margins, using the width tables (Carlito,
/// Liberation Sans or Liberation Serif metrics: an estimate of the
/// viewer's real font, so a line may end a word early or late), then
/// aligned in the block. It returns the text items and the strokes of
/// underlines and strikes, in page space, and notes on what it cut.
pub fn layout_text(b: &TextBox) -> (Vec<Item>, Vec<String>) {
    let avail = b.w - b.margin[0] - b.margin[2];
    let mut lines: Vec<Line> = Vec::new();
    let mut notes = Vec::new();
    for p in &b.paras {
        lines.extend(wrap_para(p, avail));
        if lines.len() > MAX_LINES {
            lines.truncate(MAX_LINES);
            notes.push("text cut at 4096 lines".to_string());
            break;
        }
    }
    let mut items = Vec::new();
    if lines.is_empty() {
        return (items, notes);
    }
    let mut total = 0.0;
    for l in &lines {
        total += line_height(l);
    }
    let mut top = b.margin[1];
    let inner = b.h - b.margin[1] - b.margin[3];
    match b.v_align.as_str() {
        "middle" | "" => top += (inner - total) / 2.0,
        "bottom" => top += inner - total,
        _ => {}
    }
    if !b.background.is_empty() {
        items.push(text_background(b, &lines, avail, top, total));
    }
    let mut y = top;
    for l in &lines {
        let h = line_height(l);
        let base = y + (h - l.size) / 2.0 + 0.8 * l.size;
        y += h;
        if l.pieces.is_empty() {
            continue;
        }
        let (x, anchor, start) = line_start(b, l, avail);
        let mut tl = TextLine {
            frame: b.frame,
            x,
            y: base,
            anchor: anchor.to_string(),
            spans: Vec::new(),
        };
        let mut px = start;
        for pc in &l.pieces {
            let r = pc.run;
            let size = run_size(r);
            let color = if r.color.is_empty() {
                "#000000"
            } else {
                &r.color
            };
            tl.spans.push(Span {
                text: pc.text.clone(),
                family: family(&r.font),
                size,
                color: color.to_string(),
                bold: r.bold,
                italic: r.italic,
            });
            for (on, dy) in [(r.underline, 0.12 * size), (r.strike, -0.28 * size)] {
                if !on || pc.width <= 0.0 {
                    continue;
                }
                let a = b.frame.apply(Pt {
                    x: px,
                    y: base + dy,
                });
                let e = b.frame.apply(Pt {
                    x: px + pc.width,
                    y: base + dy,
                });
                items.push(Item {
                    kind: STROKE_ITEM,
                    path: Path::default().move_to(a).line_to(e),
                    color: color.to_string(),
                    width: size / 16.0,
                    ..Default::default()
                });
            }
            px += pc.width;
        }
        items.push(Item {
            kind: TEXT_ITEM,
            text: Some(Rc::new(tl)),
            ..Default::default()
        });
    }
    (items, notes)
}

/// lineStart returns where line l of b is anchored: the x of its
/// anchor, the anchor ("start", "middle" or "end") and the x its text
/// starts at, for a line avail wide between the margins.
fn line_start(b: &TextBox, l: &Line, avail: f64) -> (f64, &'static str, f64) {
    match l.para.align.as_str() {
        "center" => {
            let x = b.margin[0] + avail / 2.0;
            (x, "middle", x - l.width / 2.0)
        }
        "right" => {
            let x = b.w - b.margin[2];
            (x, "end", x - l.width)
        }
        _ => (b.margin[0], "start", b.margin[0]),
    }
}

/// textBackground returns the fill of b's text background: the box
/// around its laid-out lines (from top, total high, each line from its
/// start to its width) grown by the block's margins and kept inside
/// the block, in b.Background at b.BgOpacity, marked data-role
/// text-background. Visio fills the text's own box with the margins
/// around it, not the whole block (docs/vsdx-design.md, Text blocks).
fn text_background(b: &TextBox, lines: &[Line], avail: f64, top: f64, total: f64) -> Item {
    let (mut x0, mut x1) = (b.w, 0.0);
    for l in lines.iter().filter(|l| !l.pieces.is_empty()) {
        let (_, _, start) = line_start(b, l, avail);
        (x0, x1) = (least(x0, start), greatest(x1, start + l.width));
    }
    if x1 < x0 {
        (x0, x1) = (b.margin[0], b.margin[0]);
    }
    let (x0, x1) = (
        greatest(x0 - b.margin[0], 0.0),
        least(x1 + b.margin[2], b.w),
    );
    let (y0, y1) = (
        greatest(top - b.margin[1], 0.0),
        least(top + total + b.margin[3], b.h),
    );
    let f = |x, y| b.frame.apply(Pt { x, y });
    Item {
        kind: FILL_ITEM,
        color: b.background.clone(),
        opacity: b.bg_opacity,
        path: polygon(&[f(x0, y0), f(x1, y0), f(x1, y1), f(x0, y1)]),
        attrs: vec![["data-role".to_string(), "text-background".to_string()]],
        ..Default::default()
    }
}

/// lineHeight returns a line's height: its largest size times the
/// paragraph's line spacing.
fn line_height(l: &Line) -> f64 {
    let ls = l.para.line_spacing;
    l.size * if ls > 0.0 { ls } else { DEFAULT_LINE_SPACING }
}

/// word is a breakable unit: a word and the spaces after it, possibly
/// in several runs.
#[derive(Default)]
struct Word<'a> {
    pieces: Vec<Piece<'a>>,
    /// without trailing spaces
    width: f64,
    /// width of the trailing spaces
    space: f64,
}

/// Wrap is a paragraph being broken into lines.
struct Wrap<'a> {
    lines: Vec<Line<'a>>,
    cur: Line<'a>,
}

impl<'a> Wrap<'a> {
    /// flush ends the current line.
    fn flush(&mut self) {
        let next = Line {
            pieces: Vec::new(),
            width: 0.0,
            size: 0.0,
            para: self.cur.para,
        };
        let mut cur = std::mem::replace(&mut self.cur, next);
        if cur.size == 0.0 {
            cur.size = DEFAULT_TEXT_SIZE;
        }
        // Trailing spaces do not count toward a line's width.
        if let Some(last) = cur.pieces.last_mut() {
            let trimmed = gostd::strings::trim_right_func(&last.text, gostd::unicode::is_space);
            if trimmed.len() != last.text.len() {
                let new = Piece::new(last.run, trimmed);
                cur.width -= last.width - new.width;
                *last = new;
            }
        }
        self.lines.push(cur);
    }

    /// add puts a word on the current line.
    fn add(&mut self, w: Word<'a>) {
        let cur = &mut self.cur;
        for pc in w.pieces {
            cur.size = greatest(cur.size, run_size(pc.run));
            match cur.pieces.last_mut() {
                Some(last) if std::ptr::eq(last.run, pc.run) => {
                    last.text += &pc.text;
                    last.width += pc.width;
                }
                _ => cur.pieces.push(pc),
            }
        }
        cur.width += w.width + w.space;
    }
}

/// wrapPara breaks a paragraph into lines no wider than avail.
fn wrap_para(p: &TextPara, avail: f64) -> Vec<Line<'_>> {
    let cur = Line {
        pieces: Vec::new(),
        width: 0.0,
        size: 0.0,
        para: p,
    };
    let mut o = Wrap {
        lines: Vec::new(),
        cur,
    };
    let mut words = split_words(p);
    if !p.bullet.is_empty()
        && let Some((w, _)) = words.first_mut()
        && let Some(first) = w.pieces.first()
    {
        let bullet = Piece::new(first.run, &format!("{} ", p.bullet));
        w.width += bullet.width;
        w.pieces.insert(0, bullet);
    }
    for (w, brk) in words {
        if brk {
            o.flush();
        }
        if w.pieces.is_empty() {
            continue;
        }
        if !o.cur.pieces.is_empty() && o.cur.width + w.width > avail + 1e-6 {
            o.flush();
        }
        if o.cur.pieces.is_empty() && w.width > avail + 1e-6 {
            for part in split_long(&w, avail) {
                if !o.cur.pieces.is_empty() {
                    o.flush();
                }
                o.add(part);
            }
            continue;
        }
        o.add(w);
    }
    if !o.cur.pieces.is_empty() || o.lines.is_empty() {
        o.flush();
    }
    o.lines
}

/// push ends the current word.
fn push<'a>(words: &mut Vec<(Word<'a>, bool)>, cur: &mut Word<'a>, pending_break: &mut bool) {
    words.push((std::mem::take(cur), std::mem::take(pending_break)));
}

/// splitWords cuts a paragraph's runs into words (each with its
/// trailing spaces), and whether a line break comes before each.
fn split_words(p: &TextPara) -> Vec<(Word<'_>, bool)> {
    let mut words = Vec::new();
    let mut cur = Word::default();
    let mut pending_break = false;
    for r in &p.runs {
        if r.br {
            push(&mut words, &mut cur, &mut pending_break);
            pending_break = true;
            continue;
        }
        let text = r.text.replace('\r', "");
        for seg in gostd::strings::split_after(&text, "\n") {
            let (seg, nl) = gostd::strings::cut_suffix(seg, "\n");
            let mut start = 0;
            let mut in_space = false;
            for (i, ch) in seg.char_indices() {
                let sp = ch == ' ' || ch == '\t';
                if in_space && !sp {
                    let pc = Piece::new(r, &seg[start..i]);
                    cur.space += pc.width;
                    cur.pieces.push(pc);
                    push(&mut words, &mut cur, &mut pending_break);
                    start = i;
                }
                if sp && !in_space {
                    if start < i {
                        let pc = Piece::new(r, &seg[start..i]);
                        cur.width += cur.space + pc.width;
                        cur.space = 0.0;
                        cur.pieces.push(pc);
                    }
                    start = i;
                }
                in_space = sp;
            }
            if start < seg.len() {
                let pc = Piece::new(r, &seg[start..]);
                if in_space {
                    cur.space += pc.width;
                } else {
                    cur.width += cur.space + pc.width;
                    cur.space = 0.0;
                }
                cur.pieces.push(pc);
            }
            if nl {
                push(&mut words, &mut cur, &mut pending_break);
                pending_break = true;
            }
        }
    }
    push(&mut words, &mut cur, &mut pending_break);
    words
}

/// splitLong cuts a word wider than avail into words that fit, between
/// characters (at least one character each).
fn split_long<'a>(w: &Word<'a>, avail: f64) -> Vec<Word<'a>> {
    let mut out = Vec::new();
    let mut cur = Word::default();
    for pc in &w.pieces {
        let r = pc.run;
        let size = run_size(r);
        let mut start = 0;
        let mut acc = 0.0;
        for (i, ch) in pc.text.char_indices() {
            let cw = rune_width(&r.font, r.bold, r.italic, ch) * size;
            if i > start && cur.width + acc + cw > avail + 1e-6 {
                cur.pieces.push(Piece {
                    run: r,
                    text: pc.text[start..i].to_string(),
                    width: acc,
                });
                cur.width += acc;
                out.push(std::mem::take(&mut cur));
                (start, acc) = (i, 0.0);
            }
            acc += cw;
        }
        if start < pc.text.len() {
            cur.pieces.push(Piece {
                run: r,
                text: pc.text[start..].to_string(),
                width: acc,
            });
            cur.width += acc;
        }
    }
    cur.space = w.space;
    cur.width -= w.space;
    if !cur.pieces.is_empty() {
        out.push(cur);
    }
    out
}

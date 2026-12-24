use crate::*;
use gostd::fmt::{U, q};
use gostd::{bail, strings};
use ooxml_tree::Node;
use pptx_derive::{DML, child, is};
use std::collections::HashMap;

gostd::sentinel! {
    /// ErrNoMatch: the text was not found.
    pub fn err_no_match = "text not found"
}

gostd::sentinel! {
    /// ErrManyMatches: the text was found more than once and all was not
    /// set.
    pub fn err_many_matches = "text found more than once; give occurrence, or all to replace every one"
}

gostd::sentinel! {
    /// ErrCrossing: a match crosses a paragraph or line break, an
    /// equation, a field, or content in mc:AlternateContent, which a
    /// replacement in one run cannot keep.
    pub fn err_crossing = "match cannot be replaced in place"
}

/// segment kinds in the searched text.
pub(crate) const SEG_RUN: i64 = 0;

pub(crate) const SEG_BREAK: i64 = 1;

pub(crate) const SEG_PARA: i64 = 2;

pub(crate) const SEG_EQ: i64 = 3;

/// seg maps a byte range of the searched text to its source.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Seg {
    pub(crate) kind: i64,
    /// byte offset in the searched text
    pub(crate) start: i64,
    /// paragraph index
    pub(crate) para: i64,
    /// item index in the paragraph (segRun, segBreak)
    pub(crate) item: i64,
    /// length in bytes
    pub(crate) n: i64,
}

/// match is one occurrence, as (item, byte offset) of its first byte and
/// of the byte after its last, within one paragraph.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Match {
    pub(crate) para: i64,
    pub(crate) ks: i64,
    pub(crate) os: i64,
    pub(crate) ke: i64,
    pub(crate) oe: i64,
}

/// Replace returns the bytes for the range from body's first a:p to its
/// last with every match of find replaced by with (all set), or the one
/// match (all unset), and the number of matches. The text replacing a
/// match goes in the run where the match starts, keeping that run's
/// formatting; runs a match spans into are merged into it, keeping what
/// follows the match in the last one. A line feed in with (or a carriage
/// return and line feed) is a line break, a:br, which splits that run.
/// Everything else keeps its bytes.
///
/// It fails when find is empty, is not found, is found more than once
/// without all or occurrence (which picks one match, counting from 1), or a match crosses a paragraph break, a line break, an
/// equation (U+FFFC in the searched text), a field (a:fld, whose text
/// PowerPoint regenerates) or content in mc:AlternateContent.
pub fn replace(
    body: Node,
    find: &str,
    with: &str,
    all: bool,
    occurrence: i64,
) -> std::result::Result<(Vec<u8>, i64), gostd::Error> {
    if find.is_empty() {
        bail!("empty find");
    }
    let i = ooxml_xmlscan::invalid_char_at(with);
    if i >= 0 {
        bail!("character {} cannot be stored in XML", U(rune_at(with, i)));
    }
    let paras: Vec<Node> = body.elements_seq().filter(|&c| is(c, DML, "p")).collect();
    let eqs = placeholders(body);
    let its: Vec<Vec<Item>> = paras.iter().map(|&p| items(p, None, &eqs)).collect();
    let (s, segs) = searched(&its, None);
    let mut ms: Vec<Match> = Vec::new();
    let mut from = 0;
    while let Some(i) = strings::index(&s[from..], find) {
        let (a, z) = (from + i, from + i + find.len());
        ms.push(locate(&segs, &its, a as i64, z as i64)?);
        from = z;
    }
    let count = ms.len() as i64;
    if count == 0 {
        let e = err_no_match();
        bail!(wrap e; "{e}: {}", q(find));
    }
    if occurrence > count {
        return Err(gostd::Error::of(OccurrenceError {
            find: find.to_string(),
            matches: count,
            want: occurrence,
        }));
    }
    if occurrence > 0 {
        ms = vec![ms[occurrence as usize - 1]];
    } else if count > 1 && !all {
        return Err(gostd::Error::of(ManyError {
            find: find.to_string(),
            matches: count,
        }));
    }
    let found = ms.len() as i64;
    let mut by_para: HashMap<i64, Vec<Match>> = HashMap::new();
    for m in ms {
        by_para.entry(m.para).or_default().push(m);
    }
    let mut out = Vec::new();
    let kids = body.children();
    let is_p = |c: &Node| is(*c, DML, "p");
    let (Some(first), Some(last)) = (kids.iter().position(is_p), kids.iter().rposition(is_p))
    else {
        return Ok((out, found));
    };
    let mut pi = 0;
    for &c in &kids[first..=last] {
        if !is_p(&c) {
            out.extend_from_slice(&c.raw());
            continue;
        }
        match by_para.get(&pi) {
            Some(m) => replace_para(&mut out, c, &its[pi as usize], m, with),
            None => out.extend_from_slice(&c.bytes()),
        }
        pi += 1;
    }
    Ok((out, found))
}

/// ManyError is ErrManyMatches with the number of matches.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ManyError {
    pub find: String,
    pub matches: i64,
}

impl gostd::ErrorValue for ManyError {
    fn message(&self) -> String {
        format!(
            "{}: {} occurs {} times",
            err_many_matches(),
            q(&self.find),
            self.matches
        )
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        vec![err_many_matches()]
    }
}

/// OccurrenceError is ErrNoMatch for an occurrence past the last match.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OccurrenceError {
    pub find: String,
    pub matches: i64,
    pub want: i64,
}

impl gostd::ErrorValue for OccurrenceError {
    fn message(&self) -> String {
        let times = if self.matches == 1 { "time" } else { "times" };
        format!(
            "{} occurs {} {times}, so there is no occurrence {}",
            q(&self.find),
            self.matches,
            self.want
        )
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        vec![err_no_match()]
    }
}

/// searched returns the text text.replace searches in paragraphs its, each
/// run's text through fold, and the source of its bytes: a line feed
/// between paragraphs, a vertical tab for a line break.
pub(crate) fn searched(its: &[Vec<Item>], fold: Option<fn(&str) -> String>) -> (String, Vec<Seg>) {
    let mut s = String::new();
    let mut segs: Vec<Seg> = Vec::new();
    for (pi, list) in its.iter().enumerate() {
        let para = pi as i64;
        if pi > 0 {
            segs.push(Seg {
                kind: SEG_PARA,
                start: s.len() as i64,
                para,
                item: 0,
                n: 1,
            });
            s.push('\n');
        }
        for (k, it) in list.iter().enumerate() {
            let (start, item) = (s.len() as i64, k as i64);
            if it.run.br {
                segs.push(Seg {
                    kind: SEG_BREAK,
                    start,
                    para,
                    item,
                    n: 1,
                });
                s.push('\x0b');
                continue;
            }
            if it.run.eq() {
                // U+FFFC, as in docx's selectable text: text either side
                // of an equation is not adjacent.
                segs.push(Seg {
                    kind: SEG_EQ,
                    start,
                    para,
                    item,
                    n: OBJ_CHAR.len_utf8() as i64,
                });
                s.push(OBJ_CHAR);
                continue;
            }
            if let Some(t) = it.text {
                match fold {
                    Some(fold) => s.push_str(&fold(&t.text())),
                    None => s.push_str(&t.text()),
                }
            }
            segs.push(Seg {
                kind: SEG_RUN,
                start,
                para,
                item,
                n: s.len() as i64 - start,
            });
        }
    }
    (s, segs)
}

/// locate maps the byte range [a, z) of the searched text to one
/// paragraph's items, failing when it crosses what a replacement cannot.
pub(crate) fn locate(
    segs: &[Seg],
    its: &[Vec<Item>],
    a: i64,
    z: i64,
) -> std::result::Result<Match, gostd::Error> {
    let e = err_crossing();
    let mut m = Match {
        para: -1,
        ..Default::default()
    };
    let k = segs.partition_point(|sg| sg.start + sg.n <= a);
    for sg in segs[k..].iter().take_while(|sg| sg.start < z) {
        if sg.n == 0 {
            continue; // an empty run inside the match: merged away
        }
        match sg.refused(its) {
            plan::refused::PARAGRAPH_BREAK => bail!(wrap e; "{e}: it crosses a paragraph break"),
            plan::refused::LINE_BREAK => bail!(wrap e; "{e}: it crosses a line break"),
            plan::refused::EQUATION => bail!(wrap e; "{e}: it crosses an equation"),
            plan::refused::ALTERNATE_CONTENT => {
                bail!(wrap e; "{e}: it touches content in mc:AlternateContent")
            }
            plan::refused::FIELD => {
                let it = &its[sg.para as usize][sg.item as usize];
                let typ = it.el.attr("type").unwrap_or_default();
                bail!(wrap e; "{e}: it touches a field (a:fld type {}), whose text PowerPoint regenerates; select only text beside it", q(&typ));
            }
            _ => {}
        }
        if m.para < 0 {
            (m.para, m.ks, m.os) = (sg.para, sg.item, a - sg.start);
        }
        (m.ke, m.oe) = (sg.item, z.min(sg.start + sg.n) - sg.start);
    }
    Ok(m)
}

/// replacePara writes paragraph p with the matches ms, in document order,
/// replaced.
pub(crate) fn replace_para(out: &mut Vec<u8>, p: Node, its: &[Item], ms: &[Match], with: &str) {
    let texts: Vec<_> = its
        .iter()
        .map(|it| it.text.map(|t| t.text().into_owned()).unwrap_or_default())
        .collect();
    let with = with.replace("\r\n", "\n");
    let mut changed = vec![None; its.len()]; // the lines of a run rewritten
    let mut removed = vec![false; its.len()];
    // The run a match starts in takes the text up to the next match that
    // starts in another run than this one ends in.
    for ms in ms.chunk_by(|m, next| m.ke == next.ks) {
        let run = ms[0].ks as usize;
        let mut lines = Vec::new();
        let mut text = texts[run][..ms[0].os as usize].to_string();
        for (j, m) in ms.iter().enumerate() {
            let (ke, oe) = (m.ke as usize, m.oe as usize);
            for (i, line) in with.split('\n').enumerate() {
                if i > 0 {
                    lines.push(std::mem::take(&mut text));
                }
                text += line;
            }
            text += match ms.get(j + 1) {
                Some(next) => &texts[ke][oe..next.os as usize],
                None => &texts[ke][oe..],
            };
            removed[m.ks as usize + 1..=ke].fill(true);
        }
        lines.push(text);
        changed[run] = Some(lines);
    }
    let idx: HashMap<Node, usize> = its.iter().enumerate().map(|(i, it)| (it.el, i)).collect();
    out.extend_from_slice(&p.start_tag());
    for c in p.children() {
        match idx.get(&c) {
            None => out.extend_from_slice(&c.raw()),
            Some(&i) if removed[i] => {}
            Some(&i) => match &changed[i] {
                Some(lines) => write_run_lines(out, c, its[i].text, lines),
                None => out.extend_from_slice(&c.bytes()),
            },
        }
    }
    out.extend_from_slice(&p.end_tag());
}

/// writeRunLines writes run r, whose a:t is t, once for each of lines, with
/// that line as its text, and a line break with the run's a:rPr (a:br)
/// between two lines. An empty line of several needs no run.
fn write_run_lines(out: &mut Vec<u8>, r: Node, t: Option<Node>, lines: &[String]) {
    for (i, s) in lines.iter().enumerate() {
        if i > 0 {
            write_break(out, r);
        }
        if !s.is_empty() || lines.len() == 1 {
            write_run_text(out, r, t, s);
        }
    }
}

/// writeBreak writes a line break with the formatting of run r: its a:rPr,
/// and the namespaces r declares, which that may use.
fn write_break(out: &mut Vec<u8>, r: Node) {
    let mut ns = r.attrs();
    ns.retain(|a| a.name == "xmlns" || a.name.starts_with("xmlns:"));
    let rpr = child(r, DML, "rPr").map(|n| n.raw().to_vec());
    let name = r.name().strip_suffix('r').unwrap_or_default().to_string() + "br";
    write_elem(out, &name, &ns, &rpr.unwrap_or_default());
}

/// writeRunText writes run r with the text of its a:t t replaced.
pub(crate) fn write_run_text(out: &mut Vec<u8>, r: Node, t: Option<Node>, s: &str) {
    out.extend_from_slice(&r.start_tag());
    for c in r.children() {
        match t {
            Some(t) if c == t => write_elem(out, t.name(), &t.attrs(), &ooxml_tree::escape_text(s)),
            _ => out.extend_from_slice(&c.raw()),
        }
    }
    out.extend_from_slice(&r.end_tag());
}

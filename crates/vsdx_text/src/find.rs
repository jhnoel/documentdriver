use crate::Body;

/// Why text.replace refuses a match: what it touches or crosses (vsdx
/// find's not_replaceable).
pub const REFUSED_FIELD: &str = "field";
pub const REFUSED_LINE_BREAK: &str = "line_break";
pub const REFUSED_PARAGRAPH_BREAK: &str = "paragraph_break";

/// Match is one occurrence of a text in a body: the paragraph, the run
/// where it starts and the byte offset in that run, and the run where it
/// ends and the byte offset past it in that run.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Match {
    pub para: usize,
    pub ks: usize,
    pub os: usize,
    pub ke: usize,
    pub oe: usize,
}

/// Segment maps a byte range of the plain text to its source: run item of
/// paragraph para, with why no match may touch it, "" when one may.
struct Segment {
    start: usize,
    n: usize,
    para: usize,
    item: usize,
    refused: &'static str,
}

/// find returns every occurrence of query in body's plain text, in order
/// and none overlapping another, or what it touches that a replacement
/// cannot keep. With fold, the runs' text is passed through it first, as
/// the caller has passed query, and offsets are in the folded text. An
/// empty query has no occurrence.
pub fn find(
    body: &Body,
    query: &str,
    fold: Option<fn(&str) -> String>,
) -> Vec<Result<Match, &'static str>> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut plain = String::new();
    let mut segs = Vec::new();
    for (para, p) in body.paras.iter().enumerate() {
        let mut add = |item, text: &str, refused| {
            segs.push(Segment {
                start: plain.len(),
                n: text.len(),
                para,
                item,
                refused,
            });
            plain.push_str(text);
        };
        if para > 0 {
            add(0, "\n", REFUSED_PARAGRAPH_BREAK);
        }
        for (item, run) in p.runs.iter().enumerate() {
            let refused = if run.field >= 0 { REFUSED_FIELD } else { "" };
            match fold {
                _ if run.br => add(item, "\n", REFUSED_LINE_BREAK),
                Some(fold) => add(item, &fold(&run.text), refused),
                None => add(item, &run.text, refused),
            }
        }
    }
    plain
        .match_indices(query)
        .map(|(a, _)| locate(&segs, a, a + query.len()))
        .collect()
}

/// locate maps the byte range [a, z) of the plain text to a match, or
/// says what it touches.
fn locate(segs: &[Segment], a: usize, z: usize) -> Result<Match, &'static str> {
    let k = segs.partition_point(|s| s.start + s.n <= a);
    let mut m: Option<Match> = None;
    for sg in segs[k..].iter().take_while(|s| s.start < z) {
        if sg.n == 0 {
            continue;
        }
        if !sg.refused.is_empty() {
            return Err(sg.refused);
        }
        let m = m.get_or_insert_with(|| Match {
            para: sg.para,
            ks: sg.item,
            os: a - sg.start,
            ke: 0,
            oe: 0,
        });
        (m.ke, m.oe) = (sg.item, z.min(sg.start + sg.n) - sg.start);
    }
    Ok(m.unwrap_or_default())
}

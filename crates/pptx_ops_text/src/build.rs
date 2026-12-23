use crate::*;
use gostd::fmt::q;
use ooxml_tree::{Attribute, Node};
use pptx_derive::{DML, EMU_PER_POINT, PML, REL, child, in_, is, round_emu};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrInexpressible is returned when HTML asks for something the builder
    /// cannot write from HTML alone (a picture bullet or a gradient text fill
    /// that the replaced paragraph or run does not already have).
    pub fn err_inexpressible = "not expressible from HTML"
}

gostd::sentinel! {
    /// ErrUnsupported is returned when a paragraph that must be rewritten
    /// holds content HTML does not show (an equation in mc:AlternateContent,
    /// or an element the paragraph schema does not list), which a rewrite
    /// would lose.
    pub fn err_unsupported = "paragraph holds content text.set cannot rewrite"
}

/// Build returns the a:p elements that make body show want, as XML bytes
/// for the range from body's first a:p to its last, and whether they differ
/// from the paragraphs there now.
///
/// Paragraphs whose HTML is unchanged keep their bytes. A changed
/// paragraph is paired with the one it replaces (see pairGap: by order
/// between unchanged ones when the counts agree, else by text similarity)
/// and keeps that paragraph's start tag, a:endParaRPr and
/// whatever its a:pPr says that HTML does not show; within it, runs whose
/// HTML is unchanged keep their bytes, and a new or changed run takes the
/// a:rPr of the old run covering where it starts (by the text before and
/// after the change) with the shown properties set as the HTML says. A
/// paragraph with no counterpart takes the a:pPr of the paragraph before
/// it (the one after it, when first), as pressing Enter does, and only
/// the HTML's run formatting. Nothing the HTML does not state is invented.
///
/// New elements use the DrawingML prefix in scope at body, or declare
/// prefix a on each new paragraph when none is.
pub fn build(
    body: impl Into<Option<Node>>,
    want: &Body,
) -> std::result::Result<(Vec<u8>, bool), gostd::Error> {
    build_with(body, want, None)
}

/// BuildWith is Build with the relationships of the body's part, through
/// which hyperlinks are read, reused or added (nil: links show as
/// unresolved and none can be created).
///
/// want's equations and fields are numbered as the body's (Run.Eq, Run.Fld;
/// see SetAt for placeholders as sent): each is written with its own bytes
/// where want places it (a field with the formatting want gives it), and
/// every one of the body must be in want.
pub fn build_with(
    body: impl Into<Option<Node>>,
    want: &Body,
    rels: Option<Rc<dyn Rels>>,
) -> std::result::Result<(Vec<u8>, bool), gostd::Error> {
    build_(body, want, rels, &BTreeMap::new())
}

/// build is Build with rels; the equations and fields gone lists
/// are left out of the result, and must not be in want.
pub(crate) fn build_(
    body: impl Into<Option<Node>>,
    want: &Body,
    rels: Option<Rc<dyn Rels>>,
    gone: &BTreeMap<Mark, bool>,
) -> std::result::Result<(Vec<u8>, bool), gostd::Error> {
    let Some(body) = body.into() else {
        let e = err_inexpressible();
        gostd::bail!(wrap e; "{e}: the text body is missing");
    };
    let olds: Vec<Node> = body.elements_seq().filter(|&c| is(c, DML, "p")).collect();
    let mut paras = want.paras.clone();
    for p in &mut paras {
        p.runs = canonical(&p.runs);
    }
    let b = new_builder(body, rels);
    let mut paras = numbered(&paras, b.held.counts());
    if paras.is_empty() {
        paras.push(Para {
            lvl: 1,
            ..Para::default()
        }); // the schema needs one a:p
    }
    b.check_placeholders(&paras, gone)?;
    let old_shown: Vec<Para> = olds
        .iter()
        .map(|&o| read_para(o, b.ctx.as_deref(), &b.eqs))
        .collect();
    let old_keys: Vec<String> = old_shown.iter().map(para_key).collect();
    let new_keys: Vec<String> = paras.iter().map(para_key).collect();
    let mut matched: Vec<Option<usize>> = vec![None; paras.len()]; // the old paragraph kept unchanged
    let mut pair: Vec<Option<usize>> = vec![None; paras.len()]; // the old paragraph rewritten
    for [o, n] in lcs(&old_keys, &new_keys) {
        matched[n] = Some(o);
    }
    // Pair the rest within each gap between matches.
    let old_text: Vec<String> = old_shown.iter().map(plain_text).collect();
    let (mut oi, mut ni) = (0, 0);
    while ni < paras.len() {
        if let Some(o) = matched[ni] {
            oi = o + 1;
            ni += 1;
            continue;
        }
        let nj = (ni..paras.len())
            .find(|&j| matched[j].is_some())
            .unwrap_or(paras.len());
        let oj = matched.get(nj).copied().flatten().unwrap_or(olds.len());
        let new_text: Vec<String> = paras[ni..nj].iter().map(plain_text).collect();
        for [o, n] in pair_gap(&old_text[oi..oj], &new_text) {
            pair[ni + n] = Some(oi + o);
        }
        ni = nj;
    }
    // A paragraph that goes away must not take content HTML does not
    // show with it.
    let mut kept = vec![false; olds.len()];
    for &o in matched.iter().flatten() {
        kept[o] = true;
    }
    for (k, &o) in olds.iter().enumerate() {
        if kept[k] {
            continue;
        }
        if let Some(el) = hidden_content(o) {
            let e = err_unsupported();
            gostd::bail!(wrap e; "{e}: paragraph {} holds <{}>, which HTML does not show; keep its HTML unchanged where it is (use xml.set to remove it)", k + 1, el.name());
        }
    }
    let mut out = Vec::new();
    if paras.len() == olds.len() && matched.iter().enumerate().all(|(i, &m)| m == Some(i)) {
        for o in &olds {
            out.extend(o.bytes());
        }
        return Ok((out, false));
    }
    // near is the old paragraph whose a:pPr an unpaired new paragraph
    // takes: the one matched or paired with the nearest new paragraph
    // before it, else after it; none if there is none.
    let from = |i: usize| matched[i].or(pair[i]).map(|o| olds[o]);
    let mut near = (0..paras.len()).find_map(from);
    for (i, p) in paras.iter().enumerate() {
        near = from(i).or(near);
        if let Some(o) = matched[i] {
            out.extend(olds[o].bytes());
            continue;
        }
        let written = match pair[i] {
            Some(o) => b.para(&mut out, olds[o], p, i as i64),
            None => b.new_para(&mut out, p, near),
        };
        written.map_err(|err| in_para(&err, i as i64))?;
    }
    Ok((out, true))
}

/// hiddenContent returns the first child of paragraph p that HTML does not
/// show and a rewrite would lose (an equation in mc:AlternateContent, or
/// an element the schema does not list), nil if none. An equation in the
/// paragraph itself is shown, as a placeholder: where it goes is the
/// html's to say.
pub(crate) fn hidden_content(p: Node) -> Option<Node> {
    let shown = |c| {
        ["pPr", "endParaRPr", "r", "br", "fld"]
            .iter()
            .any(|l| is(c, DML, l))
            || is_equation(c)
    };
    p.elements_seq().find(|&c| !shown(c))
}

/// plainText is a paragraph's text, line breaks as newlines, equations
/// and fields as U+FFFC.
pub(crate) fn plain_text(p: &Para) -> String {
    let mut b = String::new();
    for r in &p.runs {
        if r.br {
            b.push('\n');
        } else if r.held() {
            b.push(OBJ_CHAR);
        } else {
            b.push_str(&r.text);
        }
    }
    b
}

/// similarity is the share of the longer text that two texts have in
/// common at their start and end, in [0, 1]; two empty texts are alike.
pub(crate) fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let n = a.len().max(b.len());
    if n == 0 {
        return 1.0;
    }
    let (pre, suf) = common_ends(&a, &b);
    (pre + suf) as f64 / n as f64
}

/// common_ends returns how many elements a and b share at their start, and
/// how many of the rest at their end.
fn common_ends<T: PartialEq>(a: &[T], b: &[T]) -> (usize, usize) {
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    (pre, suf)
}

/// minSimilarity is the least similarity at which a changed paragraph in a
/// gap whose old and new counts differ is taken to replace an old one.
pub(crate) const MIN_SIMILARITY: f64 = 0.3;

/// pairGap pairs the changed paragraphs of one gap between unchanged
/// ones (old texts olds, new texts news) with the old paragraphs they
/// replace, in order. With as many new paragraphs as old, they pair by
/// order: nothing says one was inserted. Otherwise the pairing is the
/// order-keeping alignment of greatest total text similarity, using only
/// pairs at least minSimilarity alike, and the stretches between its pairs
/// with equal counts pair by order.
pub(crate) fn pair_gap(olds: &[String], news: &[String]) -> Vec<[usize; 2]> {
    let (m, n) = (olds.len(), news.len());
    if m == n {
        return (0..m).map(|k| [k, k]).collect();
    }
    if m == 0 || n == 0 || m.saturating_mul(n) > 1_000_000 {
        return Vec::new();
    }
    let mut best = vec![vec![0.0f64; n + 1]; m + 1];
    let sim = |i: usize, j: usize| similarity(&olds[i], &news[j]);
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            let mut v = best[i + 1][j].max(best[i][j + 1]);
            let s = sim(i, j);
            if s >= MIN_SIMILARITY {
                v = v.max(s + best[i + 1][j + 1]);
            }
            best[i][j] = v;
        }
    }
    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < m && j < n {
        let s = sim(i, j);
        if s >= MIN_SIMILARITY && best[i][j] == s + best[i + 1][j + 1] {
            pairs.push([i, j]);
            i += 1;
            j += 1;
        } else if best[i][j] == best[i + 1][j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    // Stretches between aligned pairs with equal counts pair by order.
    let mut out = Vec::new();
    let (mut pi, mut pj) = (0, 0);
    for k in 0..=pairs.len() {
        let [ei, ej] = pairs.get(k).copied().unwrap_or([m, n]);
        if ei - pi == ej - pj {
            out.extend((0..ei - pi).map(|d| [pi + d, pj + d]));
        }
        if k < pairs.len() {
            out.push([ei, ej]);
            (pi, pj) = (ei + 1, ej + 1);
        }
    }
    out
}

/// paraKey returns the HTML key for a paragraph without displayed colour values.
pub(crate) fn para_key(p: &Para) -> String {
    let mut w = String::new();
    render_para(&mut w, p, "p", false, "");
    w
}

/// runKey returns the HTML key for a run without displayed colour values.
pub(crate) fn run_key(r: &Run) -> String {
    if r.eq() {
        return format!("\0{}", eq_ref("", r)); // never a run's HTML
    }
    let mut w = String::new();
    render_run(&mut w, r, false, "", "");
    w
}

/// fmtKey returns the HTML key for a run carrying only formatting f.
pub(crate) fn fmt_key(f: &Fmt) -> String {
    let mut w = String::new();
    render_fmt(&mut w, "", f, false, "");
    w
}

/// lcs returns the index pairs (old, new) of a longest common subsequence
/// of a and b, in order.
pub(crate) fn lcs(a: &[String], b: &[String]) -> Vec<[usize; 2]> {
    let (n, m) = (a.len(), b.len());
    // Trim the common prefix and suffix first: the usual case is a small
    // change in a long body.
    let (pre, suf) = common_ends(a, b);
    let mut out: Vec<[usize; 2]> = (0..pre).map(|k| [k, k]).collect();
    let (a2, b2) = (&a[pre..n - suf], &b[pre..m - suf]);
    let (la, lb) = (a2.len(), b2.len());
    if la > 0 && lb > 0 && la.saturating_mul(lb) <= 4_000_000 {
        let mut t = vec![vec![0i32; lb + 1]; la + 1];
        for i in (0..la).rev() {
            for j in (0..lb).rev() {
                t[i][j] = if a2[i] == b2[j] {
                    t[i + 1][j + 1] + 1
                } else {
                    t[i + 1][j].max(t[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < la && j < lb {
            if a2[i] == b2[j] {
                out.push([pre + i, pre + j]);
                i += 1;
                j += 1;
            } else if t[i + 1][j] >= t[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    out.extend((0..suf).map(|k| [n - suf + k, m - suf + k]));
    out
}

/// builder writes elements with the DrawingML prefix in scope at a body.
#[derive(Clone)]
pub(crate) struct Builder {
    /// "" for the default namespace
    pub(crate) prefix: String,
    pub(crate) uri: &'static str,
    /// no prefix in scope: declare it on new paragraphs
    pub(crate) declare: bool,
    pub(crate) strict: bool,
    /// rels are the part's relationships (nil when not available) and ctx
    /// reads through them.
    pub(crate) rels: Option<Rc<dyn Rels>>,
    pub(crate) ctx: Option<Rc<dyn Ctx>>,
    pub(crate) body: Node,
    /// eqs numbers the body's equations and fields; held lists them.
    pub(crate) eqs: HashMap<Node, i64>,
    pub(crate) held: HeldList,
}

/// newBuilder returns a builder for writing elements under a body.
pub(crate) fn new_builder(body: Node, rels: Option<Rc<dyn Rels>>) -> Builder {
    let eqs = placeholders(body);
    let mut b = Builder {
        prefix: String::new(),
        uri: "",
        declare: false,
        strict: false,
        ctx: rels.clone().map(|r| r as Rc<dyn Ctx>),
        rels,
        body,
        held: held_by(&eqs),
        eqs,
    };
    for &u in DML {
        if let Some(p) = body.lookup_namespace(u) {
            (b.prefix, b.uri, b.strict) = (p.to_string(), u, u == DML[1]);
            return b;
        }
    }
    b.uri = DML[0];
    if in_(body, PML) && body.space() == PML[1] {
        (b.uri, b.strict) = (DML[1], true); // a strict body gets strict DrawingML
    }
    (b.prefix, b.declare) = ("a".into(), true);
    b
}

/// numbered returns paras with each placeholder Parse read and SetAt
/// has not resolved (Run.Ref, a data-ref as Render writes it,
/// equation:n or field:n) numbered as the one it names among the body's n;
/// one that names none is left unresolved, for checkPlaceholders to
/// refuse. paras itself is not changed.
pub(crate) fn numbered(paras: &[Para], n: Counts) -> Vec<Para> {
    let mut out = paras.to_vec();
    for r in out.iter_mut().flat_map(|p| &mut p.runs) {
        if let Some(m) = mark_in(&r.ref_, "", n) {
            r.resolve(m);
        }
    }
    out
}

impl Builder {
    /// checkPlaceholders checks that paras (want's paragraphs) place each
    /// equation and field of the body once and every one that gone does not
    /// list: one left out would be lost silently, and one placed twice would
    /// be duplicated.
    pub(crate) fn check_placeholders(
        &self,
        paras: &[Para],
        gone: &BTreeMap<Mark, bool>,
    ) -> std::result::Result<(), gostd::Error> {
        let n = self.held.counts();
        let mut placed = HashSet::new();
        for r in paras.iter().flat_map(|p| &p.runs).filter(|r| r.held()) {
            let e = err_unsupported();
            let m = r.mark();
            let kind = m.kind();
            if m.n == 0 {
                gostd::bail!(wrap e; "{e}: data-ref {} names no {kind} of the text", q(&r.ref_));
            }
            if m.n < 1 || m.n > n.of(m) {
                gostd::bail!(wrap e; "{e}: {kind} {} is not one of the text's {}", eq_ref("", r), n.of(m));
            }
            if gone.contains_key(&m) || !placed.insert(m) {
                gostd::bail!(wrap e; "{e}: {kind} {} placed twice, or placed and deleted", m.n);
            }
        }
        let refs: Vec<String> = n
            .all()
            .filter(|m| !placed.contains(m) && !gone.contains_key(m))
            .map(|m| m.address(""))
            .collect();
        if !refs.is_empty() {
            return Err(gostd::Error::of(MissingError { refs }));
        }
        Ok(())
    }

    /// name returns local with the builder's prefix when one is set.
    pub(crate) fn name(&self, local: &str) -> String {
        if self.prefix.is_empty() {
            local.to_string()
        } else {
            format!("{}:{local}", self.prefix)
        }
    }

    /// para rewrites old paragraph o to show p (the i'th new paragraph).
    pub(crate) fn para(
        &self,
        out: &mut Vec<u8>,
        o: Node,
        p: &Para,
        i: i64,
    ) -> std::result::Result<(), gostd::Error> {
        let at = |err: gostd::Error| gostd::errorf!(wrap err; "paragraph {}: {err}", i + 1);
        let mut body = self.p_pr(child(o, DML, "pPr"), p).map_err(at)?;
        self.runs(&mut body, o, &p.runs).map_err(at)?;
        if let Some(epr) = child(o, DML, "endParaRPr") {
            body.extend(epr.bytes());
        }
        write_elem(out, o.name(), &attrs_of(o), &body);
        Ok(())
    }

    /// newPara writes paragraph p with no counterpart, taking the a:pPr of
    /// from.
    pub(crate) fn new_para(
        &self,
        out: &mut Vec<u8>,
        p: &Para,
        from: Option<Node>,
    ) -> std::result::Result<(), gostd::Error> {
        let src = from.and_then(|f| child(f, DML, "pPr"));
        let mut body = self.p_pr(src, p)?;
        for r in &p.runs {
            body.extend(self.run(None, r)?);
        }
        let mut attrs = Vec::new();
        if self.declare {
            attrs.push(attribute(
                ooxml_tree::intern(&format!("xmlns:{}", self.prefix)),
                self.uri,
            ));
        }
        write_elem(out, &self.name("p"), &attrs, &body);
        Ok(())
    }

    /// runs writes the runs of a rewritten paragraph: old runs whose HTML is
    /// unchanged keep their bytes; the others take the a:rPr of the old run
    /// covering where they start.
    pub(crate) fn runs(
        &self,
        out: &mut Vec<u8>,
        o: Node,
        want: &[Run],
    ) -> std::result::Result<(), gostd::Error> {
        let its = items(o, self.ctx.as_deref(), &self.eqs);
        let old_keys: Vec<String> = its.iter().map(|it| run_key(&it.run)).collect();
        let new_keys: Vec<String> = want.iter().map(run_key).collect();
        let mut matched: Vec<Option<usize>> = vec![None; want.len()];
        for [o, n] in lcs(&old_keys, &new_keys) {
            matched[n] = Some(o);
        }
        let cover = coverer(&its, want);
        for (i, r) in want.iter().enumerate() {
            if let Some(k) = matched[i] {
                out.extend(its[k].el.bytes());
                continue;
            }
            let src = if r.br || r.held() {
                None
            } else {
                cover(i).map(|k| its[k].el)
            };
            out.extend(self.run(src, r)?);
        }
        Ok(())
    }
}

/// coverer returns, for each new run, the index of the old text item
/// covering the position where it starts, mapping positions through the
/// common prefix and suffix of the old and new texts; -1 if the old
/// paragraph has no text runs.
pub(crate) fn coverer<'a>(its: &'a [Item], want: &[Run]) -> impl Fn(usize) -> Option<usize> + 'a {
    // The characters of the runs, one after another, and where each starts.
    fn flat<'r>(runs: impl Iterator<Item = &'r Run>) -> (Vec<char>, Vec<usize>) {
        let (mut text, mut starts) = (Vec::new(), Vec::new());
        for r in runs {
            starts.push(text.len());
            if r.br {
                text.push('\0'); // never in shown text
            } else if r.held() {
                text.push(OBJ_CHAR);
            } else {
                text.extend(r.text.chars());
            }
        }
        (text, starts)
    }
    let (ot, old_start) = flat(its.iter().map(|it| &it.run));
    let (nt, new_start) = flat(want.iter());
    let (pre, suf) = common_ends(&ot, &nt);
    let (old_len, new_len) = (ot.len(), nt.len());
    move |i| {
        let k = new_start[i];
        let o = if k < pre {
            k
        } else if k >= new_len - suf {
            k + old_len - new_len
        } else {
            pre
        };
        let (mut last, mut first) = (None, None);
        for (j, it) in its.iter().enumerate() {
            if it.run.br || it.run.eq() {
                continue;
            }
            first = first.or(Some(j));
            let end = old_start.get(j + 1).copied().unwrap_or(old_len);
            if old_start[j] <= o {
                if o < end {
                    return Some(j);
                }
                last = Some(j);
            }
        }
        last.or(first)
    }
}

impl Builder {
    /// run writes one run, line break, equation or field; src is the old a:r
    /// or a:fld whose a:rPr it takes, or nil. An equation is the body's own
    /// a14:m, byte for byte, and a field its own a:fld, with the formatting r
    /// gives it (checkPlaceholders has checked their numbers).
    pub(crate) fn run(
        &self,
        src: Option<Node>,
        r: &Run,
    ) -> std::result::Result<Vec<u8>, gostd::Error> {
        if r.eq() {
            if r.eq < 1 || r.eq > self.held.eqs.len() as i64 {
                let e = err_unsupported();
                gostd::bail!(wrap e; "{e}: equation {} is not one of the text's", eq_ref("", r));
            }
            return Ok(self.held.eqs[r.eq as usize - 1].bytes());
        }
        if r.fld() {
            if r.fld < 1 || r.fld > self.held.flds.len() as i64 {
                let e = err_unsupported();
                gostd::bail!(wrap e; "{e}: field {} is not one of the text's", eq_ref("", r));
            }
            return self.field(self.held.flds[r.fld as usize - 1], &r.fmt);
        }
        let mut out = Vec::new();
        if r.br {
            write_elem(&mut out, &self.name("br"), &[], &[]);
            return Ok(out);
        }
        let mut body = self.r_pr(src.and_then(|s| child(s, DML, "rPr")), &r.fmt)?;
        let t = self.name("t");
        body.extend(format!("<{t}>").into_bytes());
        body.extend(ooxml_tree::escape_text(&r.text));
        body.extend(format!("</{t}>").into_bytes());
        write_elem(&mut out, &self.name("r"), &[], &body);
        Ok(out)
    }

    /// field writes the body's a:fld n with the formatting f: its own bytes
    /// when it already shows f, else with its a:rPr changed as run's is.
    fn field(&self, n: Node, f: &Fmt) -> std::result::Result<Vec<u8>, gostd::Error> {
        let rpr = child(n, DML, "rPr");
        if fmt_key(&rpr_shown(rpr, self.ctx.as_deref())) == fmt_key(f) {
            return Ok(n.bytes());
        }
        let mut body = self.r_pr(rpr, f)?; // the schema puts a:rPr first
        for c in n.children().into_iter().filter(|&c| Some(c) != rpr) {
            body.extend_from_slice(&c.raw());
        }
        let mut out = Vec::new();
        write_elem(&mut out, n.name(), &attrs_of(n), &body);
        Ok(out)
    }

    /// pPr writes the paragraph properties for p, starting from src (nil for
    /// none): src's bytes when it already shows p, else src with the shown
    /// properties set as p says. It writes nothing when there is nothing to
    /// say.
    pub(crate) fn p_pr(
        &self,
        src: Option<Node>,
        p: &Para,
    ) -> std::result::Result<Vec<u8>, gostd::Error> {
        const PPR: &str = "a:CT_TextParagraphProperties";
        let (mut oa, mut ol, mut ob, mut of) = (String::new(), 1, String::new(), PFmt::default());
        if let Some(src) = src {
            (oa, ol, ob) = ppr_shown(src);
            of = pfmt_shown(src, self.ctx.as_deref());
            if oa == p.algn && ol == p.lvl && ob == p.bullet && same_pf(&of, &p.pf) {
                return Ok(src.bytes());
            }
        }
        let f = &p.pf;
        let slots = p_pr_slots();
        let mut e = self.edit(src, "pPr", slots, P_PR_ATTRS);
        if oa != p.algn {
            if !p.algn.is_empty() {
                write_check(
                    "",
                    schema_value("data-algn: ", PPR, "algn", &p.algn)
                        .err()
                        .as_ref(),
                )?;
            }
            e.set_attr("algn", &p.algn);
        }
        if ol != p.lvl {
            let mut v = String::new();
            if p.lvl > 1 {
                write_check("", level(p.lvl).err().as_ref())?;
                v = (p.lvl - 1).to_string();
            }
            e.set_attr("lvl", &v);
        }
        for (attr, css, want, cur, neg) in [
            ("marL", "margin-left", &f.mar_l, &of.mar_l, false),
            ("marR", "margin-right", &f.mar_r, &of.mar_r, false),
            ("indent", "text-indent", &f.indent, &of.indent, true),
            ("defTabSz", "tab-size", &f.def_tab, &of.def_tab, false),
        ] {
            if want == cur {
                continue;
            }
            if !want.is_empty() {
                write_check(
                    &format!("{css}:"),
                    length_pt(want, neg, PPR, attr).2.as_ref(),
                )?;
            }
            let v = pt_emu(want).map_err(|err| gostd::errorf!(wrap err; "{attr}: {err}"))?;
            e.set_attr(attr, &v);
        }
        if f.dir != of.dir {
            e.set_attr(
                "rtl",
                match f.dir.as_str() {
                    "rtl" => "1",
                    "ltr" => "0",
                    _ => "",
                },
            );
        }
        for (el, css, want, cur) in [
            ("lnSpc", "line-height", &f.ln_spc, &of.ln_spc),
            ("spcBef", "margin-top", &f.spc_bef, &of.spc_bef),
            ("spcAft", "margin-bottom", &f.spc_aft, &of.spc_aft),
        ] {
            if want == cur {
                continue;
            }
            let mut xml = String::new();
            if !want.is_empty() {
                write_check(&format!("{css}:"), spacing(want).1.as_ref())?;
                let inner = self
                    .spacing(want)
                    .map_err(|err| gostd::errorf!(wrap err; "{el}: {err}"))?;
                xml = self.wrap(el, &inner);
            }
            e.replace_slot(slot_index(slots, el), &xml)?;
        }
        if !same_fill(&f.bu_clr, &of.bu_clr) {
            let el = match f.bu_clr.kind.as_str() {
                "text" => self.empty("buClrTx", &[]),
                "solid" => {
                    write_check(
                        "data-bu-color: ",
                        color_check(&f.bu_clr.color.color).err().as_ref(),
                    )?;
                    self.wrap("buClr", &self.color(&f.bu_clr.color))
                }
                _ => String::new(),
            };
            e.replace_slot(slot_index(slots, "buClr"), &el)?;
        }
        if f.bu_size != of.bu_size {
            if !f.bu_size.is_empty() && f.bu_size != "text" {
                write_check(
                    &format!("data-bu-size={}: ", q(&f.bu_size)),
                    bullet_size(&f.bu_size).1.as_ref(),
                )?;
            }
            let sized = |local: &str, n: &str, scale: i64| match undecimal(n, scale) {
                Some(x) => Ok(self.empty(local, &[attribute("val", &x.to_string())])),
                None => Err(gostd::errorf!("bullet size {}", q(&f.bu_size))),
            };
            let el = if f.bu_size == "text" {
                self.empty("buSzTx", &[])
            } else if let Some(n) = f.bu_size.strip_suffix('%') {
                sized("buSzPct", n, 3)?
            } else if let Some(n) = f.bu_size.strip_suffix("pt") {
                sized("buSzPts", n, 2)?
            } else {
                String::new()
            };
            e.replace_slot(slot_index(slots, "buSzPct"), &el)?;
        }
        if f.bu_font != of.bu_font {
            let el = match f.bu_font.as_str() {
                "" => String::new(),
                "text" => self.empty("buFontTx", &[]),
                font => self.empty("buFont", &[attribute("typeface", &font_family(font)?)]),
            };
            e.replace_slot(slot_index(slots, "buFont"), &el)?;
        }
        if ob != p.bullet || of.start_at != f.start_at {
            if !f.start_at.is_empty() && f.start_at != of.start_at {
                write_check("data-start: ", start_at(&f.start_at).err().as_ref())?;
            }
            let scheme = p.bullet.strip_prefix("autonum:");
            let el = if p.bullet.is_empty() {
                String::new()
            } else if p.bullet == "none" {
                self.empty("buNone", &[])
            } else if p.bullet == "picture" {
                let e = err_inexpressible();
                gostd::bail!(wrap e; "{e}: a picture bullet cannot be created from HTML");
            } else if p.bullet == "char:" && ob != p.bullet {
                write_check("", Some(&out_of_range("empty data-char")))?;
                String::new()
            } else if let Some(ch) = p.bullet.strip_prefix("char:") {
                self.empty("buChar", &[attribute("char", ch)])
            } else if let Some(scheme) = scheme {
                if ob != p.bullet {
                    write_check(
                        "",
                        schema_value("data-type: ", "a:CT_TextAutonumberBullet", "type", scheme)
                            .err()
                            .as_ref(),
                    )?;
                }
                let mut attrs = vec![attribute("type", scheme)];
                if !f.start_at.is_empty() {
                    attrs.push(attribute("startAt", &f.start_at));
                }
                self.empty("buAutoNum", &attrs)
            } else {
                String::new()
            };
            if !f.start_at.is_empty() && scheme.is_none() {
                let e = err_inexpressible();
                gostd::bail!(wrap e; "{e}: a start number needs an autonumbered bullet");
            }
            e.replace_slot(slot_index(slots, "buChar"), &el)?;
        }
        if f.tabs != of.tabs {
            let mut el = String::new();
            if !f.tabs.is_empty() {
                write_check("", tab_stops(&f.tabs).1.as_ref())?;
                let mut stops = String::new();
                for s in gostd::strings::fields(&f.tabs) {
                    let (pos, algn) = s.split_once(':').unwrap_or((s, ""));
                    let v = pt_emu(pos)
                        .map_err(|err| gostd::errorf!(wrap err; "tab stop {}: {err}", q(s)))?;
                    let mut attrs = vec![attribute("pos", &v)];
                    if !algn.is_empty() {
                        attrs.push(attribute("algn", algn));
                    }
                    stops.push_str(&self.empty("tab", &attrs));
                }
                el = self.wrap("tabLst", &stops);
            }
            e.replace_slot(slot_index(slots, "tabLst"), &el)?;
        }
        Ok(e.bytes())
    }
}

/// samePF reports whether two paragraph formats show the same, colours
/// compared as written.
pub(crate) fn same_pf(a: &PFmt, b: &PFmt) -> bool {
    fn key(f: &PFmt) -> [&String; 12] {
        [
            &f.ln_spc,
            &f.spc_bef,
            &f.spc_aft,
            &f.mar_l,
            &f.mar_r,
            &f.indent,
            &f.def_tab,
            &f.tabs,
            &f.dir,
            &f.start_at,
            &f.bu_font,
            &f.bu_size,
        ]
    }
    key(a) == key(b) && same_fill(&a.bu_clr, &b.bu_clr)
}

/// ptEMU turns a length shown in points ("18pt", "" for none) into its
/// EMU attribute value.
pub(crate) fn pt_emu(s: &str) -> std::result::Result<String, gostd::Error> {
    if s.is_empty() {
        return Ok(String::new());
    }
    match s
        .strip_suffix("pt")
        .and_then(|n| gostd::strconv::parse_float(n, 64).ok())
    {
        Some(x) => Ok(round_emu(x * EMU_PER_POINT as f64).0.to_string()),
        None => Err(gostd::errorf!("length {}: want points", q(s))),
    }
}

/// attribute returns an attribute with the given name and value.
fn attribute(name: &'static str, value: &str) -> Attribute {
    Attribute {
        name,
        value: value.to_string().into(),
    }
}

/// text_of returns written XML as text.
fn text_of(xml: Vec<u8>) -> String {
    gostd::fmt::s_bytes(&xml)
}

/// scaled turns attribute attr's value v, a decimal with the given unit,
/// into its integer count of 10^-scale.
fn scaled(
    attr: &str,
    v: &str,
    unit: &str,
    scale: i64,
) -> std::result::Result<String, gostd::Error> {
    match undecimal(v.strip_suffix(unit).unwrap_or(v), scale) {
        Some(x) => Ok(x.to_string()),
        None => Err(gostd::errorf!("{attr} {}", q(v))),
    }
}

impl Builder {
    /// wrap returns an element named local holding the XML inner.
    fn wrap(&self, local: &str, inner: &str) -> String {
        let name = self.name(local);
        format!("<{name}>{inner}</{name}>")
    }

    /// spacing writes the child of a CT_TextSpacing element for "150%"
    /// (a:spcPct in 1000ths of a percent) or "12pt" (a:spcPts in 100ths of a
    /// point).
    pub(crate) fn spacing(&self, s: &str) -> std::result::Result<String, gostd::Error> {
        let (local, x) = if let Some(v) = s.strip_suffix('%') {
            ("spcPct", undecimal(v, 3))
        } else if let Some(v) = s.strip_suffix("pt") {
            ("spcPts", undecimal(v, 2))
        } else {
            gostd::bail!("spacing {}: want N% or Npt", q(s));
        };
        match x {
            Some(x) => Ok(self.empty(local, &[attribute("val", &x.to_string())])),
            None => Err(gostd::errorf!("spacing {}", q(s))),
        }
    }

    /// rPr writes the run properties for f, starting from src as pPr does.
    pub(crate) fn r_pr(
        &self,
        src: Option<Node>,
        f: &Fmt,
    ) -> std::result::Result<Vec<u8>, gostd::Error> {
        const RPR: &str = "a:CT_TextCharacterProperties";
        let old = rpr_shown(src, self.ctx.as_deref());
        if let Some(src) = src
            && fmt_key(&old) == fmt_key(f)
        {
            return Ok(src.bytes());
        }
        let slots = r_pr_slots();
        let mut e = self.edit(src, "rPr", slots, R_PR_ATTRS);
        let tri = |v: &str| match v {
            "on" => "1",
            "off" => "0",
            _ => "",
        };
        if f.size != old.size {
            let mut v = String::new();
            if !f.size.is_empty() {
                write_check("font-size:", font_size(&format!("{}pt", f.size)).1.as_ref())?;
                let x = gostd::strconv::parse_float(&f.size, 64)
                    .map_err(|err| gostd::errorf!(wrap err; "font size {}: {err}", q(&f.size)))?;
                v = gostd::math::to_int((x * 100.0).round()).to_string();
            }
            e.set_attr("sz", &v);
        }
        if f.b != old.b {
            e.set_attr("b", tri(&f.b));
        }
        if f.i != old.i {
            e.set_attr("i", tri(&f.i));
        }
        if f.u != old.u {
            if !f.u.is_empty() {
                write_check("", schema_value("data-u: ", RPR, "u", &f.u).err().as_ref())?;
            }
            e.set_attr("u", &f.u);
        }
        if !same_fill(&f.fill, &old.fill) {
            let k = slot_index(slots, "solidFill");
            e.remove_slot(k);
            let el = match f.fill.kind.as_str() {
                "" => String::new(),
                "none" => self.empty("noFill", &[]),
                "solid" => {
                    write_check("color: ", color_check(&f.fill.color.color).err().as_ref())?;
                    self.wrap("solidFill", &self.color(&f.fill.color))
                }
                kind => {
                    let e = err_inexpressible();
                    gostd::bail!(wrap e; "{e}: a {kind} text fill cannot be created from HTML; keep the run's data-fill where it was");
                }
            };
            if !el.is_empty() {
                e.insert(k, &el)?;
            }
        }
        if f.has_font != old.has_font || f.font != old.font {
            let k = slot_index(slots, "latin");
            e.remove_slot(k);
            if f.has_font {
                e.insert(k, &self.empty("latin", &[attribute("typeface", &f.font)]))?;
            }
        }
        if f.strike != old.strike {
            if !f.strike.is_empty() {
                write_check(
                    "",
                    schema_value("data-strike: ", RPR, "strike", &f.strike)
                        .err()
                        .as_ref(),
                )?;
            }
            e.set_attr("strike", &f.strike);
        }
        if f.cap != old.cap {
            e.set_attr("cap", &f.cap);
        }
        if f.lang != old.lang {
            write_check("lang: ", check_lang(&f.lang).err().as_ref())?;
            e.set_attr("lang", &f.lang);
        }
        if f.baseline != old.baseline {
            let mut v = String::new();
            if !f.baseline.is_empty() {
                write_check("vertical-align:", baseline(&f.baseline).1.as_ref())?;
                v = scaled("baseline", &f.baseline, "%", 3)?;
            }
            e.set_attr("baseline", &v);
        }
        if f.spc != old.spc {
            let mut v = String::new();
            if !f.spc.is_empty() {
                write_check("letter-spacing:", letter_spacing(&f.spc).1.as_ref())?;
                v = scaled("spc", &f.spc, "pt", 2)?;
            }
            e.set_attr("spc", &v);
        }
        if !same_fill(&f.highlight, &old.highlight) {
            let mut el = String::new();
            if f.highlight.kind == "solid" {
                write_check(
                    "background-color: ",
                    color_check(&f.highlight.color.color).err().as_ref(),
                )?;
                el = self.wrap("highlight", &self.color(&f.highlight.color));
            }
            e.replace_slot(slot_index(slots, "highlight"), &el)?;
        }
        if f.link != old.link {
            self.link(&mut e, src, &old.link, &f.link)?;
        }
        Ok(e.bytes())
    }

    /// color writes a colour element with its modifiers. A system colour gets
    /// its displayed hex, when known, as lastClr: the value PowerPoint caches
    /// there and the views show.
    pub(crate) fn color(&self, c: &Color) -> String {
        let w = &c.color;
        let mut attrs = Vec::new();
        let name = match w.kind.as_str() {
            "srgb" => "srgbClr",
            "scheme" => "schemeClr",
            "sys" => "sysClr",
            "prst" => "prstClr",
            "hsl" => "hslClr",
            "scrgb" => "scrgbClr",
            _ => "",
        };
        match w.kind.as_str() {
            "srgb" | "scheme" | "sys" | "prst" => {
                attrs.push(attribute("val", &w.val));
                if w.kind == "sys" && !c.hex.is_empty() {
                    attrs.push(attribute("lastClr", &c.hex));
                }
            }
            "hsl" | "scrgb" => {
                let names = if w.kind == "hsl" {
                    ["hue", "sat", "lum"]
                } else {
                    ["r", "g", "b"]
                };
                attrs.extend(
                    names
                        .iter()
                        .zip(w.comp)
                        .map(|(n, v)| attribute(n, &v.to_string())),
                );
            }
            _ => {}
        }
        let mut mods = String::new();
        for m in &w.mods {
            let val = if m.val.is_empty() {
                Vec::new()
            } else {
                vec![attribute("val", &m.val)]
            };
            mods.push_str(&self.empty(&m.name, &val));
        }
        let mut out = Vec::new();
        write_elem(&mut out, &self.name(name), &attrs, mods.as_bytes());
        text_of(out)
    }
}

/// hlinkAttrs is the attribute order of CT_Hyperlink (ECMA-376
/// dml-main.xsd), used to place a tooltip.
pub(crate) static HLINK_ATTRS: &[&str] = &[
    "r:id",
    "invalidUrl",
    "action",
    "tgtFrame",
    "tooltip",
    "history",
    "highlightClick",
    "endSnd",
];

impl Builder {
    /// link makes the run properties e (read from rpr) hold the click
    /// hyperlink want instead of old: removed, its tooltip changed in place
    /// when the target stays, or a new a:hlinkClick to an external hyperlink
    /// relationship of the part (reused when one with the same target exists,
    /// else added with the next free id).
    pub(crate) fn link(
        &self,
        e: &mut ElemEdit,
        rpr: Option<Node>,
        old: &Link,
        want: &Link,
    ) -> std::result::Result<(), gostd::Error> {
        let k = slot_index(r_pr_slots(), "hlinkClick");
        if want.zero() {
            return e.replace_slot(k, "");
        }
        if !want.other.is_empty() {
            let e = err_inexpressible();
            gostd::bail!(wrap e; "{e}: a link shown as data-link={} cannot be created from HTML; keep it where it was", q(&want.other));
        }
        if old.href == want.href
            && let Some(h) = rpr.and_then(|r| child(r, DML, "hlinkClick"))
        {
            let mut he = self.edit(Some(h), "hlinkClick", &[], HLINK_ATTRS);
            he.set_attr("tooltip", &want.title);
            return e.replace_slot(k, &text_of(he.bytes()));
        }
        self.check_new_link(&want.href)?;
        let Some(rels) = &self.rels else {
            let e = err_inexpressible();
            gostd::bail!(wrap e; "{e}: a hyperlink needs the part's relationships");
        };
        let rid = rels.hyperlink(&want.href)?;
        let mut attrs = Vec::new();
        let in_scope = REL
            .iter()
            .find_map(|u| self.body.lookup_namespace(u).filter(|p| !p.is_empty()));
        let prefix = in_scope.unwrap_or_else(|| {
            attrs.push(attribute("xmlns:r", REL[usize::from(self.strict)]));
            "r"
        });
        attrs.push(attribute(ooxml_tree::intern(&format!("{prefix}:id")), &rid));
        if !want.title.is_empty() {
            attrs.push(attribute("tooltip", &want.title));
        }
        e.replace_slot(k, &self.empty("hlinkClick", &attrs))
    }

    /// empty returns an empty element named local with the given attributes.
    pub(crate) fn empty(&self, local: &str, attrs: &[Attribute]) -> String {
        let mut out = Vec::new();
        write_elem(&mut out, &self.name(local), attrs, &[]);
        text_of(out)
    }
}

/// elemEdit is an element being rewritten: its name, attributes and
/// children (as bytes, with their schema slots).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ElemEdit {
    pub(crate) name: String,
    pub(crate) attrs: Vec<Attribute>,
    pub(crate) attr_order: &'static [&'static str],
    pub(crate) kids: Vec<Kid>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Kid {
    pub(crate) b: Vec<u8>,
    /// schema slot; -1 unknown element
    pub(crate) slot: i64,
    /// false for text, comments and other non-elements
    pub(crate) elem: bool,
}

impl Builder {
    /// edit starts rewriting src (or a new element named local when src is
    /// nil).
    pub(crate) fn edit(
        &self,
        src: Option<Node>,
        local: &str,
        slots: &[Vec<String>],
        attr_order: &'static [&'static str],
    ) -> ElemEdit {
        let mut e = ElemEdit {
            name: self.name(local),
            attr_order,
            ..ElemEdit::default()
        };
        let Some(src) = src else {
            return e;
        };
        e.name = src.name().to_string();
        e.attrs = attrs_of(src);
        for c in src.children_seq() {
            if c.kind() != ooxml_tree::Kind::ElementNode {
                e.kids.push(Kid {
                    b: c.raw(),
                    slot: -1,
                    elem: false,
                });
                continue;
            }
            let slot = if in_(c, DML) {
                slot_index(slots, c.local())
            } else {
                -1
            };
            e.kids.push(Kid {
                b: c.bytes(),
                slot,
                elem: true,
            });
        }
        e
    }
}

impl ElemEdit {
    /// setAttr sets an attribute, or removes it when v is "". A new attribute
    /// goes before the first existing one the schema orders after it.
    pub(crate) fn set_attr(&mut self, name: &str, v: &str) {
        if let Some(i) = self.attrs.iter().position(|a| a.name == name) {
            if v.is_empty() {
                self.attrs.remove(i);
            } else {
                self.attrs[i].value = v.to_string().into();
            }
            return;
        }
        if v.is_empty() {
            return;
        }
        // An attribute the schema does not list ranks before every other.
        let rank = |n: &str| self.attr_order.iter().position(|&x| x == n);
        let r = rank(name);
        let at = self
            .attrs
            .iter()
            .position(|a| rank(a.name) > r)
            .unwrap_or(self.attrs.len());
        self.attrs
            .insert(at, attribute(ooxml_tree::intern(name), v));
    }

    /// replaceSlot removes every child element in slot k and, unless el is
    /// "", inserts el there.
    pub(crate) fn replace_slot(
        &mut self,
        k: i64,
        el: &str,
    ) -> std::result::Result<(), gostd::Error> {
        if k < 0 {
            gostd::bail!("slot not in the schema table");
        }
        self.remove_slot(k);
        if el.is_empty() {
            return Ok(());
        }
        self.insert(k, el)
    }

    /// removeSlot removes every child element in slot k.
    pub(crate) fn remove_slot(&mut self, k: i64) {
        self.kids.retain(|c| !(c.elem && c.slot == k));
    }

    /// insert places element bytes el of slot k as Handle.Ensure would: before
    /// the first child the schema orders after it, else after the last it
    /// orders before it; it fails when only unknown elements could fix the
    /// place.
    pub(crate) fn insert(&mut self, k: i64, el: &str) -> std::result::Result<(), gostd::Error> {
        let (mut at, mut before, mut unknown) = (None, None, false);
        for (i, c) in self.kids.iter().enumerate().filter(|(_, c)| c.elem) {
            if c.slot < 0 {
                unknown = true;
            } else if c.slot > k && at.is_none() {
                at = Some(i);
            } else if c.slot < k {
                before = Some(i);
            }
        }
        let at = match (at, before) {
            (Some(at), _) => at,
            (None, Some(before)) => before + 1,
            (None, None) if unknown => {
                let e = err_unsupported();
                gostd::bail!(wrap e; "{e}: cannot place <{el}> among elements the schema table does not know");
            }
            (None, None) => self.kids.len(),
        };
        self.kids.insert(
            at,
            Kid {
                b: el.as_bytes().to_vec(),
                slot: k,
                elem: true,
            },
        );
        Ok(())
    }

    /// bytes serialises the element, or nothing when it has no attributes and
    /// no children.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.attrs.is_empty() && self.kids.is_empty() {
            return out;
        }
        let body: Vec<u8> = self.kids.iter().flat_map(|c| &c.b).copied().collect();
        write_elem(&mut out, &self.name, &self.attrs, &body);
        out
    }
}

/// attrsOf returns the attributes written on a node.
pub(crate) fn attrs_of(n: Node) -> Vec<Attribute> {
    n.attrs()
}

/// writeElem writes an element with double-quoted attributes, in the
/// empty form when it has no content.
pub(crate) fn write_elem(out: &mut Vec<u8>, name: &str, attrs: &[Attribute], content: &[u8]) {
    out.push(b'<');
    out.extend(name.as_bytes());
    for a in attrs {
        out.push(b' ');
        out.extend(a.name.as_bytes());
        out.extend(b"=\"");
        out.extend(esc_attr(&a.value));
        out.push(b'"');
    }
    if content.is_empty() {
        out.extend(b"/>");
        return;
    }
    out.push(b'>');
    out.extend(content);
    out.extend(b"</");
    out.extend(name.as_bytes());
    out.push(b'>');
}

/// escAttr escapes an attribute value for double quotes, writing
/// whitespace other than space as references so it survives
/// normalisation.
pub(crate) fn esc_attr(s: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(s.len());
    for c in s.bytes() {
        match c {
            b'&' => b.extend(b"&amp;"),
            b'<' => b.extend(b"&lt;"),
            b'>' => b.extend(b"&gt;"),
            b'"' => b.extend(b"&quot;"),
            b'\t' => b.extend(b"&#9;"),
            b'\n' => b.extend(b"&#10;"),
            b'\r' => b.extend(b"&#13;"),
            c => b.push(c),
        }
    }
    b
}

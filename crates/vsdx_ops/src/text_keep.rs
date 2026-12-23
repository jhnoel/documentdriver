use crate::*;
use ooxml_tree::Kind;
use ooxml_tree::Node;
use vsdx_text::Match as ReplaceMatch;

/// Piece is a child of the stored Text; the text and CDATA ones carry
/// their decoded text (have) and where it starts in the whole.
struct Piece {
    n: Node,
    start: usize,
    have: std::borrow::Cow<'static, str>,
    want: String,
    edits: bool,
    dropped: bool,
    /// mark is a cp marker put back into this text node, tail bytes
    /// before the end of its new text (keepMark).
    mark: Option<(Vec<u8>, usize)>,
}

/// holding returns the index in pieces of the text node (one of texts)
/// holding the byte at offset at of the whole text.
fn holding(pieces: &[Piece], texts: &[usize], at: usize) -> Option<usize> {
    let k = texts.partition_point(|&i| pieces[i].start + pieces[i].have.len() <= at);
    texts.get(k).copied()
}

/// replaceInStored returns the Text element text.replace writes for a
/// shape whose shown Text is stored (its own, or its master's when the
/// shape shows the master's text and the element can be copied into
/// the page, portableText), of which body is the parse: the stored
/// element with only the matched spans replaced by with, so its
/// markers, its other text nodes and, inside a text or CDATA node that
/// changes, the stored bytes around each span (keepRawText, keepCDATA)
/// stay as stored: a CR LF, a character reference or an unescaped >
/// elsewhere is not rewritten (hunt7 #8). A match that crosses from one
/// text node to another drops what lies between them: the cp markers of
/// the runs the replace merges into the first (as applyReplace does), tp
/// markers, comments and processing instructions; when what follows the
/// merged run (a break, a field, the next paragraph) was under the
/// dropped cp, that marker goes back where the run ends. It reports
/// false, for the caller to emit the whole element, when stored is
/// nil, the stored text nodes do not spell body's text, a match crosses
/// an element other than a cp or tp marker (a pp marker the next
/// paragraph takes, or an unknown element), a put-back marker would cut
/// a reference or a CDATA section, or the edited element does not read
/// back as applyReplace's body (the final check).
pub(crate) fn replace_in_stored(
    stored: Option<Node>,
    body: &vsdx_text::Body,
    matches: &[ReplaceMatch],
    with: &str,
) -> Option<Vec<u8>> {
    let stored = stored?;
    // The body's text as the stored text nodes hold it (fields are fld
    // elements, outside them), and where each run starts in it.
    let mut b = String::new();
    let mut run_at: Vec<Vec<usize>> = Vec::with_capacity(body.paras.len());
    for (pi, para) in body.paras.iter().enumerate() {
        if pi > 0 {
            b.push('\n');
        }
        let mut starts = Vec::with_capacity(para.runs.len());
        for run in &para.runs {
            starts.push(b.len());
            if run.br {
                b.push('\u{2028}');
            } else if run.field < 0 && run.ref_.is_empty() {
                b.push_str(&run.text);
            }
        }
        run_at.push(starts);
    }
    if body.terminated {
        b.push('\n');
    }
    let mut pieces: Vec<Piece> = Vec::new();
    let mut texts = Vec::new();
    let mut all = String::new();
    for n in stored.children_seq() {
        let mut pc = Piece {
            n,
            start: all.len(),
            have: "".into(),
            want: String::new(),
            edits: false,
            dropped: false,
            mark: None,
        };
        if matches!(n.kind(), Kind::TextNode | Kind::CDataNode) {
            pc.have = n.data();
            pc.want = pc.have.to_string();
            texts.push(pieces.len());
            all.push_str(&pc.have);
        }
        pieces.push(pc);
    }
    if all != b {
        return None;
    }
    // Apply the matches from the last, so earlier offsets hold: a later
    // match never starts in a node an earlier one ends before.
    for (k, m) in matches.iter().enumerate().rev() {
        let from = run_at[m.para][m.ks] + m.os;
        let to = run_at[m.para][m.ke] + m.oe;
        let i = holding(&pieces, &texts, from)?;
        let j = holding(&pieces, &texts, to - 1)?;
        if j < i || pieces[i + 1..j.max(i + 1)].iter().any(|p| !droppable(p.n)) {
            return None;
        }
        // A match that merges runs drops the cp marker of the run it ends
        // in; what follows that run in the stored text (a break, a field,
        // the next paragraph) keeps that run's format by the marker put
        // back where the run ends.
        if m.ks != m.ke && needs_mark(body, *m) {
            let is_mark = |p: &&Piece| {
                p.n.kind() == Kind::ElementNode && p.n.local() == vsdx_vsd::ELEM_CHAR_MARK
            };
            let mark = pieces[i + 1..j.max(i + 1)]
                .iter()
                .rev()
                .find(is_mark)
                .map(|p| p.n);
            let end = run_at[m.para][m.ke] + body.paras[m.para].runs[m.ke].text.len();
            if matches
                .get(k + 1)
                .is_some_and(|next| run_at[next.para][next.ks] + next.os < end)
            {
                return None;
            }
            let q = holding(&pieces, &texts, end - 1)?;
            let q = &mut pieces[q];
            if q.mark.is_some() {
                return None;
            }
            q.mark = Some((mark?.bytes(), q.want.len() - (end - q.start)));
        }
        let (a, z) = (from - pieces[i].start, to - pieces[j].start);
        if i == j {
            let want = &mut pieces[i].want;
            *want = format!("{}{with}{}", &want[..a], &want[z..]);
        } else {
            pieces[i].want.truncate(a);
            pieces[i].want.push_str(with);
            pieces[j].want.drain(..z);
            pieces[j].edits = true;
            for p in &mut pieces[i + 1..j] {
                p.dropped = true;
            }
        }
        pieces[i].edits = true;
    }
    let mut out = stored.start_tag().into_owned();
    for pc in &pieces {
        if pc.dropped {
            continue;
        }
        let cdata = pc.n.kind() == Kind::CDataNode;
        let mut b = if !pc.edits {
            pc.n.bytes()
        } else if cdata {
            keep_cdata(pc.n.raw_string(), &pc.have, &pc.want)
        } else {
            keep_raw_text(
                pc.n.raw_string(),
                &pc.have,
                &pc.want,
                &ooxml_xmlscan::escape_text(&pc.want),
            )
            .into_bytes()
        };
        if let Some((mark, tail)) = &pc.mark {
            b = keep_mark(&b, &pc.want, mark, *tail, cdata)?;
        }
        out.extend_from_slice(&b);
    }
    out.extend_from_slice(&stored.end_tag());
    // The check: the edited element reads as the emitted one would (the
    // same paragraphs, runs and markers), else it is left to the emitted
    // form.
    let ns = std::collections::BTreeMap::from([(
        stored.prefix().to_string(),
        stored.space().to_string(),
    )]);
    let nodes = ooxml_tree::parse_fragment(&out, &ns).ok()?;
    let &[node] = nodes.as_slice() else {
        return None;
    };
    let got = vsdx_text::parse(node).0;
    same_body(
        &stored_form(&got),
        &stored_form(&apply_replace(body, matches, with)),
    )
    .then_some(out)
}

/// needsMark reports whether the run after the run match m ends in,
/// in body order (in its paragraph or the next one), is under that
/// run's cp while the run m starts in is under another: dropping the
/// marker of the end run would move that run's format too.
pub(crate) fn needs_mark(body: &vsdx_text::Body, m: ReplaceMatch) -> bool {
    let runs = &body.paras[m.para].runs;
    let cp = runs[m.ke].cp;
    if runs[m.ks].cp == cp {
        return false;
    }
    let after = runs
        .get(m.ke + 1)
        .or_else(|| body.paras[m.para + 1..].iter().find_map(|p| p.runs.first()));
    after.is_some_and(|r| r.cp == cp)
}

/// keepMark returns b, the stored bytes of a text node (a CDATA
/// section when cdata) decoding to want, with mark inserted where tail
/// bytes of want remain after it; a cut that falls inside a reference,
/// or inside a CDATA section, reports false.
pub(crate) fn keep_mark(
    b: &[u8],
    want: &str,
    mark: &[u8],
    tail: usize,
    cdata: bool,
) -> Option<Vec<u8>> {
    if tail == 0 {
        return Some([b, mark].concat());
    }
    if cdata {
        return None;
    }
    let cut = raw_cut(std::str::from_utf8(b).ok()?, want, want.len() - tail)?;
    Some([&b[..cut], mark, &b[cut..]].concat())
}

/// storedForm returns body as a Text element holding it reads back:
/// without empty text runs (they store nothing), and with a last
/// paragraph left with no runs dropped and the body marked terminated
/// (its line feed is what stays of it).
pub(crate) fn stored_form(body: &vsdx_text::Body) -> vsdx_text::Body {
    let mut out = body.clone();
    for p in &mut out.paras {
        p.runs
            .retain(|r| r.br || r.field >= 0 || !r.ref_.is_empty() || !r.text.is_empty());
    }
    if out.paras.last().is_some_and(|p| p.runs.is_empty()) && !out.terminated {
        out.paras.pop();
        out.terminated = !out.paras.is_empty();
    }
    out
}

/// droppable reports whether n, lying inside a match that crosses text
/// nodes, can go with the replaced text: a text or CDATA node, a
/// comment, a processing instruction, or a cp or tp marker of the Visio
/// main namespace.
pub(crate) fn droppable(n: Node) -> bool {
    match n.kind() {
        Kind::TextNode | Kind::CDataNode | Kind::CommentNode | Kind::PINode => true,
        Kind::ElementNode => {
            vsdx_vsd::is_main(n.space())
                && (n.local() == vsdx_vsd::ELEM_CHAR_MARK || n.local() == vsdx_vsd::ELEM_TAB_MARK)
        }
        _ => false,
    }
}

/// portableText reports whether eff, a master shape's Text, can be
/// copied as stored into page shape node: it is in node's namespace,
/// and neither it nor any element in it has a prefixed name or an
/// attribute in a namespace other than xml's (which the page part
/// might not declare), nor declares a namespace.
pub(crate) fn portable_text(eff: Node, node: Node) -> bool {
    if eff.space() != node.space() {
        return false;
    }
    let mut ok = true;
    eff.walk(&mut |n| {
        if ok && n.kind() == Kind::ElementNode {
            ok = n.prefix().is_empty()
                && !n.attr_names_seq().any(|name| {
                    name == "xmlns" || (name.contains(':') && !name.starts_with("xml:"))
                });
        }
        ok
    });
    ok
}

/// keepCDATA returns the bytes of a CDATA node, stored as raw, whose
/// text have becomes want: the common start and end of have and want
/// stay in CDATA sections as stored, and only the text between them is
/// written as escaped text. The section's own delimiters are cut from
/// raw (whose content is have) and reused around each kept part. The
/// result is bytes: where raw's content is longer than have (a CR LF),
/// a cut may fall inside a character, and the final check of
/// replaceInStored refuses it.
pub(crate) fn keep_cdata(raw: &str, have: &str, want: &str) -> Vec<u8> {
    let raw = raw.as_bytes();
    if have == want {
        return raw.to_vec();
    }
    let (p, s) = common_ends(have, want);
    let open = raw.len() - have.len() - 3;
    let (opener, closer) = (&raw[..open], &raw[raw.len() - 3..]);
    let mut b = Vec::new();
    if p > 0 {
        b.extend_from_slice(&raw[..open + p]);
        b.extend_from_slice(closer);
    }
    b.extend_from_slice(ooxml_xmlscan::escape_text(&want[p..want.len() - s]).as_bytes());
    if s > 0 {
        b.extend_from_slice(opener);
        b.extend_from_slice(&raw[open + have.len() - s..]);
    }
    b
}

/// keepRawText returns the bytes of a text node whose stored bytes raw
/// decode to have and whose new decoded text is want: the stored bytes
/// of the longest common start and end of have and want are kept, and
/// only the text between them is escaped anew (xmlscan.EscapeText).
/// When a cut cannot be placed on a boundary of raw (inside a
/// reference), it returns fallback, the node as emitted.
pub(crate) fn keep_raw_text(raw: &str, have: &str, want: &str, fallback: &str) -> String {
    if have == want {
        return raw.to_string();
    }
    let (p, s) = common_ends(have, want);
    match (raw_cut(raw, have, p), raw_cut(raw, have, have.len() - s)) {
        (Some(start), Some(end)) if start <= end => {
            format!(
                "{}{}{}",
                &raw[..start],
                ooxml_xmlscan::escape_text(&want[p..want.len() - s]),
                &raw[end..]
            )
        }
        _ => fallback.to_string(),
    }
}

/// commonEnds returns the lengths p and s of the longest common start
/// and end of have and want, not overlapping in either and each ending
/// on a rune boundary of both.
pub(crate) fn common_ends(have: &str, want: &str) -> (usize, usize) {
    let (h, w) = (have.as_bytes(), want.as_bytes());
    let mut p = h.iter().zip(w).take_while(|(a, b)| a == b).count();
    while !have.is_char_boundary(p) || !want.is_char_boundary(p) {
        p -= 1;
    }
    let mut s = h[p..]
        .iter()
        .rev()
        .zip(w[p..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !have.is_char_boundary(h.len() - s) {
        s -= 1;
    }
    (p, s)
}

/// rawCut returns the offset in raw (stored text bytes decoding to
/// have) at which the decoded text splits as have[:at] and have[at:]:
/// raw[:cut] decodes to the first and raw[cut:] to the second. It
/// searches for the shortest prefix decoding to at least at bytes and
/// checks the few offsets after it (a reference or CR LF is at most a
/// dozen bytes), and reports false when none splits exactly.
pub(crate) fn raw_cut(raw: &str, have: &str, at: usize) -> Option<usize> {
    let decode = ooxml_xmlscan::decode_text;
    if at == 0 {
        return (decode(raw) == have).then_some(0);
    }
    if at == have.len() {
        return (decode(raw) == have).then_some(raw.len());
    }
    // The decoded length of raw[..l]; the bytes of a character l cuts
    // decode to themselves.
    let decoded_len = |l: usize| {
        let whole = raw.floor_char_boundary(l);
        decode(&raw[..whole]).len() + (l - whole)
    };
    let (mut lo, mut hi) = (0, raw.len() + 1);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if decoded_len(mid) >= at {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let (head, tail) = have.as_bytes().split_at(at);
    (lo..=raw.len().min(lo + 12)).find(|&l| {
        raw.is_char_boundary(l)
            && decode(&raw[..l]).as_bytes() == head
            && decode(&raw[l..]).as_bytes() == tail
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vsdx_text::{Body, Para};

    #[test]
    fn keep_raw_text_decodes() {
        let raws = [
            "Shape A\r\n",
            "a &amp; b\r\nc",
            "x&#13;y",
            "&lt;&gt;&#x20AC;\r\n\r\n",
            "\r\n",
            "é&#233;é",
            "plain",
        ];
        let edits: [fn(&str) -> String; 8] = [
            |s| format!("Q{s}"),
            |s| format!("{s}Q"),
            |s| s.replacen('a', "QQZ", 1),
            |s| s.replacen('\n', "", 1),
            |s| s.replacen('&', "<&>", 1),
            |s| s.replacen('é', "e", 1),
            |_| String::new(),
            |s| s.to_string(),
        ];
        for raw in raws {
            let have = ooxml_xmlscan::decode_text(raw);
            for edit in edits {
                let want = edit(&have);
                let got = keep_raw_text(raw, &have, &want, &ooxml_xmlscan::escape_text(&want));
                assert_eq!(ooxml_xmlscan::decode_text(&got), want, "{raw:?} {got:?}");
            }
        }
        assert_eq!(
            keep_raw_text("Shape A\r\n", "Shape A\n", "QQZ A\n", "QQZ A\n"),
            "QQZ A\r\n"
        );
        assert_eq!(
            keep_raw_text("a&#32;b\r\n", "a b\n", "a c\n", "a c\n"),
            "a&#32;c\r\n"
        );
    }

    /// merge_runs joins adjacent text runs of one cp in each paragraph.
    fn merge_runs(body: Body) -> Body {
        let mut out = Body {
            terminated: body.terminated,
            ..Default::default()
        };
        for p in body.paras {
            let mut q = Para {
                pp: p.pp,
                ..Default::default()
            };
            for r in p.runs {
                match q.runs.last_mut() {
                    Some(l) if !r.br && r.field < 0 && !l.br && l.field < 0 && l.cp == r.cp => {
                        l.text += &r.text
                    }
                    _ => q.runs.push(r),
                }
            }
            out.paras.push(q);
        }
        out
    }

    /// An element edited in place parses to the body apply_replace
    /// builds, over texts spelled with CR LF, references, CDATA,
    /// comments and markers; both paths are exercised.
    #[test]
    fn replace_in_stored_matches_emitted() {
        let pieces = [
            "ab",
            "b\r\nc",
            "a&#98;c",
            "<![CDATA[ba]]>",
            "<!--x-->",
            "<cp IX='1'/>",
            "<cp IX='0'/>",
            "<tp IX='0'/>",
            "<pp IX='1'/>",
            " ",
            "c",
            "&amp;b",
            "\n",
            "<?p q?>",
            "é",
            "<![CDATA[é\r\nb]]>",
        ];
        let mut state = 7u64;
        let mut next = |n: usize| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as usize % n
        };
        let (mut edited, mut emitted) = (0, 0);
        for _ in 0..400 {
            let inner: String = (0..2 + next(7))
                .map(|_| pieces[next(pieces.len())])
                .collect();
            let src = format!("<Text xmlns='{}'>{inner}</Text>", vsdx_vsd::NS_MAIN2012);
            let stored = ooxml_tree::parse(src.as_bytes()).unwrap().root().unwrap();
            let body = vsdx_text::parse(stored).0;
            let plain = vsdx_text::plain(&body);
            for (i, _) in plain.char_indices() {
                for n in 1..=4 {
                    let Some(sel) = plain.get(i..i + n) else {
                        continue;
                    };
                    let Ok(matches) = replace_matches(&body, sel) else {
                        continue;
                    };
                    for with in ["".to_string(), "Q<&".to_string(), format!("{sel}z")] {
                        let Some(got) = replace_in_stored(Some(stored), &body, &matches, &with)
                        else {
                            emitted += 1;
                            continue;
                        };
                        edited += 1;
                        let out = vsdx_text::parse(ooxml_tree::parse(&got).unwrap().root()).0;
                        let want = apply_replace(&body, &matches, &with);
                        assert_eq!(
                            merge_runs(stored_form(&out)),
                            merge_runs(stored_form(&want)),
                            "{src:?} {sel:?} {with:?}"
                        );
                    }
                }
            }
        }
        assert!(
            edited > 0 && emitted > 0,
            "edited {edited}, emitted {emitted}"
        );
    }
}

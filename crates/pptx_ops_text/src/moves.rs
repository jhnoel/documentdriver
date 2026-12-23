use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;

/// ParaKeys returns a key for each paragraph of body, equal for two
/// paragraphs that show the same HTML; none for a nil body. The key of a
/// paragraph with an equation is "": its HTML names the equation by its
/// number in the body, which an edit changes. A field, which shows its text
/// too, is keyed by that text.
pub fn para_keys(body: Option<Node>, ctx: Option<&dyn Ctx>) -> Vec<String> {
    let paras = body.map(|b| read_body_with(b, ctx).paras);
    let key = |mut p: Para| {
        if p.runs.iter().any(Run::eq) {
            return String::new();
        }
        for r in p.runs.iter_mut().filter(|r| r.fld()) {
            r.fld = 0;
            r.text.insert(0, OBJ_CHAR);
        }
        para_key(&p)
    };
    paras.unwrap_or_default().into_iter().map(key).collect()
}

/// Moves returns, for each paragraph of olds (ParaKeys before an edit),
/// its index among news (after it), None where that is not certain: the
/// paragraph is not kept as it was, it has an equation (the key ""), or
/// paragraphs that show the same were added or left out, so that which of
/// them it is cannot be told.
pub fn moves(olds: &[String], news: &[String]) -> Vec<Option<usize>> {
    let kept = lcs(olds, news);
    let mut seen: HashMap<&str, [usize; 3]> = HashMap::new(); // before, after, kept
    for k in olds {
        seen.entry(k).or_default()[0] += 1;
    }
    for k in news {
        seen.entry(k).or_default()[1] += 1;
    }
    for [o, _] in &kept {
        seen.entry(&olds[*o]).or_default()[2] += 1;
    }
    let mut out = vec![None; olds.len()];
    for [o, n] in kept {
        let [was, is, held] = seen[olds[o].as_str()];
        if !olds[o].is_empty() && was == is && was == held {
            out[o] = Some(n);
        }
    }
    out
}

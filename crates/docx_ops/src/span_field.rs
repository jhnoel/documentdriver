use docx_model::LeafKind;
use ooxml_tree::Node;
use std::collections::HashMap;

// Complex fields: the runs from a begin w:fldChar over the instruction,
// a separate w:fldChar and the result to an end w:fldChar. An update
// writes the result anew, so what an operation adds beside the result
// goes beside the whole field.

/// fieldMarks calls visit with the kind of every w:fldChar of n that
/// belongs to its paragraph, in document order: of an mc:AlternateContent
/// only the effective branch's, none of a nested paragraph or an object.
fn field_marks(n: Node, visit: &mut dyn FnMut(&str)) {
    field_walk(n, &mut |c, entering| {
        if entering && docx_model::is_w(c, "fldChar") {
            visit(&docx_model::attr_or(c, "fldCharType"));
        }
    });
}

/// fieldWalk calls visit before (true) and after (false) n and each element
/// below it that fieldMarks looks at.
fn field_walk(n: Node, visit: &mut dyn FnMut(Node, bool)) {
    visit(n, true);
    if docx_model::is_local(n, "AlternateContent") {
        if let Some(b) = docx_model::alternate_content_branch(n) {
            field_walk(b, visit);
        }
    } else {
        for c in n.elements_seq() {
            match docx_model::classify(c) {
                LeafKind::KindStory
                | LeafKind::KindObject
                | LeafKind::KindProps
                | LeafKind::KindText => {
                    visit(c, true);
                    visit(c, false);
                }
                _ => field_walk(c, visit),
            }
        }
    }
    visit(n, false);
}

/// showsNothing reports whether n holds no text, object or unknown content.
fn shows_nothing(n: Node) -> bool {
    let mut shows = false;
    n.walk(&mut |c| {
        if shows || !docx_model::is_element(c) {
            return false;
        }
        match docx_model::classify(c) {
            LeafKind::KindMarker | LeafKind::KindProps => false,
            LeafKind::KindText => {
                shows = !docx_model::text_content(c).is_empty();
                false
            }
            LeafKind::KindWrapper => true,
            _ => {
                shows = true;
                false
            }
        }
    });
    !shows
}

/// fieldGap is what encloses a point between two elements of a paragraph:
/// the begin mark of the innermost field open there, which stands for the
/// ones around it too; how many fields begun in an earlier paragraph end
/// after it; and whether it lies in the instruction of one of them.
#[derive(Clone, Copy, Default)]
struct FieldGap {
    open: Option<Node>,
    late: i64,
    instruction: bool,
}

impl FieldGap {
    /// sameFields returns what two points in the same fields share.
    fn same_fields(&self) -> (Option<Node>, i64) {
        (self.open, self.late)
    }
}

/// gapsBeside returns what encloses the points of paragraph p just after
/// (after) or just before each of nodes, in one walk of p.
fn gaps_beside(p: Node, nodes: &[Node], after: bool) -> HashMap<Node, FieldGap> {
    let mut gaps: HashMap<Node, FieldGap> =
        nodes.iter().map(|&n| (n, FieldGap::default())).collect();
    // For each point passed, the marks before it of fields begun in an
    // earlier paragraph: ends and separates.
    let mut passed: HashMap<Node, (i64, i64)> = HashMap::new();
    let (mut ends, mut separates) = (0, 0);
    // The open fields: the begin mark, and whether the result has begun.
    let mut stack: Vec<(Node, bool)> = Vec::new();
    let mut instructions = 0; // the open fields whose result has not begun
    field_walk(p, &mut |c, entering| {
        if entering != after
            && let Some(gap) = gaps.get_mut(&c)
        {
            gap.open = stack.last().map(|f| f.0);
            gap.instruction = instructions > 0;
            passed.insert(c, (ends, separates));
        }
        if !entering || !docx_model::is_w(c, "fldChar") {
            return;
        }
        match &*docx_model::attr_or(c, "fldCharType") {
            "begin" => {
                stack.push((c, false));
                instructions += 1;
            }
            "separate" => match stack.last_mut() {
                Some((_, result)) if !*result => {
                    *result = true;
                    instructions -= 1;
                }
                Some(_) => {}
                None => separates += 1,
            },
            "end" => match stack.pop() {
                Some((_, false)) => instructions -= 1,
                Some(_) => {}
                None => ends += 1,
            },
            _ => {}
        }
    });
    for (n, (ends_before, separates_before)) in passed {
        if let Some(gap) = gaps.get_mut(&n) {
            gap.late = ends - ends_before;
            gap.instruction |= separates > separates_before;
        }
    }
    gaps
}

/// outOfFields returns the siblings of n in paragraph p that end (after) or
/// begin the fields whose result n is the last or the first content of,
/// innermost field first: beside each of them is outside that field. None
/// is given that lies in another field's instruction.
fn out_of_fields(p: Node, n: Node, after: bool) -> Vec<Node> {
    let step = |n: Node| {
        if after {
            n.next_sibling()
        } else {
            n.prev_sibling()
        }
    };
    let (want, stop) = if after {
        ("end", "begin")
    } else {
        ("begin", "end")
    };
    let mut out = Vec::new();
    let mut next = step(n);
    while let Some(s) = next {
        next = step(s);
        if !docx_model::is_element(s) {
            continue;
        }
        if !shows_nothing(s) {
            break;
        }
        let (mut wanted, mut stopped) = (false, false);
        field_marks(s, &mut |kind| {
            wanted |= kind == want;
            stopped |= kind == stop;
        });
        if stopped {
            break;
        }
        if wanted {
            out.push(s);
        }
    }
    if !out.is_empty() {
        let gaps = gaps_beside(p, &out, after);
        out.retain(|s| !gaps[s].instruction);
    }
    out
}

/// besideField returns the element to place new content beside instead of
/// n: the last of outOfFields, or n when it ends (begins) no field's result.
pub(crate) fn beside_field(p: Node, n: Node, after: bool) -> Node {
    out_of_fields(p, n, after).pop().unwrap_or(n)
}

/// rangeEdges returns the elements the markers of a range over first to
/// last of paragraph p go beside: first and last, or, where they begin and
/// end field results, the outermost elements outside those fields that
/// leave both markers in the same fields.
pub(crate) fn range_edges(p: Node, first: Node, last: Node) -> (Node, Node) {
    let mut starts = vec![first];
    starts.extend(out_of_fields(p, first, false));
    let mut ends = vec![last];
    ends.extend(out_of_fields(p, last, true));
    if starts.len() + ends.len() == 2 {
        return (first, last);
    }
    let gaps = gaps_beside(p, &ends, true);
    let outermost: HashMap<_, Node> = ends.iter().map(|e| (gaps[e].same_fields(), *e)).collect();
    let gaps = gaps_beside(p, &starts, false);
    for s in starts.iter().rev() {
        if let Some(&e) = outermost.get(&gaps[s].same_fields()) {
            return (*s, e);
        }
    }
    (first, last)
}

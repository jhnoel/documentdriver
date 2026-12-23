use crate::*;
use std::collections::HashSet;

/// TableCheck gives the refusals of the style css of a table, row or cell
/// element tag.
pub type TableCheck<'a> = &'a dyn Fn(&str, &str) -> Vec<gostd::Error>;

/// tableAttrErr refuses HTML's table formatting attribute attr on element
/// tag in document HTML, naming the style property or operation that does
/// what it asks.
pub(crate) fn table_attr_err(tag: &str, attr: &str) -> gostd::Error {
    fault(
        format!("@{attr}"),
        format!(
            "unsupported table formatting attribute {attr} on <{tag}>: {}",
            table_attr_instead(tag, attr)
        ),
    )
}

/// tableAttrInstead says what to write for table formatting attribute attr
/// on element tag.
fn table_attr_instead(tag: &str, attr: &str) -> &'static str {
    match attr {
        "style" => "write the style on each <tr>, <td> or <th>",
        "class" if tag == "table" => "a table style is set by table.format style",
        "class" => "write class on the paragraphs in the cells",
        "border" | "rules" | "frame" => {
            "write border:0.5pt solid #000000 in the style of the <table> (table.format borders) or of each <td> or <th> (cell.format borders)"
        }
        "cellpadding" => "write it on the <table>, or padding in its style (table.format padding)",
        "cellspacing" => {
            "write border-collapse:separate;border-spacing:2pt in the style of the <table> (table.format cell_spacing)"
        }
        "width" => {
            "write width in the style of the <table> (table.format width) or of the <td> or <th> (cell.format width)"
        }
        "height" => "write height in the style of the <tr> (row.format height)",
        "align" => match tag {
            "table" => {
                "write margin-left and margin-right in its style: auto auto (center), auto 0 (right) or 0 auto (left) (table.format alignment)"
            }
            "td" | "th" => "write text-align in its style (paragraph.format alignment)",
            _ => "write text-align in the style of each <td> or <th> (paragraph.format alignment)",
        },
        "valign" => {
            "write vertical-align in the style of each <td> or <th> (cell.format vertical_alignment)"
        }
        // bgcolor and background.
        _ => {
            "write background-color in the style of the <table> or of each <td> or <th> (cell.format fill)"
        }
    }
}

/// StyleRefusals are the refusals of every style property and attribute of
/// document HTML input, in document order, each kind of
/// fault once for an element; table gives those of the style of a table,
/// row or cell element. Input that does not parse has none.
pub fn style_refusals(input: &str, table: TableCheck<'_>) -> Vec<gostd::Error> {
    let mut r = Refusals {
        table,
        seen: HashSet::new(),
        out: Vec::new(),
    };
    if let Ok(root) = parse_html(input, true) {
        r.node(&root);
    }
    r.out
}

/// refusals gathers the refusals of a tree.
struct Refusals<'a> {
    table: TableCheck<'a>,
    /// The element and message of each refusal kept.
    seen: HashSet<(String, String)>,
    out: Vec<gostd::Error>,
}

impl Refusals<'_> {
    /// add keeps the refusals of element tag not kept yet.
    fn add(&mut self, tag: &str, errs: impl IntoIterator<Item = gostd::Error>) {
        for err in errs {
            if self.seen.insert((tag.into(), err.to_string())) {
                self.out.push(err);
            }
        }
    }

    /// node adds the refusals of n and of what is in it. The parser bounds
    /// the depth.
    fn node(&mut self, n: &htmlx::Node) {
        let tag = &n.tag[..];
        if tag == "head" || tag == "opaque" {
            return; // not content the lowering styles
        }
        let styled = one_of(tag, &["table", "tr", "td", "th"]);
        if styled || one_of(tag, &["tbody", "thead", "tfoot"]) {
            for a in &n.attrs {
                if one_of(&a.name, TABLE_FORMATTING_ATTRS)
                    && (a.name != "style" || !styled)
                    && !is_cell_padding(tag, &a.name)
                {
                    self.add(tag, [table_attr_err(tag, &a.name)]);
                }
            }
        }
        if known_element(tag).is_some() {
            let table = styled || one_of(tag, &["tbody", "thead", "tfoot"]);
            for a in n.attrs.iter().filter(|a| {
                !(table && one_of(&a.name, TABLE_FORMATTING_ATTRS))
                    && !one_of(&a.name, &["style", INDENT_CHARS_ATTR])
                    && !takes_attribute(tag, &a.name)
            }) {
                self.add(tag, [unknown_attribute(tag, &a.name)]);
            }
        }
        if let Some(css) = n.attr("style") {
            if styled {
                self.add(tag, (self.table)(tag, css));
            } else if is_paragraph_tag(tag) {
                self.add(tag, each_decl(css, paragraph_style_err));
            } else if takes_run_style(n) {
                self.add(tag, each_decl(css, run_style_err));
            }
        }
        for c in &n.kids {
            self.node(c);
        }
    }
}

/// eachDecl is what check refuses of each declaration of css by itself, or
/// the refusal of css as a whole when it does not parse.
fn each_decl(css: &str, check: fn(&str) -> gostd::Result<()>) -> Vec<gostd::Error> {
    match declarations(css) {
        Err(err) => vec![style_fault(err)],
        Ok(decls) => decls
            .iter()
            .filter_map(|d| check(&format!("{}:{}", d.name, d.value)).err())
            .map(style_fault)
            .collect(),
    }
}

/// runStyleErr is the refusal of text style css.
fn run_style_err(css: &str) -> gostd::Result<()> {
    apply_inline_css(Fmt::default(), css).map(|_| ())
}

/// paragraphStyleErr is the refusal of css as a paragraph's style, its
/// text formatting included.
fn paragraph_style_err(css: &str) -> gostd::Result<()> {
    paragraph_properties(css)?;
    let run = paragraph_run_css(&declarations(css)?);
    if run.is_empty() {
        return Ok(());
    }
    run_style_err(&run)
}

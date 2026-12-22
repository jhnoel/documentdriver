use crate::*;
use gostd::unicode;

/// Writing context for a list.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum WriteCtx {
    /// any math list
    Math,
    /// a row of an equation array: & is an alignment mark
    EqArr,
    /// an m:oMath with line breaks: \\ and & are breaks and alignment points
    Split,
}

/// writeEquation writes the model in the canonical LaTeX of the grammar.
pub(crate) fn write_equation(eq: &Equation) -> String {
    eq.lines
        .iter()
        .map(write_line)
        .collect::<Vec<_>>()
        .join(" \\\\ ")
}

/// writeLine writes one m:oMath: in a split environment when it holds
/// line breaks or alignment points.
pub(crate) fn write_line(l: &List) -> String {
    if l.iter()
        .any(|n| matches!(n, Node::LineBreak(_) | Node::AlignPoint))
    {
        return format!(
            "\\begin{{split}}{}\\end{{split}}",
            write_list(l, WriteCtx::Split)
        );
    }
    write_list(l, WriteCtx::Math)
}

/// join concatenates LaTeX pieces, putting a space between a control word
/// and a following letter.
pub(crate) fn join<S: AsRef<str>>(parts: &[S]) -> String {
    let mut b = String::new();
    // Whether b ends with a control word, kept up piece by piece so that a
    // long run of letters is not scanned again for each of them.
    let mut control = false;
    for p in parts {
        let p = p.as_ref();
        let Some(first) = p.bytes().next() else {
            continue;
        };
        let letters = p.bytes().all(|c| c.is_ascii_alphabetic());
        let after_backslash = b.ends_with('\\');
        if control && first.is_ascii_alphabetic() {
            b.push(' ');
        }
        b.push_str(p);
        // Letters alone make a control word only after a backslash.
        control = (!letters || after_backslash) && ends_with_control_word(&b);
    }
    b
}

/// endsWithControlWord reports whether s ends with an unescaped backslash and letters.
pub(crate) fn ends_with_control_word(s: &str) -> bool {
    let s = s.as_bytes();
    let word = s
        .iter()
        .rev()
        .take_while(|c| c.is_ascii_alphabetic())
        .count();
    // An even number of backslashes before the word means that they are
    // escaped ones (\\ then letters).
    word > 0
        && s[..s.len() - word]
            .iter()
            .rev()
            .take_while(|c| **c == b'\\')
            .count()
            % 2
            == 1
}

/// writeList writes each node of l to LaTeX, passing the following node's text as context.
pub(crate) fn write_list(l: &List, ctx: WriteCtx) -> String {
    let mut parts = vec![String::new(); l.len()];
    for (i, n) in l.iter().enumerate().rev() {
        parts[i] = write_node(n, ctx, parts.get(i + 1).map_or("", String::as_str));
    }
    join(&parts)
}

/// arg returns list l written as a braced LaTeX argument.
pub(crate) fn arg(l: &List) -> String {
    format!("{{{}}}", write_list(l, WriteCtx::Math))
}

/// flag_names joins the names of the flags that are on.
fn flag_names(flags: impl IntoIterator<Item = (&'static str, bool)>) -> String {
    flags
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| name)
        .collect::<Vec<_>>()
        .join(",")
}

/// group_name returns the command of a grouping character at a position.
fn group_name(chr: &str, top: bool) -> Option<&'static str> {
    GROUP_NAMES
        .iter()
        .find(|(_, g)| **g == (chr, top))
        .map(|(name, _)| *name)
}

/// writeNode writes node n to LaTeX in context ctx, given the next node's text.
pub(crate) fn write_node(n: &Node, ctx: WriteCtx, next: &str) -> String {
    match n {
        Node::Run(n) => write_run(n, ctx, next),
        Node::Frac(n) => {
            let command = match n.kind {
                FRAC_NO_BAR => "\\genfrac{}{}{0pt}{}",
                FRAC_SKW => "\\sfrac",
                FRAC_LIN => "\\docxlinfrac",
                _ => "\\frac",
            };
            command.to_string() + &arg(&n.num) + &arg(&n.den)
        }
        Node::Script(n) => write_scripts(base_of(&n.base), &n.sub, &n.sup, n.has_sub, n.has_sup),
        Node::Prescript(n) => {
            "\\prescript".to_string() + &arg(&n.sup) + &arg(&n.sub) + &arg(&n.base)
        }
        Node::Nary(n) => write_nary(n),
        Node::Radical(n) => {
            if !n.has_deg {
                return "\\sqrt".to_string() + &arg(&n.body);
            }
            let mut deg = write_list(&n.deg, WriteCtx::Math);
            if deg.contains(']') {
                deg = format!("{{{deg}}}");
            }
            format!("\\sqrt[{deg}]{}", arg(&n.body))
        }
        Node::Delim(n) => write_delim(n),
        Node::Matrix(n) => write_matrix("matrix", n),
        Node::EqArr(n) => write_eq_arr("aligned", n),
        Node::Accent(n) => match ACCENT_NAMES.get(n.chr.as_str()) {
            Some(c) => format!("\\{c}{}", arg(&n.base)),
            None => format!(
                "\\docxaccent{{{}}}{}",
                write_run_text(&n.chr, WriteCtx::Math),
                arg(&n.base)
            ),
        },
        Node::Bar(n) => {
            (if n.top { "\\overline" } else { "\\underline" }).to_string() + &arg(&n.base)
        }
        Node::Group(n) => match group_name(&n.chr, n.top) {
            Some(name) => format!("\\{name}{}", arg(&n.base)),
            None => format!(
                "\\docx{}group{{{}}}{}",
                if n.top { "over" } else { "under" },
                write_run_text(&n.chr, WriteCtx::Math),
                arg(&n.base)
            ),
        },
        Node::Limit(n) => write_limit(n),
        Node::Function(n) => write_function_name(&n.name) + &arg(&n.arg),
        Node::Phantom(n) => write_phantom(n),
        Node::BorderBox(n) => write_border_box(n),
        Node::Box(n) => {
            let fl = flag_names([
                ("opEmu", n.op_emu),
                ("noBreak", n.no_break),
                ("diff", n.diff),
            ]);
            if fl.is_empty() {
                arg(&n.base)
            } else {
                format!("\\docxbox[{fl}]{}", arg(&n.base))
            }
        }
        Node::LineBreak(n) if n.aln_at > 0 => format!(" \\\\\\docxalnat{{{}}} ", n.aln_at),
        Node::LineBreak(_) => " \\\\ ".to_string(),
        Node::AlignPoint => "&".to_string(),
    }
}

/// write_nary writes large operator n with its limits and its braced body.
fn write_nary(n: &Nary) -> String {
    let mut s = match NARY_NAMES.get(n.chr.as_str()) {
        Some(c) => format!("\\{c}"),
        None => format!("\\mathop{{{}}}", write_run_text(&n.chr, WriteCtx::Math)),
    };
    match n.lim_loc {
        "undOvr" => s += "\\limits",
        "subSup" => s += "\\nolimits",
        _ => {}
    }
    if n.has_sub {
        s += "_";
        s += &arg(&n.sub);
    }
    if n.has_sup {
        s += "^";
        s += &arg(&n.sup);
    }
    s + &arg(&n.body)
}

/// firstRune returns the first rune of s, or 0 when s is empty.
pub(crate) fn first_rune(s: &str) -> char {
    s.chars().next().unwrap_or('\0')
}

/// singleAtom reports whether the LaTeX of l stands as one atom that takes
/// a script written after it; any other script base is braced.
pub(crate) fn single_atom(l: &List) -> bool {
    let [n] = &l[..] else { return false };
    match n {
        // \text{...} or \docxlit{...}
        Node::Run(n) if n.plain || n.lit => true,
        Node::Run(n) => {
            let segs = segments(n);
            let [g] = &segs[..] else { return false };
            let upright = g.sty == "p" && g.scr.is_empty();
            if g.text.chars().nth(1).is_none() {
                true
            } else if upright && LIMIT_NAMES.contains_key(g.text.as_str()) {
                false // \lim takes the script as a limit
            } else {
                !g.sty.is_empty() || !g.scr.is_empty()
            }
        }
        Node::Frac(_)
        | Node::Radical(_)
        | Node::Delim(_)
        | Node::Matrix(_)
        | Node::Accent(_)
        | Node::Bar(_)
        | Node::Phantom(_)
        | Node::BorderBox(_)
        | Node::Prescript(_)
        | Node::Function(_)
        | Node::EqArr(_) => true,
        _ => false,
    }
}

/// baseOf writes a script base: braced unless it is one atom.
pub(crate) fn base_of(l: &List) -> String {
    if single_atom(l) {
        write_list(l, WriteCtx::Math)
    } else {
        arg(l)
    }
}

/// writeScripts returns base with subscript and superscript, writing prime-only superscripts as primes.
pub(crate) fn write_scripts(
    base: String,
    sub: &List,
    sup: &List,
    has_sub: bool,
    has_sup: bool,
) -> String {
    let mut s = base;
    if has_sup
        && !has_sub
        && let Some(n) = primes(sup)
    {
        return s + &"'".repeat(n);
    }
    if has_sub {
        s += "_";
        s += &arg(sub);
    }
    if has_sup {
        s += "^";
        s += &arg(sup);
    }
    s
}

/// primes returns the number of characters of l if it is only prime
/// characters, written x' (Go: isPrimes).
pub(crate) fn primes(l: &List) -> Option<usize> {
    match &l[..] {
        [Node::Run(r)]
            if !r.plain
                && r.scr.is_empty()
                && r.sty == "p"
                && r.text.chars().all(|c| c == '\u{2032}') =>
        {
            Some(r.text.chars().count())
        }
        _ => None,
    }
}

/// writeDelim writes delim d as a binom, matrix or cases environment, or a left-right delimited expression.
pub(crate) fn write_delim(d: &Delim) -> String {
    let fences = (d.beg.as_str(), d.end.as_str());
    if let [entry] = &d.entries[..] {
        match &entry[..] {
            [Node::Frac(inner)] if inner.kind == FRAC_NO_BAR && fences == ("(", ")") => {
                return "\\binom".to_string() + &arg(&inner.num) + &arg(&inner.den);
            }
            [Node::Matrix(inner)] => {
                if let Some((env, _)) = MATRIX_ENVS
                    .iter()
                    .find(|(env, f)| *f == fences && *env != "matrix")
                {
                    return write_matrix(env, inner);
                }
            }
            [Node::EqArr(inner)] if fences == ("{", "") => return write_eq_arr("cases", inner),
            _ => {}
        }
    }
    let mut parts = vec!["\\left".to_string(), delim_token(&d.beg)];
    for (i, e) in d.entries.iter().enumerate() {
        if i > 0 {
            parts.extend(["\\middle".to_string(), delim_token(&d.sep)]);
        }
        parts.push(write_list(e, WriteCtx::Math));
    }
    parts.extend(["\\right".to_string(), delim_token(&d.end)]);
    join(&parts)
}

/// delimToken returns the LaTeX token for delimiter character c, "" for
/// none. A full stop, which \left reads as no delimiter, and the spacing
/// characters, whose commands are not delimiters, are written by code.
pub(crate) fn delim_token(c: &str) -> String {
    if let Some(name) = DELIMITER_NAMES.get(c) {
        return name.to_string();
    }
    let r = first_rune(c);
    if r == '.' || SPACE_COMMANDS.contains_key(&r) {
        return unicode_command(r);
    }
    write_char(r, WriteCtx::Math)
}

/// unicodeCommand returns the \unicode command that names character r by its code.
pub(crate) fn unicode_command(r: char) -> String {
    format!("\\unicode{{x{:X}}}", r as u32)
}

/// environment writes rows as a begin-end environment named env.
fn environment(env: &str, rows: &[String]) -> String {
    format!("\\begin{{{env}}}{}\\end{{{env}}}", rows.join(" \\\\ "))
}

/// writeMatrix writes matrix m as a begin-end environment named env.
pub(crate) fn write_matrix(env: &str, m: &Matrix) -> String {
    let row = |r: &Vec<List>| {
        r.iter()
            .map(|c| write_list(c, WriteCtx::Math))
            .collect::<Vec<_>>()
            .join(" & ")
    };
    environment(env, &m.rows.iter().map(row).collect::<Vec<_>>())
}

/// writeEqArr writes eqArr a as an aligned or cases environment.
pub(crate) fn write_eq_arr(env: &str, a: &EqArr) -> String {
    environment(
        env,
        &a.rows
            .iter()
            .map(|r| write_list(r, WriteCtx::EqArr))
            .collect::<Vec<_>>(),
    )
}

/// writeLimit writes limit n as a named limit script or \underset/\overset.
pub(crate) fn write_limit(n: &Limit) -> String {
    let mark = if n.upper { "^" } else { "_" };
    match &n.base[..] {
        [Node::Group(b)] if b.top == n.upper => {
            if let Some(name) = group_name(&b.chr, b.top) {
                return format!("\\{name}{}{mark}{}", arg(&b.base), arg(&n.lim));
            }
        }
        [Node::Run(b)]
            if !b.plain
                && b.sty == "p"
                && b.scr.is_empty()
                && LIMIT_NAMES.contains_key(b.text.as_str()) =>
        {
            return format!("\\{}{mark}{}", b.text, arg(&n.lim));
        }
        _ => {}
    }
    (if n.upper { "\\overset" } else { "\\underset" }).to_string() + &arg(&n.lim) + &arg(&n.base)
}

/// operatorName returns the operator name a list is, if it is one upright
/// run of letters.
pub(crate) fn operator_name(l: &List) -> Option<&str> {
    match &l[..] {
        [Node::Run(r)]
            if !r.plain
                && r.sty == "p"
                && r.scr.is_empty()
                && !r.text.is_empty()
                && r.text.bytes().all(|c| c.is_ascii_alphabetic()) =>
        {
            Some(&r.text)
        }
        _ => None,
    }
}

/// is_named reports whether name is an operator or limit name.
pub(crate) fn is_named(name: &str) -> bool {
    OPERATOR_NAMES.contains_key(name) || LIMIT_NAMES.contains_key(name)
}

/// nameCommand returns the LaTeX command for name, or \operatorname{name} for other names.
pub(crate) fn name_command(name: &str) -> String {
    if is_named(name) {
        format!("\\{name}")
    } else {
        format!("\\operatorname{{{name}}}")
    }
}

/// writeFunctionName writes function-name list l as an operator, limit or \docxfunc.
pub(crate) fn write_function_name(l: &List) -> String {
    if let Some(name) = operator_name(l) {
        return name_command(name);
    }
    match &l[..] {
        [Node::Limit(n)]
            if operator_name(&n.base).is_some_and(|name| LIMIT_NAMES.contains_key(name)) =>
        {
            return write_limit(n);
        }
        [Node::Script(n)] => {
            if let Some(name) =
                operator_name(&n.base).filter(|name| !LIMIT_NAMES.contains_key(name))
            {
                return write_scripts(name_command(name), &n.sub, &n.sup, n.has_sub, n.has_sup);
            }
        }
        _ => {}
    }
    "\\docxfunc".to_string() + &arg(l)
}

/// writePhantom writes phantom n as \phantom, \vphantom, \hphantom, \smash or \docxphantom.
pub(crate) fn write_phantom(n: &Phantom) -> String {
    let command = match (n.transp, n.show, n.zero_wid, n.zero_asc, n.zero_desc) {
        (false, false, false, false, false) => "\\phantom",
        (false, false, true, false, false) => "\\vphantom",
        (false, false, false, true, true) => "\\hphantom",
        (false, true, false, true, true) => "\\smash",
        _ => {
            let fl = flag_names([
                ("show", n.show),
                ("zeroWid", n.zero_wid),
                ("zeroAsc", n.zero_asc),
                ("zeroDesc", n.zero_desc),
                ("transp", n.transp),
            ]);
            return format!("\\docxphantom[{fl}]{}", arg(&n.base));
        }
    };
    command.to_string() + &arg(&n.base)
}

/// BORDER_FLAGS are the flags of \docxboxed: the four hidden sides, then the four strikes.
pub(crate) const BORDER_FLAGS: [&str; 8] = [
    "hideTop",
    "hideBot",
    "hideLeft",
    "hideRight",
    "strikeH",
    "strikeV",
    "strikeBLTR",
    "strikeTLBR",
];

/// writeBorderBox writes borderBox n as \boxed, a cancel command or \docxboxed.
pub(crate) fn write_border_box(n: &BorderBox) -> String {
    let command = match (n.hide, n.strike) {
        ([false, false, false, false], [false, false, false, false]) => "\\boxed",
        ([true, true, true, true], [false, false, true, false]) => "\\cancel",
        ([true, true, true, true], [false, false, false, true]) => "\\bcancel",
        ([true, true, true, true], [false, false, true, true]) => "\\xcancel",
        _ => return format!("\\docxboxed[{}]{}", flag_names(n.flags()), arg(&n.base)),
    };
    command.to_string() + &arg(&n.base)
}

/// segment is part of a run written with one wrapper.
#[derive(Clone, Debug)]
pub(crate) struct Segment<'a> {
    pub(crate) text: String,
    pub(crate) sty: &'static str,
    pub(crate) scr: &'a str,
}

/// segments splits a math run where the commands it needs change: a
/// character needs a style command when its style differs from its
/// default.
pub(crate) fn segments(r: &Run) -> Vec<Segment<'_>> {
    let mut out: Vec<Segment<'_>> = Vec::new();
    for c in r.text.chars() {
        let sty = if r.sty == default_sty(c) { "" } else { r.sty };
        match out.last_mut() {
            Some(s) if s.sty == sty => s.text.push(c),
            _ => out.push(Segment {
                text: c.to_string(),
                sty,
                scr: &r.scr,
            }),
        }
    }
    out
}

/// writeRun writes run r to LaTeX with style and script wrappers, \docxlit or \text.
pub(crate) fn write_run(r: &Run, ctx: WriteCtx, next: &str) -> String {
    if r.lit {
        return format!(
            "\\docxlit{{{}}}",
            write_run(
                &Run {
                    lit: false,
                    ..r.clone()
                },
                ctx,
                ""
            )
        );
    }
    if r.plain {
        return write_text(&r.text, ctx);
    }
    let segs = segments(r);
    let mut parts = Vec::with_capacity(segs.len());
    for (i, s) in segs.iter().enumerate() {
        if s.sty == "p"
            && s.scr.is_empty()
            && is_named(&s.text)
            && (i + 1 < segs.len() || !next.starts_with('{'))
        {
            parts.push(format!("\\{}", s.text));
            continue;
        }
        let mut body = write_run_text(&s.text, ctx);
        if !s.scr.is_empty() {
            body = format!(
                "\\{}{{{body}}}",
                SCRIPT_NAMES.get(s.scr).copied().unwrap_or("")
            );
        }
        if !s.sty.is_empty() {
            body = format!(
                "\\{}{{{body}}}",
                STYLE_NAMES.get(s.sty).copied().unwrap_or("")
            );
        }
        parts.push(body);
    }
    join(&parts)
}

/// writeRunText writes math characters.
pub(crate) fn write_run_text(text: &str, ctx: WriteCtx) -> String {
    let mut parts = Vec::new();
    let mut rs = text.chars().peekable();
    while let Some(c) = rs.next() {
        if c == '\u{2003}' && rs.next_if_eq(&'\u{2003}').is_some() {
            parts.push("\\qquad".to_string());
        } else {
            parts.push(write_char(c, ctx));
        }
    }
    join(&parts)
}

/// writeChar writes the single math character r to LaTeX, escaping or naming it as needed.
pub(crate) fn write_char(r: char, ctx: WriteCtx) -> String {
    if r == '&' {
        return (if ctx == WriteCtx::EqArr { "&" } else { "\\&" }).to_string();
    }
    if r.is_ascii_alphanumeric() {
        return r.to_string();
    }
    if let Some(s) = SPACE_COMMANDS.get(&r) {
        return s.to_string();
    }
    if let Some(name) = SYMBOL_NAMES.get(&r) {
        return format!("\\{name}");
    }
    let plain = match r {
        '+' | '-' | '=' | '<' | '>' | '(' | ')' | '[' | ']' | '|' | '/' | '*' | ',' | '.' | ';'
        | ':' | '!' | '?' | '@' | '"' | '`' => true,
        _ => r > '\u{7f}' && printable(r) && !unicode::is(unicode::ME, r),
    };
    if plain {
        r.to_string()
    } else {
        unicode_command(r)
    }
}

/// printable reports whether r stands for itself in LaTeX: a printing
/// character that is neither a nonspacing mark nor a space beyond ASCII.
fn printable(r: char) -> bool {
    unicode::is_print(r) && !unicode::is(unicode::MN, r) && (r.is_ascii() || !unicode::is_space(r))
}

/// writeText writes normal text as \text{...}; in an equation-array row
/// an & stays an alignment mark outside it.
pub(crate) fn write_text(text: &str, ctx: WriteCtx) -> String {
    if ctx == WriteCtx::EqArr && text.contains('&') {
        let piece = |p: &str| {
            if p.is_empty() {
                String::new()
            } else {
                write_text(p, WriteCtx::Math)
            }
        };
        return text.split('&').map(piece).collect::<Vec<_>>().join("&");
    }
    let mut b = String::from("\\text{");
    let mut prev_space = false;
    for r in text.chars() {
        match r {
            ' ' => b.push_str(if prev_space { "\\ " } else { " " }),
            '\\' => b.push_str("\\textbackslash{}"),
            '{' | '}' | '$' | '%' | '#' | '&' | '_' => b.extend(['\\', r]),
            '^' => b.push_str("\\textasciicircum{}"),
            '~' => b.push_str("\\textasciitilde{}"),
            _ if printable(r) => b.push(r),
            _ => b.push_str(&unicode_command(r)),
        }
        prev_space = r == ' ';
    }
    b.push('}');
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A space goes only between a control word and a letter.
    #[test]
    fn joins() {
        for (parts, want) in [
            (&["\\alpha", "x", "y"][..], "\\alpha xy"),
            (
                &["\\alpha", "", "xy", "\\beta", "1", "z"],
                "\\alpha xy\\beta1z",
            ),
            (&["\\\\", "x", "y"], "\\\\xy"),
            (&["\\\\\\a", "b"], "\\\\\\a b"),
            (&["\\", "a", "b"], "\\a b"),
            (&["\\left", "\\langle", "x"], "\\left\\langle x"),
        ] {
            assert_eq!(join(parts), want);
        }
    }

    /// LaTeX carries every character XML can hold as a delimiter.
    #[test]
    fn every_delimiter_character() {
        for c in ('\u{1}'..'\u{20000}').filter(|c| ooxml_xmlscan::is_xml_char(*c)) {
            let c = c.to_string();
            let x = vec![Node::Run(Run {
                text: "x".into(),
                sty: "i",
                ..Run::default()
            })];
            let d = Delim {
                beg: c.clone(),
                end: c.clone(),
                sep: c,
                entries: vec![x.clone(), x],
            };
            let eq = Equation {
                display: false,
                lines: vec![vec![Node::Delim(d)]],
            };
            let latex = write_equation(&eq);
            assert_eq!(parse_equation(&latex, false).unwrap(), eq, "{latex}");
        }
    }
}

use crate::*;
use gostd::fmt::{Q, U};
use gostd::strings::trim_space;
use gostd::{Error, Result};
use std::collections::BTreeSet;

gostd::sentinel! {
    /// ErrInvalidLaTeX is wrapped by every LaTeX parse error.
    pub fn err_invalid_la_te_x = "invalid LaTeX"
}

/// maxLaTeXDepth bounds nesting of groups, arguments and environments.
pub(crate) const MAX_LA_TE_X_DEPTH: usize = 256;

/// style is the style a style command puts on the runs inside it.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Style {
    pub(crate) sty: &'static str,
    pub(crate) scr: &'static str,
    pub(crate) lit: bool,
}

/// parser reads LaTeX in the grammar.
#[derive(Clone, Debug, Default)]
pub(crate) struct Parser {
    pub(crate) s: Vec<char>,
    pub(crate) pos: usize,
    pub(crate) depth: usize,
    /// operands counts the unbraced operands of large operators being read.
    /// They nest without a group, so depth does not bound them; each is two
    /// levels of OMML, so MAX_LA_TE_X_DEPTH of them is as deep as a part can
    /// nest (tree.MaxDepth).
    pub(crate) operands: usize,
}

/// parseEquation parses LaTeX in the grammar into the model. display
/// allows several lines separated by \\.
pub(crate) fn parse_equation(src: &str, display: bool) -> Result<Equation> {
    let i = ooxml_xmlscan::invalid_char_at(src);
    if let Some(r) = usize::try_from(i).ok().and_then(|i| src.get(i..)) {
        return Err(gostd::errorf!(
            wrap err_invalid_la_te_x();
            "{}: character {} at byte {i} cannot appear in an equation", err_invalid_la_te_x(), U(first_rune(r))
        ));
    }
    let mut p = Parser {
        s: src.chars().collect(),
        ..Parser::default()
    };
    let mut eq = Equation {
        display,
        lines: Vec::new(),
    };
    loop {
        eq.lines.push(p.parse_list(Style::default(), Term::Line)?);
        if p.eof() {
            return Ok(eq);
        }
        if !p.look_command("\\") {
            return Err(p.unexpected_in("the end"));
        }
        if !display {
            return Err(p.errorf("\\\\ starts a new line, which only display math ($$...$$) has"));
        }
        p.pos += 2;
    }
}

/// Where a list ends.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Term {
    /// a top-level line: ends at \\ or the end
    Line,
    /// a braced group: ends at }
    Group,
    /// an environment cell: ends at &, \\ or \end
    Cell,
    /// between \left and \right: ends at \middle or \right
    Delim,
    /// an optional argument: ends at ]
    Opt,
}

/// atom is what parseAtom read, before scripts.
#[derive(Clone, Debug, Default)]
pub(crate) struct Atom {
    pub(crate) nodes: List,
    pub(crate) kind: AtomKind,
    /// a braced group: a box unless it takes scripts
    pub(crate) braced: bool,
    /// the operator of a large operator
    pub(crate) chr: String,
}

/// atomKind says how an atom takes its scripts.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum AtomKind {
    #[default]
    Plain,
    BigOp,
    /// an operator name: \sin, \operatorname{f}
    Name,
    /// a name taking limits: \lim, \operatorname*{f}
    LimitName,
    /// \underbrace and the like: a script becomes a limit
    GroupChr,
}

impl Atom {
    /// plain returns a plain atom of nodes.
    fn plain(nodes: List) -> Atom {
        Atom {
            nodes,
            ..Atom::default()
        }
    }

    /// of returns an atom of the given kind holding node n.
    fn of(kind: AtomKind, n: Node) -> Atom {
        Atom {
            nodes: vec![n],
            kind,
            ..Atom::default()
        }
    }

    /// big_op returns the atom of the large operator chr.
    fn big_op(chr: String) -> Atom {
        Atom {
            kind: AtomKind::BigOp,
            chr,
            ..Atom::default()
        }
    }
}

/// CELLS_ONLY is the message for an & outside the environments that take it.
const CELLS_ONLY: &str = "& is only allowed in matrix, aligned, cases and split";

/// LINES_ONLY is the message for a \\ where no line or row can end.
const LINES_ONLY: &str = "\\\\ is only allowed between the lines of display math and in matrix, aligned, cases and split";

impl Parser {
    /// errorf returns a parsing error wrapping ErrInvalidLaTeX at the current position.
    pub(crate) fn errorf(&self, msg: impl std::fmt::Display) -> Error {
        gostd::errorf!(wrap err_invalid_la_te_x(); "{} at character {}: {msg}", err_invalid_la_te_x(), self.pos)
    }

    /// eof reports whether the parser is at the end of the input.
    pub(crate) fn eof(&self) -> bool {
        self.pos >= self.s.len()
    }

    /// peek returns the current rune, or 0 at the end of the input.
    pub(crate) fn peek(&self) -> char {
        self.s.get(self.pos).copied().unwrap_or('\0')
    }

    /// skipSpace advances the parser past spaces, line ends and comments.
    pub(crate) fn skip_space(&mut self) {
        while let Some(c) = self.s.get(self.pos) {
            match c {
                ' ' | '\t' | '\n' | '\r' => self.pos += 1,
                '%' => {
                    while !self.eof() && self.s[self.pos] != '\n' {
                        self.pos += 1;
                    }
                }
                _ => return,
            }
        }
    }

    /// next skips spaces and returns the current rune, or 0 at the end of the input.
    fn next(&mut self) -> char {
        self.skip_space();
        self.peek()
    }

    /// lookCommand reports whether a command with the given name starts at
    /// the current position (after spaces).
    pub(crate) fn look_command(&mut self, name: &str) -> bool {
        self.next() == '\\' && self.command_here() == name
    }

    /// commandAt reads the command name at i (a backslash): letters, or one
    /// other character. It returns the name and where the command ends.
    pub(crate) fn command_at(&self, i: usize) -> (String, usize) {
        if self.s.get(i) != Some(&'\\') {
            return (String::new(), i);
        }
        let rest = &self.s[i + 1..];
        let letters = rest.iter().take_while(|c| c.is_ascii_alphabetic()).count();
        let n = if letters == 0 {
            rest.len().min(1)
        } else {
            letters
        };
        (rest[..n].iter().collect(), i + 1 + n)
    }

    /// command_here returns the name of the command at the current position, "" for none.
    fn command_here(&self) -> String {
        self.command_at(self.pos).0
    }

    /// readCommand consumes a command and returns its name.
    pub(crate) fn read_command(&mut self) -> String {
        let (name, end) = self.command_at(self.pos);
        self.pos = end;
        name
    }

    /// unexpected returns an error describing the unexpected token or end of input.
    pub(crate) fn unexpected(&self) -> Error {
        if self.eof() {
            return self.errorf("unexpected end");
        }
        if self.peek() == '\\' {
            return self.errorf(format_args!("unexpected \\{} here", self.command_here()));
        }
        self.errorf(format_args!("unexpected {}", Q(self.peek())))
    }

    /// atStop reports whether the list being read ends here.
    pub(crate) fn at_stop(&mut self, t: Term) -> bool {
        let c = self.next();
        self.eof()
            || match c {
                '}' | '&' => true,
                ']' => t == Term::Opt,
                '\\' => matches!(
                    self.command_here().as_str(),
                    "\\" | "end" | "right" | "middle"
                ),
                _ => false,
            }
    }

    /// nested runs f one nesting level deeper, or fails when that is too deep.
    fn nested<T>(&mut self, f: impl FnOnce(&mut Parser) -> Result<T>) -> Result<T> {
        self.depth += 1;
        let r = if self.depth > MAX_LA_TE_X_DEPTH {
            Err(self.too_deep())
        } else {
            f(self)
        };
        self.depth -= 1;
        r
    }

    /// too_deep returns the error for nesting beyond MAX_LA_TE_X_DEPTH.
    fn too_deep(&self) -> Error {
        self.errorf(format_args!("nested more than {MAX_LA_TE_X_DEPTH} deep"))
    }

    /// parseList reads items until the list ends; the caller checks how.
    pub(crate) fn parse_list(&mut self, st: Style, t: Term) -> Result<List> {
        self.nested(|p| {
            let mut l = List::new();
            while !p.at_stop(t) {
                p.parse_item(&mut l, st, t == Term::Line)?;
            }
            Ok(l)
        })
    }

    /// group reads a braced group.
    pub(crate) fn group(&mut self, st: Style) -> Result<List> {
        if self.next() != '{' {
            return Err(self.errorf("expected {"));
        }
        self.pos += 1;
        let l = self.parse_list(st, Term::Group)?;
        if self.peek() != '}' {
            return Err(self.unexpected_in("}"));
        }
        self.pos += 1;
        Ok(l)
    }

    /// unexpectedIn returns an error for the unexpected token where want was expected.
    pub(crate) fn unexpected_in(&mut self, want: &str) -> Error {
        if self.eof() {
            return self.errorf(format_args!("missing {want}"));
        }
        if self.peek() == '\\' && (want == "the end" || want == "}") {
            let name = self.command_here();
            let opener = match name.as_str() {
                "right" | "middle" => "left",
                "end" => "begin",
                _ => "",
            };
            if !opener.is_empty() {
                return self.errorf(format_args!("\\{name} without its \\{opener}"));
            }
        }
        if self.peek() == '&' {
            return self.errorf(CELLS_ONLY);
        }
        if self.look_command("\\") {
            return self.errorf(LINES_ONLY);
        }
        self.unexpected()
    }

    /// argument reads a command argument: a braced group or a single atom.
    pub(crate) fn argument(&mut self, st: Style) -> Result<List> {
        if self.next() == '{' {
            return self.group(st);
        }
        if self.at_stop(Term::Group) {
            return Err(self.errorf("missing argument"));
        }
        Ok(self.parse_atom(st)?.nodes)
    }

    /// two reads two command arguments.
    fn two(&mut self, st: Style) -> Result<(List, List)> {
        Ok((self.argument(st)?, self.argument(st)?))
    }

    /// optional reads [..] if present.
    pub(crate) fn optional(&mut self, st: Style) -> Result<Option<List>> {
        if self.next() != '[' {
            return Ok(None);
        }
        self.pos += 1;
        let mut l = self.parse_list(st, Term::Opt)?;
        if self.peek() != ']' {
            return Err(self.unexpected_in("]"));
        }
        self.pos += 1;
        if let [
            Node::Box(MathBox {
                op_emu: false,
                no_break: false,
                diff: false,
                base,
            }),
        ] = &mut l[..]
        {
            l = std::mem::take(base);
        }
        Ok(Some(l))
    }

    /// raw_until returns the characters between the one at the current
    /// position and the next close, and moves past that.
    fn raw_until(&mut self, close: char) -> Result<String> {
        let start = self.pos + 1;
        let body = self.s.get(start..).unwrap_or_default();
        let Some(n) = body.iter().position(|c| *c == close) else {
            return Err(self.errorf(format_args!("missing {close}")));
        };
        let body = body[..n].iter().collect();
        self.pos = start + n + 1;
        Ok(body)
    }

    /// flagList reads an optional [a,b,...] of flag names from allowed, and
    /// returns which of allowed are given.
    pub(crate) fn flag_list<const N: usize>(&mut self, allowed: [&str; N]) -> Result<[bool; N]> {
        let mut out = [false; N];
        if self.next() != '[' {
            return Ok(out);
        }
        for f in self.raw_until(']')?.split(',') {
            let f = trim_space(f);
            if f.is_empty() {
                continue;
            }
            let Some(i) = allowed.iter().position(|a| *a == f) else {
                return Err(self.errorf(format_args!(
                    "unknown flag {} (allowed: {})",
                    Q(f),
                    allowed.join(", ")
                )));
            };
            out[i] = true;
        }
        Ok(out)
    }

    /// charArg reads an argument that must be characters (or none): an
    /// accent, grouping or operator character.
    pub(crate) fn char_arg(&mut self) -> Result<String> {
        let mut b = String::new();
        for n in self.argument(Style::default())? {
            match n {
                Node::Run(r) if !r.plain => b.push_str(&r.text),
                _ => return Err(self.errorf("expected a character")),
            }
        }
        Ok(b)
    }

    /// parseItem reads one item with its scripts and appends it to l.
    pub(crate) fn parse_item(&mut self, l: &mut List, st: Style, top: bool) -> Result<()> {
        let a = match self.next() {
            '\\' if self.command_here() == "begin" => return self.environment(l, st, top),
            // A script on an empty base.
            '_' | '^' | '\'' => Atom::default(),
            _ => self.parse_atom(st)?,
        };
        self.postfix(l, a, st)
    }

    /// postfix appends atom a with its limits, primes and scripts to l, erroring on double scripts.
    pub(crate) fn postfix(&mut self, l: &mut List, a: Atom, st: Style) -> Result<()> {
        let mut lim_loc = "";
        if a.kind == AtomKind::BigOp {
            loop {
                if self.look_command("limits") {
                    lim_loc = "undOvr";
                } else if self.look_command("nolimits") {
                    lim_loc = "subSup";
                } else {
                    break;
                }
                self.read_command();
            }
        }
        let mut primes = 0;
        let mut sub: Option<List> = None;
        let mut sup: Option<List> = None;
        loop {
            let c = self.next();
            if (matches!(c, '\'' | '^') && sup.is_some()) || (c == '_' && sub.is_some()) {
                return Err(self.errorf(if c == '_' {
                    "double subscript"
                } else {
                    "double superscript"
                }));
            }
            if !matches!(c, '\'' | '^' | '_') {
                break;
            }
            self.pos += 1;
            match c {
                '\'' => primes += 1,
                '^' => sup = Some(self.argument(st)?),
                _ => sub = Some(self.argument(st)?),
            }
        }
        if primes > 0 {
            let mut pr = vec![Node::Run(Run::upright("\u{2032}".repeat(primes)))];
            append_all(&mut pr, sup.unwrap_or_default());
            sup = Some(pr);
        }
        match a.kind {
            AtomKind::BigOp => {
                let (sub, sup) = (sub.unwrap_or_default(), sup.unwrap_or_default());
                let (has_sub, has_sup) = (!sub.is_empty(), !sup.is_empty());
                let body = self.nary_body(st)?;
                l.push(Node::Nary(Nary {
                    chr: a.chr,
                    lim_loc,
                    sub,
                    sup,
                    body,
                    has_sub,
                    has_sup,
                }));
                return Ok(());
            }
            AtomKind::Name | AtomKind::LimitName => {
                let limits = a.kind == AtomKind::LimitName;
                let limit = |upper, base, lim| vec![Node::Limit(Limit { upper, base, lim })];
                let name = match (sub, sup) {
                    (None, None) => a.nodes,
                    (Some(sub), Some(sup)) if limits => {
                        limit(true, limit(false, a.nodes, sub), sup)
                    }
                    (Some(sub), None) if limits => limit(false, a.nodes, sub),
                    (None, Some(sup)) if limits => limit(true, a.nodes, sup),
                    (sub, sup) => vec![script(a.nodes, sub, sup)],
                };
                if self.next() == '{' {
                    let arg = self.group(st)?;
                    l.push(Node::Function(Function { name, arg }));
                } else {
                    append_all(l, name);
                }
                return Ok(());
            }
            AtomKind::GroupChr => {
                let top = matches!(&a.nodes[..], [Node::Group(g)] if g.top);
                match (sub, sup) {
                    (Some(lim), None) if !top => l.push(Node::Limit(Limit {
                        upper: false,
                        base: a.nodes,
                        lim,
                    })),
                    (None, Some(lim)) if top && primes == 0 => {
                        l.push(Node::Limit(Limit {
                            upper: true,
                            base: a.nodes,
                            lim,
                        }));
                    }
                    (None, None) => append_all(l, a.nodes),
                    (sub, sup) => l.push(script(a.nodes, sub, sup)),
                }
                return Ok(());
            }
            AtomKind::Plain => {}
        }
        if sub.is_some() || sup.is_some() {
            l.push(script(a.nodes, sub, sup));
        } else if a.braced {
            l.push(Node::Box(MathBox {
                base: a.nodes,
                ..MathBox::default()
            }));
        } else {
            append_all(l, a.nodes);
        }
        Ok(())
    }

    /// naryBody reads the operand of a large operator: a braced group, or the
    /// items up to an additive or relational operator at this level.
    pub(crate) fn nary_body(&mut self, st: Style) -> Result<List> {
        if self.next() == '{' {
            return self.group(st);
        }
        self.operands += 1;
        if self.operands > MAX_LA_TE_X_DEPTH {
            return Err(self.too_deep());
        }
        let mut body = List::new();
        while !self.at_stop(Term::Group) {
            if !body.is_empty() && self.at_boundary() {
                break;
            }
            self.parse_item(&mut body, st, false)?;
        }
        self.operands -= 1;
        Ok(body)
    }

    /// atBoundary reports whether the next token ends a large operator's body.
    pub(crate) fn at_boundary(&mut self) -> bool {
        match self.next() {
            '+' | '-' | '=' | '<' | '>' | ',' | ';' | '\u{2212}' | '\u{b1}' | '\u{2213}'
            | '\u{2264}' | '\u{2265}' | '\u{2260}' | '\u{2248}' | '\u{2261}' => true,
            '\\' => BOUNDARY_COMMANDS.contains(&self.command_here().as_str()),
            _ => false,
        }
    }

    /// parseAtom reads one token or command with its arguments.
    pub(crate) fn parse_atom(&mut self, st: Style) -> Result<Atom> {
        self.nested(|p| {
            let c = p.next();
            if p.eof() {
                return Err(p.errorf("missing argument"));
            }
            match c {
                '{' => {
                    return Ok(Atom {
                        braced: true,
                        ..Atom::plain(p.group(st)?)
                    });
                }
                '}' => return Err(p.errorf("unexpected }")),
                '&' => return Err(p.errorf(CELLS_ONLY)),
                '_' | '^' => return Err(p.errorf(format_args!("{c} needs a base here"))),
                '$' | '#' => {
                    return Err(p.errorf(format_args!(
                        "{} is not allowed in an equation; write \\{c}",
                        Q(c)
                    )));
                }
                '\\' => return p.command(st),
                _ => {}
            }
            p.pos += 1;
            Ok(char_atom(if c == '~' { '\u{a0}' } else { c }, st))
        })
    }

    /// command reads a command and its arguments.
    pub(crate) fn command(&mut self, st: Style) -> Result<Atom> {
        let start = self.pos;
        let name = self.read_command();
        let name = name.as_str();
        if name.is_empty() {
            return Err(self.errorf("a \\ at the end"));
        }
        if let Some(r) = symbol_command(name) {
            return Ok(char_atom(r, st));
        }
        if let Some(sp) = SPACE_ALIASES.get(name) {
            return Ok(Atom::plain(runs_of(sp, st)));
        }
        if let Some(sty) = STYLE_COMMANDS.get(name) {
            return Ok(Atom::plain(self.argument(Style { sty, ..st })?));
        }
        if let Some(scr) = SCRIPT_COMMANDS.get(name) {
            return Ok(Atom::plain(self.argument(Style { scr, ..st })?));
        }
        if let Some(chr) = nary_command(name) {
            return Ok(Atom::big_op(chr.to_string()));
        }
        if is_named(name) {
            let kind = if LIMIT_NAMES.contains_key(name) {
                AtomKind::LimitName
            } else {
                AtomKind::Name
            };
            return Ok(Atom::of(kind, Node::Run(Run::upright(name))));
        }
        if let Some(chr) = accent_command(name) {
            let base = self.argument(st)?;
            return Ok(Atom::plain(vec![Node::Accent(Accent {
                chr: chr.to_string(),
                base,
            })]));
        }
        if let Some((chr, top)) = GROUP_NAMES.get(name).copied() {
            let base = self.argument(st)?;
            return Ok(Atom::of(
                AtomKind::GroupChr,
                Node::Group(Group {
                    chr: chr.to_string(),
                    top,
                    base,
                }),
            ));
        }
        match name {
            "left" => self.left_right(st),
            "genfrac" => self.genfrac(st),
            "limits" | "nolimits" => {
                Err(self.errorf(format_args!("\\{name} must follow a large operator")))
            }
            "end" => Err(self.errorf("\\end without \\begin")),
            "right" | "middle" => Err(self.errorf(format_args!("\\{name} without \\left"))),
            "\\" => Err(self.errorf(LINES_ONLY)),
            _ => match self.structure(name, st)? {
                Some(a) => Ok(a),
                None => {
                    self.pos = start;
                    Err(self.errorf(format_args!(
                        "unknown command \\{name}; supported commands: {}",
                        supported_commands().join(" ")
                    )))
                }
            },
        }
    }

    /// structure reads the arguments of the command name, None for one the
    /// grammar does not have.
    fn structure(&mut self, name: &str, st: Style) -> Result<Option<Atom>> {
        let node = match name {
            "unicode" => return Ok(Some(char_atom(self.unicode_arg()?, st))),
            "text" | "textrm" | "textnormal" | "mbox" => {
                let text = self.text_arg()?;
                if text.is_empty() {
                    return Ok(Some(Atom::default()));
                }
                Node::Run(Run {
                    plain: true,
                    lit: st.lit,
                    ..Run::upright(text)
                })
            }
            "operatorname" => {
                let mut kind = AtomKind::Name;
                if self.peek() == '*' {
                    self.pos += 1;
                    kind = AtomKind::LimitName;
                }
                return Ok(Some(Atom::of(
                    kind,
                    Node::Run(Run::upright(self.name_arg()?)),
                )));
            }
            "mathop" => return Ok(Some(Atom::big_op(self.char_arg()?))),
            "frac" | "dfrac" | "tfrac" | "cfrac" => self.frac(FRAC_BAR, st)?,
            "sfrac" => self.frac(FRAC_SKW, st)?,
            "docxlinfrac" => self.frac(FRAC_LIN, st)?,
            "binom" | "dbinom" | "tbinom" => Delim::around("(", ")", self.frac(FRAC_NO_BAR, st)?),
            "sqrt" => {
                let deg = self.optional(st)?.unwrap_or_default();
                Node::Radical(Radical {
                    has_deg: !deg.is_empty(),
                    deg,
                    body: self.argument(st)?,
                })
            }
            "docxaccent" => Node::Accent(Accent {
                chr: self.char_arg()?,
                base: self.argument(st)?,
            }),
            "overline" | "underline" => Node::Bar(Bar {
                top: name == "overline",
                base: self.argument(st)?,
            }),
            "docxovergroup" | "docxundergroup" => {
                let chr = self.char_arg()?;
                let g = Group {
                    chr,
                    top: name == "docxovergroup",
                    base: self.argument(st)?,
                };
                return Ok(Some(Atom::of(AtomKind::GroupChr, Node::Group(g))));
            }
            "underset" | "overset" | "stackrel" => {
                let (lim, base) = self.two(st)?;
                Node::Limit(Limit {
                    upper: name != "underset",
                    base,
                    lim,
                })
            }
            "prescript" => {
                let (sup, sub) = self.two(st)?;
                Node::Prescript(Prescript {
                    sub,
                    sup,
                    base: self.argument(st)?,
                })
            }
            "phantom" | "vphantom" | "hphantom" | "smash" => {
                let flat = name == "hphantom" || name == "smash";
                Node::Phantom(Phantom {
                    show: name == "smash",
                    zero_wid: name == "vphantom",
                    zero_asc: flat,
                    zero_desc: flat,
                    transp: false,
                    base: self.argument(st)?,
                })
            }
            "docxphantom" => {
                let [show, zero_wid, zero_asc, zero_desc, transp] =
                    self.flag_list(["show", "zeroWid", "zeroAsc", "zeroDesc", "transp"])?;
                Node::Phantom(Phantom {
                    show,
                    zero_wid,
                    zero_asc,
                    zero_desc,
                    transp,
                    base: self.argument(st)?,
                })
            }
            "boxed" => Node::BorderBox(BorderBox {
                base: self.argument(st)?,
                ..BorderBox::default()
            }),
            "cancel" | "bcancel" | "xcancel" => Node::BorderBox(BorderBox {
                hide: [true; 4],
                strike: [false, false, name != "bcancel", name != "cancel"],
                base: self.argument(st)?,
            }),
            "docxboxed" => {
                let f = self.flag_list(BORDER_FLAGS)?;
                Node::BorderBox(BorderBox::from_flags(|i| f[i], self.argument(st)?))
            }
            "docxbox" => {
                let [op_emu, no_break, diff] = self.flag_list(["opEmu", "noBreak", "diff"])?;
                Node::Box(MathBox {
                    op_emu,
                    no_break,
                    diff,
                    base: self.argument(st)?,
                })
            }
            "docxfunc" => {
                let (name, arg) = self.two(st)?;
                Node::Function(Function { name, arg })
            }
            "docxlit" => return Ok(Some(Atom::plain(self.argument(Style { lit: true, ..st })?))),
            "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => {
                return Ok(Some(Atom::default()));
            }
            _ => return Ok(None),
        };
        Ok(Some(Atom::plain(vec![node])))
    }

    /// frac reads a numerator and a denominator.
    fn frac(&mut self, kind: &'static str, st: Style) -> Result<Node> {
        let (num, den) = self.two(st)?;
        Ok(Node::Frac(Frac { kind, num, den }))
    }

    /// unicodeArg reads a \unicode code argument and returns its rune, erroring if invalid.
    pub(crate) fn unicode_arg(&mut self) -> Result<char> {
        if self.next() != '{' {
            return Err(self.errorf("\\unicode needs {code}"));
        }
        let body = self.raw_until('}')?;
        let code = trim_space(&body);
        let lower = gostd::strings::to_lower(code);
        let v = match lower.strip_prefix('x') {
            Some(h) => gostd::strconv::parse_int(h, 16, 32),
            None => gostd::strconv::parse_int(code, 10, 32),
        };
        v.ok()
            .and_then(|v| u32::try_from(v).ok())
            .and_then(char::from_u32)
            .filter(|c| ooxml_xmlscan::is_xml_char(*c))
            .ok_or_else(|| {
                self.errorf(format_args!(
                    "\\unicode{{{code}}} is not a character an equation can hold"
                ))
            })
    }

    /// textArg reads the argument of \text in text mode.
    pub(crate) fn text_arg(&mut self) -> Result<String> {
        if self.next() != '{' {
            return Err(self.errorf("\\text needs {text}"));
        }
        self.pos += 1;
        let mut b = String::new();
        let mut depth = 0;
        let mut space = false;
        while let Some(&c) = self.s.get(self.pos) {
            let is_space = matches!(c, ' ' | '\t' | '\n' | '\r');
            if c != '\\' {
                self.pos += 1;
            }
            match c {
                _ if is_space => {
                    if !space {
                        b.push(' ');
                    }
                }
                '{' => depth += 1,
                '}' if depth == 0 => return Ok(b),
                '}' => depth -= 1,
                '~' => b.push('\u{a0}'),
                '\\' => {
                    let name = self.read_command();
                    match name.as_str() {
                        "{" | "}" | "$" | "%" | "#" | "&" | "_" | " " => b.push_str(&name),
                        "textbackslash" => b.push('\\'),
                        "textasciicircum" => b.push('^'),
                        "textasciitilde" => b.push('~'),
                        "unicode" => b.push(self.unicode_arg()?),
                        _ => {
                            return Err(
                                self.errorf(format_args!("\\{name} is not allowed in \\text"))
                            );
                        }
                    }
                }
                _ => b.push(c),
            }
            space = is_space;
        }
        Err(self.errorf("missing }"))
    }

    /// nameArg reads the argument of \operatorname: letters.
    pub(crate) fn name_arg(&mut self) -> Result<String> {
        let t = self.text_arg()?;
        if t.is_empty() || !t.bytes().all(|c| c.is_ascii_alphabetic()) {
            return Err(self.errorf("\\operatorname takes letters; use \\docxfunc for other names"));
        }
        Ok(t)
    }

    /// genfrac reads genfrac delimiters, thickness and arguments and returns its fraction atom.
    pub(crate) fn genfrac(&mut self, st: Style) -> Result<Atom> {
        let beg = self.braced_delimiter()?;
        let end = self.braced_delimiter()?;
        let thickness = self.text_arg()?;
        self.text_arg()?; // the math style, which the grammar does not carry
        let f = self.frac(
            if zero_length(&thickness) {
                FRAC_NO_BAR
            } else {
                FRAC_BAR
            },
            st,
        )?;
        let bare = beg.is_empty() && end.is_empty();
        Ok(Atom::plain(vec![if bare {
            f
        } else {
            Delim::around(beg, end, f)
        }]))
    }

    /// bracedDelimiter reads {} or {delimiter}, as \genfrac takes them.
    pub(crate) fn braced_delimiter(&mut self) -> Result<String> {
        if self.next() != '{' {
            return Err(self.errorf("\\genfrac needs {delimiter}"));
        }
        self.pos += 1;
        let d = if self.next() == '}' {
            String::new()
        } else {
            self.delimiter()?
        };
        if self.next() != '}' {
            return Err(self.unexpected_in("}"));
        }
        self.pos += 1;
        Ok(d)
    }

    /// delimiter reads the delimiter after \left, \middle or \right.
    pub(crate) fn delimiter(&mut self) -> Result<String> {
        let c = self.next();
        if self.eof() {
            return Err(self.errorf("missing delimiter"));
        }
        if c != '\\' {
            self.pos += 1;
            return Ok(if c == '.' {
                String::new()
            } else {
                c.to_string()
            });
        }
        let name = self.read_command();
        if let Some((ch, _)) = DELIMITER_NAMES
            .iter()
            .find(|(_, n)| n.strip_prefix('\\') == Some(&name))
        {
            return Ok(ch.to_string());
        }
        if let Some(r) = symbol_command(&name) {
            return Ok(r.to_string());
        }
        if name == "unicode" {
            return Ok(self.unicode_arg()?.to_string());
        }
        Err(self.errorf(format_args!("\\{name} is not a delimiter")))
    }

    /// leftRight reads a left-delimited expression and returns its delimiter atom.
    pub(crate) fn left_right(&mut self, st: Style) -> Result<Atom> {
        let mut d = Delim {
            beg: self.delimiter()?,
            ..Delim::default()
        };
        let mut sep: Option<String> = None;
        loop {
            d.entries.push(self.parse_list(st, Term::Delim)?);
            if self.look_command("middle") {
                self.read_command();
                let next = self.delimiter()?;
                if sep.as_ref().is_some_and(|sep| *sep != next) {
                    return Err(
                        self.errorf("every \\middle of one \\left...\\right must be the same")
                    );
                }
                sep = Some(next);
            } else if self.look_command("right") {
                self.read_command();
                d.end = self.delimiter()?;
                d.sep = sep.unwrap_or_else(|| "|".to_string());
                return Ok(Atom::plain(vec![Node::Delim(d)]));
            } else {
                return Err(self.unexpected_in("\\right"));
            }
        }
    }

    /// environment reads \begin{name}...\end{name}. A split environment adds
    /// its items to the line it is in, with its line breaks and alignment
    /// points.
    pub(crate) fn environment(&mut self, l: &mut List, st: Style, top: bool) -> Result<()> {
        self.read_command();
        let arg = self.text_arg()?;
        let env_name = trim_space(&arg);
        let kind = match env_name {
            "split" if !top => {
                return Err(self.errorf("split is only allowed as a line of an equation"));
            }
            "split" => Env::Split,
            "aligned" | "gathered" | "cases" => Env::EqArray,
            _ => match MATRIX_ENVS.iter().find(|(name, _)| *name == env_name) {
                Some((_, fences)) => Env::Matrix(fences),
                None => {
                    return Err(self.errorf(format_args!(
                        "unknown environment {env_name}; supported: Bmatrix Vmatrix aligned bmatrix cases gathered matrix pmatrix split vmatrix"
                    )));
                }
            },
        };
        // The rows read, and the last row's cells but its open one. A split
        // has one open cell, its line; an equation array one cell in a row.
        let mut rows: Vec<Vec<List>> = Vec::new();
        let mut row: Vec<List> = Vec::new();
        let mut cell = List::new();
        loop {
            let items = self.parse_list(st, Term::Cell)?;
            append_all(&mut cell, items);
            if self.next() == '&' {
                self.pos += 1;
                match kind {
                    Env::Split => cell.push(Node::AlignPoint),
                    Env::EqArray => append_run(&mut cell, Run::upright("&")),
                    Env::Matrix(_) => row.push(std::mem::take(&mut cell)),
                }
            } else if self.look_command("\\") {
                self.read_command();
                if kind == Env::Split {
                    let aln_at = if self.look_command("docxalnat") {
                        self.aln_at()?
                    } else {
                        0
                    };
                    cell.push(Node::LineBreak(LineBreak { aln_at }));
                    continue;
                }
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            } else if self.look_command("end") {
                self.read_command();
                let end_name = self.text_arg()?;
                if trim_space(&end_name) != env_name {
                    return Err(self.errorf(format_args!(
                        "\\begin{{{env_name}}} ended by \\end{{{end_name}}}"
                    )));
                }
                if kind == Env::Split {
                    append_all(l, cell);
                    return Ok(());
                }
                // Every \\ starts a row, a trailing one included, so that
                // empty rows survive.
                row.push(cell);
                rows.push(row);
                l.push(finish_env(env_name, kind, rows));
                return Ok(());
            } else {
                return Err(self.unexpected_in(&format!("\\end{{{env_name}}}")));
            }
        }
    }

    /// aln_at reads \docxalnat{n}, n from 1 to 255.
    fn aln_at(&mut self) -> Result<i64> {
        self.read_command();
        let t = self.text_arg()?;
        gostd::strconv::atoi(trim_space(&t))
            .ok()
            .filter(|k| (1..=255).contains(k))
            .ok_or_else(|| self.errorf("\\docxalnat takes 1 to 255"))
    }
}

/// Env is a kind of environment.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Env {
    Split,
    EqArray,
    /// the characters around the matrix
    Matrix(&'static (&'static str, &'static str)),
}

/// MATRIX_ENVS are the matrix environments with the delimiters around them.
pub(crate) static MATRIX_ENVS: [(&str, (&str, &str)); 6] = [
    ("matrix", ("", "")),
    ("pmatrix", ("(", ")")),
    ("bmatrix", ("[", "]")),
    ("Bmatrix", ("{", "}")),
    ("vmatrix", ("|", "|")),
    ("Vmatrix", ("\u{2016}", "\u{2016}")),
];

/// finishEnv returns the node of the finished matrix or equation-array environment env_name.
fn finish_env(env_name: &str, kind: Env, rows: Vec<Vec<List>>) -> Node {
    match kind {
        Env::Matrix((beg, end)) => {
            let m = Node::Matrix(Matrix { rows });
            if env_name == "matrix" {
                m
            } else {
                Delim::around(*beg, *end, m)
            }
        }
        _ => {
            let a = Node::EqArr(EqArr {
                rows: rows.into_iter().flatten().map(|r| align_row(r).0).collect(),
            });
            if env_name == "cases" {
                Delim::around("{", "", a)
            } else {
                a
            }
        }
    }
}

/// script returns base with the scripts given.
fn script(base: List, sub: Option<List>, sup: Option<List>) -> Node {
    let (has_sub, has_sup) = (sub.is_some(), sup.is_some());
    Node::Script(Script {
        base,
        sub: sub.unwrap_or_default(),
        sup: sup.unwrap_or_default(),
        has_sub,
        has_sup,
    })
}

/// BOUNDARY_COMMANDS are the commands that end a large operator's unbraced body.
const BOUNDARY_COMMANDS: [&str; 14] = [
    "pm", "mp", "leq", "geq", "le", "ge", "neq", "ne", "approx", "equiv", "lt", "gt", "sim", "to",
];

/// charRun makes the run for one character in style st.
pub(crate) fn char_run(c: char, st: Style) -> Run {
    let sty = if st.sty.is_empty() {
        default_sty(c)
    } else {
        st.sty
    };
    Run {
        text: c.to_string(),
        sty,
        scr: st.scr.to_string(),
        plain: false,
        lit: st.lit,
    }
}

/// char_atom returns the atom of one character in style st.
fn char_atom(c: char, st: Style) -> Atom {
    Atom::plain(vec![Node::Run(char_run(c, st))])
}

/// runsOf returns the runs of text in style st, merged by effective style.
pub(crate) fn runs_of(text: &str, st: Style) -> List {
    let mut l = List::new();
    for c in text.chars() {
        append_run(&mut l, char_run(c, st));
    }
    l
}

/// symbolCommand returns the symbol rune for command name, if it is known.
pub(crate) fn symbol_command(name: &str) -> Option<char> {
    let named = || {
        SYMBOL_NAMES
            .iter()
            .find(|(_, n)| **n == name)
            .map(|(r, _)| *r)
    };
    SYMBOL_ALIASES.get(name).copied().or_else(named)
}

/// naryCommand returns the operator character for command name, if it is known.
pub(crate) fn nary_command(name: &str) -> Option<&'static str> {
    NARY_NAMES
        .iter()
        .find(|(_, n)| **n == name)
        .map(|(c, _)| *c)
}

/// accentCommand returns the combining character for command name, if it is known.
pub(crate) fn accent_command(name: &str) -> Option<&'static str> {
    let named = || {
        ACCENT_NAMES
            .iter()
            .find(|(_, n)| **n == name)
            .map(|(c, _)| *c)
    };
    ACCENT_ALIASES.get(name).copied().or_else(named)
}

/// zeroLength reports whether a \genfrac thickness is given and zero.
pub(crate) fn zero_length(s: &str) -> bool {
    let s = trim_space(s);
    let end = s
        .bytes()
        .position(|c| !c.is_ascii_digit() && c != b'.')
        .unwrap_or(s.len());
    gostd::strconv::parse_float(&s[..end], 64).is_ok_and(|v| v == 0.0)
}

/// STRUCTURE_COMMANDS are the commands that no symbol table lists.
const STRUCTURE_COMMANDS: &[&str] = &[
    "unicode",
    "text",
    "textrm",
    "textnormal",
    "mbox",
    "operatorname",
    "mathop",
    "frac",
    "dfrac",
    "tfrac",
    "cfrac",
    "sfrac",
    "docxlinfrac",
    "binom",
    "dbinom",
    "tbinom",
    "genfrac",
    "sqrt",
    "left",
    "middle",
    "right",
    "docxaccent",
    "overline",
    "underline",
    "docxovergroup",
    "docxundergroup",
    "underset",
    "overset",
    "stackrel",
    "prescript",
    "phantom",
    "vphantom",
    "hphantom",
    "smash",
    "docxphantom",
    "boxed",
    "cancel",
    "bcancel",
    "xcancel",
    "docxboxed",
    "docxbox",
    "docxfunc",
    "displaystyle",
    "textstyle",
    "scriptstyle",
    "scriptscriptstyle",
    "limits",
    "nolimits",
    "begin",
    "end",
    "\\",
    "docxalnat",
    "docxlit",
];

/// SupportedCommands lists the LaTeX commands the grammar reads, sorted.
pub fn supported_commands() -> Vec<String> {
    let names: BTreeSet<&str> = SYMBOL_NAMES
        .values()
        .chain(SYMBOL_ALIASES.keys())
        .chain(SPACE_ALIASES.keys())
        .chain(STYLE_COMMANDS.keys())
        .chain(SCRIPT_COMMANDS.keys())
        .chain(ACCENT_ALIASES.keys())
        .chain(NARY_NAMES.values())
        .chain(ACCENT_NAMES.values())
        .chain(GROUP_NAMES.keys())
        .chain(OPERATOR_NAMES.keys())
        .chain(LIMIT_NAMES.keys())
        .chain(STRUCTURE_COMMANDS)
        .copied()
        .collect();
    names.into_iter().map(|n| format!("\\{n}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The OMML of latex without its namespace declaration.
    fn omml(latex: &str, display: bool) -> String {
        la_te_x_to_omml(latex, display)
            .unwrap()
            .replacen(&format!(" xmlns:m=\"{OMMLNS}\""), "", 1)
    }

    #[test]
    fn latex_to_omml() {
        for (latex, want) in [
            (
                r"x^{a}_{b}",
                "<m:sSubSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sub><m:r><m:t>b</m:t></m:r></m:sub><m:sup><m:r><m:t>a</m:t></m:r></m:sup></m:sSubSup>",
            ),
            (
                r"\sum_{i=1}^{n} x_{i}+y",
                "<m:nary><m:naryPr><m:chr m:val=\"\u{2211}\"/></m:naryPr><m:sub><m:r><m:t>i=1</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:sSub><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sub><m:r><m:t>i</m:t></m:r></m:sub></m:sSub></m:e></m:nary><m:r><m:t>+y</m:t></m:r>",
            ),
            (
                r"\sum^{n}{x}",
                "<m:nary><m:naryPr><m:chr m:val=\"\u{2211}\"/><m:subHide m:val=\"1\"/></m:naryPr><m:sub></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>",
            ),
            (
                r"\lim_{n}{a}",
                r#"<m:func><m:fName><m:limLow><m:e><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>lim</m:t></m:r></m:e><m:lim><m:r><m:t>n</m:t></m:r></m:lim></m:limLow></m:fName><m:e><m:r><m:t>a</m:t></m:r></m:e></m:func>"#,
            ),
            (
                r"\mathbb{R}\mathbf{v}\text{if }x",
                r#"<m:r><m:rPr><m:scr m:val="double-struck"/></m:rPr><m:t>R</m:t></m:r><m:r><m:rPr><m:sty m:val="b"/></m:rPr><m:t>v</m:t></m:r><m:r><m:rPr><m:nor/></m:rPr><m:t xml:space="preserve">if </m:t></m:r><m:r><m:t>x</m:t></m:r>"#,
            ),
            (
                r"a\,b\quad c\!d",
                "<m:r><m:t>a\u{2009}b\u{2003}cd</m:t></m:r>",
            ),
            (r"x<y\&z", "<m:r><m:t>x&lt;y&amp;z</m:t></m:r>"),
            (
                r"\begin{aligned}a &= b \\ c &= d\end{aligned}",
                "<m:eqArr><m:e><m:r><m:t>a&amp;=b</m:t></m:r></m:e><m:e><m:r><m:t>c&amp;=d</m:t></m:r></m:e></m:eqArr>",
            ),
            (
                r"\begin{pmatrix}1 & 0\end{pmatrix}",
                "<m:d><m:e><m:m><m:mr><m:e><m:r><m:t>1</m:t></m:r></m:e><m:e><m:r><m:t>0</m:t></m:r></m:e></m:mr></m:m></m:e></m:d>",
            ),
            (
                r"\begin{split}a &= b \\ &= c\end{split}",
                "<m:r><m:t>a</m:t></m:r><m:r><m:rPr><m:aln/></m:rPr><m:t>=b</m:t></m:r><m:r><m:rPr><m:brk/><m:aln/></m:rPr><m:t>=c</m:t></m:r>",
            ),
            (
                r"\underbrace{a}_{n}",
                "<m:limLow><m:e><m:groupChr><m:groupChrPr><m:chr m:val=\"\u{23df}\"/><m:pos m:val=\"bot\"/><m:vertJc m:val=\"top\"/></m:groupChrPr><m:e><m:r><m:t>a</m:t></m:r></m:e></m:groupChr></m:e><m:lim><m:r><m:t>n</m:t></m:r></m:lim></m:limLow>",
            ),
        ] {
            assert_eq!(
                omml(latex, false),
                format!("<m:oMath>{want}</m:oMath>"),
                "{latex}"
            );
        }
        assert_eq!(
            omml(r"a=b \\ c=d", true),
            "<m:oMathPara><m:oMath><m:r><m:t>a=b</m:t></m:r></m:oMath><m:oMath><m:r><m:t>c=d</m:t></m:r></m:oMath></m:oMathPara>"
        );
    }

    #[test]
    fn errors() {
        for (latex, display, want) in [
            (
                r"a \\ b",
                false,
                r"at character 2: \\ starts a new line, which only display math ($$...$$) has",
            ),
            (r"\frac{a}{b \\ c}", true, r"\\ is only allowed"),
            ("a & b", false, "at character 2: & is only allowed"),
            (
                r"\foo",
                false,
                r"at character 0: unknown command \foo; supported commands: \  \! \# \$ \% \& \, ",
            ),
            ("x^", false, "at character 2: missing argument"),
            ("x^{a}^{b}", false, "at character 5: double superscript"),
            ("x_{a}_{b}", false, "double subscript"),
            ("}", false, "unexpected '}'"),
            (r"\frac{", false, "missing }"),
            (r"\right)", false, r"\right without its \left"),
            (r"\left(x", false, r"missing \right"),
            (
                r"\begin{array}x\end{array}",
                false,
                "unknown environment array",
            ),
            (
                r"\begin{matrix}x\end{pmatrix}",
                false,
                r"\begin{matrix} ended by \end{pmatrix}",
            ),
            (
                "a\0b",
                false,
                "invalid LaTeX: character U+0000 at byte 1 cannot appear in an equation",
            ),
            (r"\text{\alpha}", false, r"\alpha is not allowed in \text"),
            (
                r"\frac{\begin{split}a\end{split}}{b}",
                false,
                "split is only allowed",
            ),
            (
                r"\docxbox[x, ]{a}",
                false,
                r#"unknown flag "x" (allowed: opEmu, noBreak, diff)"#,
            ),
            (
                r"\unicode{xD800}",
                false,
                "is not a character an equation can hold",
            ),
            ("$", false, r"'$' is not allowed in an equation; write \$"),
        ] {
            let err = la_te_x_to_omml(latex, display).unwrap_err();
            assert!(
                err.is(&err_invalid_la_te_x()) && err.to_string().contains(want),
                "{latex}: {err}"
            );
        }
    }

    /// Runs f with a main thread's stack: an unoptimised build needs more
    /// than a test thread has.
    fn deep(f: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(f)
            .unwrap()
            .join()
            .unwrap();
    }

    /// Nesting is bounded, with braces and without.
    #[test]
    fn nesting() {
        deep(|| {
            for s in [
                "{",
                r"\sqrt",
                r"\sum",
                r"\sum{",
                r"\frac{",
                r"\left(",
                r"\begin{matrix}",
            ] {
                let err = parse_equation(&s.repeat(100_000), false).unwrap_err();
                assert!(
                    err.to_string().contains("nested more than 256 deep"),
                    "{s}: {err}"
                );
            }
        });
    }

    /// The deepest equation accepted is also written.
    #[test]
    fn deepest() {
        deep(|| {
            let latex = r"\sum".repeat(255) + &"{".repeat(127) + &"}".repeat(127);
            assert_eq!(
                canonical_la_te_x(&latex, false)
                    .unwrap()
                    .matches(r"\sum")
                    .count(),
                255
            );
            assert_eq!(
                la_te_x_to_omml(&latex, true)
                    .unwrap()
                    .matches("<m:box>")
                    .count(),
                126
            );
        });
    }

    /// The canonical form parses to the same equation and writes to itself.
    #[test]
    fn canonical() {
        for latex in [
            r"\frac12",
            r"\sqrt[{a]b}]{x}",
            r"\int_0^1 x\,dx",
            r"\sum\nolimits_{k}{k}",
            r"\mathop{\star}_{i}{x}",
            r"\left(a\middle|b\right)",
            r"\left.x\right\rangle",
            r"\genfrac{[}{]}{0pt}{}{a}{b}",
            r"\docxlinfrac{a+b}{2}",
            r"\begin{cases}1 & x>0 \\ 0 & \text{otherwise}\end{cases}",
            r"\begin{split}a &= b+c \\\docxalnat{1} &= d\end{split}",
            r"\underbrace{a+b}_{n}\overbrace{c}^{m}",
            r"\sin^{2}{x}",
            r"\operatorname*{tr}_{i}{A}",
            r"\sin x",
            r"\smash{w}\xcancel{w}",
            r"\mathbb{R}\mathsf{x}\mathrm{d}x\boldsymbol{\alpha}",
            r"a\ b\,c\:d\;e\quad f\qquad g~h\!i",
            r"f''(x)",
            r"{}_{a}^{b}X",
            r"{{x}}_{i}",
            r"\docxaccent{\unicode{x304}}{x}",
            r"\docxovergroup{\to}{x}",
            r"\docxphantom[show,transp]{x}",
            r"\docxboxed[hideTop,strikeH]{x}",
            r"\text{a  b}",
            r"\docxlit{\text{x}y}",
        ] {
            let eq = parse_equation(latex, false).unwrap();
            let c = write_equation(&eq);
            assert_eq!(parse_equation(&c, false).unwrap(), eq, "{latex} -> {c}");
            assert_eq!(canonical_la_te_x(&c, false).unwrap(), c, "{latex}");
        }
    }
}

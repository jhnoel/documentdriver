//! Reads a struct or enum item with its `#[tag(..)]` and `#[plan(..)]`.
use proc_macro::{Delimiter, TokenStream, TokenTree};

/// One `key = literal` of a tag: the literal's source text, or "" for a
/// bare key.
pub struct Pair {
    pub key: String,
    pub lit: String,
}

/// The tag pairs and plan flags on an item, a field or a variant.
#[derive(Default)]
pub struct Attrs {
    pub tag: Vec<Pair>,
    pub plan: Vec<Pair>,
}

impl Attrs {
    /// The unescaped value of a tag key.
    pub fn get(&self, key: &str) -> Result<Option<String>, String> {
        self.tag
            .iter()
            .find(|p| p.key == key)
            .map(|p| unquote(&p.lit))
            .transpose()
    }
    /// Whether the tag has the key.
    pub fn has(&self, key: &str) -> bool {
        self.tag.iter().any(|p| p.key == key)
    }
    /// Whether `#[plan(key)]` is given.
    pub fn flag(&self, key: &str) -> bool {
        self.plan.iter().any(|p| p.key == key)
    }
}

/// A named field, the single field of a newtype ("0"), or a variant.
pub struct Field {
    pub attrs: Attrs,
    pub name: String,
    pub ty: String,
}

/// The shape of the item.
pub enum Body {
    Struct(Vec<Field>),
    Newtype(Field),
    Enum(Vec<Field>),
}

/// The item a derive is on.
pub struct Item {
    pub name: String,
    /// `<'a>`, or "".
    pub lifetimes: String,
    pub body: Body,
}

/// A cursor over the tokens of one group.
struct Cursor {
    toks: Vec<TokenTree>,
    i: usize,
}

impl Cursor {
    fn new(s: TokenStream) -> Cursor {
        Cursor {
            toks: s.into_iter().collect(),
            i: 0,
        }
    }
    fn peek(&self) -> Option<&TokenTree> {
        self.toks.get(self.i)
    }
    fn next(&mut self) -> Option<TokenTree> {
        let t = self.toks.get(self.i).cloned();
        self.i += 1;
        t
    }
    fn at_punct(&self, c: char) -> bool {
        matches!(self.peek(), Some(TokenTree::Punct(p)) if p.as_char() == c)
    }
    fn eat_punct(&mut self, c: char) -> bool {
        let ok = self.at_punct(c);
        self.i += ok as usize;
        ok
    }
    fn ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(TokenTree::Ident(i)) => Ok(i.to_string()),
            t => Err(format!(
                "expected a name, found {}",
                t.map_or("the end".into(), |t| t.to_string())
            )),
        }
    }
    /// Reads the outer attributes, keeping `tag` and `plan`.
    fn attrs(&mut self) -> Result<Attrs, String> {
        let mut out = Attrs::default();
        while self.eat_punct('#') {
            let Some(TokenTree::Group(g)) = self.next() else {
                return Err("malformed attribute".into());
            };
            let mut c = Cursor::new(g.stream());
            let Some(TokenTree::Ident(name)) = c.next() else {
                continue;
            };
            let dst = match name.to_string().as_str() {
                "tag" => &mut out.tag,
                "plan" => &mut out.plan,
                _ => continue,
            };
            let Some(TokenTree::Group(g)) = c.next() else {
                return Err(format!("#[{name}] takes a list: #[{name}(..)]"));
            };
            pairs(g.stream(), dst)?;
        }
        Ok(out)
    }
    /// Skips `pub` and `pub(..)`.
    fn vis(&mut self) {
        if matches!(self.peek(), Some(TokenTree::Ident(i)) if i.to_string() == "pub") {
            self.i += 1;
            if matches!(self.peek(), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis)
            {
                self.i += 1;
            }
        }
    }
    /// Reads a type up to a comma outside angle brackets.
    fn ty(&mut self) -> String {
        let mut depth = 0;
        let mut dash = false;
        let mut out = TokenStream::new();
        while let Some(t) = self.peek() {
            if let TokenTree::Punct(p) = t {
                match p.as_char() {
                    ',' if depth == 0 => break,
                    '<' => depth += 1,
                    '>' if !dash => depth -= 1,
                    _ => {}
                }
                dash = p.as_char() == '-';
            } else {
                dash = false;
            }
            out.extend(self.next());
        }
        self.eat_punct(',');
        out.to_string()
    }
}

/// Reads `key = literal, key, ...`.
fn pairs(s: TokenStream, dst: &mut Vec<Pair>) -> Result<(), String> {
    let mut c = Cursor::new(s);
    while c.peek().is_some() {
        let key = c.ident()?;
        let key = key
            .strip_prefix("r#")
            .unwrap_or(&key)
            .trim_end_matches('_')
            .to_string();
        let mut lit = String::new();
        if c.eat_punct('=') {
            // A literal from a macro_rules capture is in an invisible group.
            lit = c
                .next()
                .ok_or("a key without a value")?
                .to_string()
                .trim()
                .to_string();
            if !lit.starts_with(['"', 'r']) {
                return Err(format!("{key} takes a string literal, found {lit}"));
            }
        }
        dst.push(Pair { key, lit });
        if !c.eat_punct(',') && c.peek().is_some() {
            return Err("expected a comma between tag keys".into());
        }
    }
    Ok(())
}

/// The value of a string literal's source text.
pub fn unquote(lit: &str) -> Result<String, String> {
    if let Some(raw) = lit.strip_prefix('r') {
        let raw = raw.trim_matches('#');
        return Ok(raw[1..raw.len() - 1].to_string());
    }
    let inner = lit
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or("expected a string literal")?;
    let mut out = String::new();
    let mut it = inner.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(c @ ('"' | '\\' | '\'')) => out.push(c),
            _ => return Err(format!("unsupported escape in {lit}")),
        }
    }
    Ok(out)
}

/// Parses the item a derive is on.
pub fn item(input: TokenStream) -> Result<Item, String> {
    let mut c = Cursor::new(input);
    c.attrs()?;
    c.vis();
    let kw = c.ident()?;
    let name = c.ident()?;
    let lifetimes = lifetimes(&mut c).ok_or_else(|| {
        format!("{name}: a derive of godrive takes no type parameters; implement the trait by hand")
    })?;
    let body = match (kw.as_str(), c.next()) {
        ("struct", Some(TokenTree::Group(g))) if g.delimiter() == Delimiter::Brace => {
            Body::Struct(fields(g.stream(), true)?)
        }
        ("struct", Some(TokenTree::Group(g))) => {
            let mut fs = fields(g.stream(), false)?;
            if fs.len() != 1 {
                return Err(format!(
                    "{name}: only a tuple struct of one field is supported"
                ));
            }
            Body::Newtype(fs.remove(0))
        }
        ("struct", _) => Body::Struct(Vec::new()),
        ("enum", Some(TokenTree::Group(g))) => Body::Enum(variants(g.stream())?),
        _ => return Err(format!("{name}: a struct or an enum is expected")),
    };
    Ok(Item {
        name,
        lifetimes,
        body,
    })
}

/// Reads `<'a, 'b>`, or nothing; None for any other parameters.
fn lifetimes(c: &mut Cursor) -> Option<String> {
    let mut out = String::new();
    if !c.at_punct('<') {
        return Some(out);
    }
    loop {
        match c.next()? {
            TokenTree::Punct(p) => {
                out.push(p.as_char());
                match p.as_char() {
                    '>' => return Some(out),
                    '\'' => out += &c.ident().ok()?,
                    '<' | ',' => {}
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
}

/// The fields of a struct body.
fn fields(s: TokenStream, named: bool) -> Result<Vec<Field>, String> {
    let mut c = Cursor::new(s);
    let mut out = Vec::new();
    while c.peek().is_some() {
        let attrs = c.attrs()?;
        c.vis();
        let mut name = out.len().to_string();
        if named {
            name = c.ident()?;
            if !c.eat_punct(':') {
                return Err(format!("expected : after {name}"));
            }
        }
        let ty = c.ty();
        out.push(Field { attrs, name, ty });
    }
    Ok(out)
}

/// The unit variants of an enum body.
fn variants(s: TokenStream) -> Result<Vec<Field>, String> {
    let mut c = Cursor::new(s);
    let mut out = Vec::new();
    while c.peek().is_some() {
        let attrs = c.attrs()?;
        let name = c.ident()?;
        if c.eat_punct('=') {
            c.ty();
        } else if !c.eat_punct(',') && c.peek().is_some() {
            return Err(format!("variant {name}: only unit variants are supported"));
        }
        out.push(Field {
            attrs,
            name,
            ty: String::new(),
        });
    }
    Ok(out)
}

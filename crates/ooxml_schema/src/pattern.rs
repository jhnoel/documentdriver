use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What a value must hold next, or where matching continues.
#[derive(Clone, Copy)]
enum Step {
    /// One ASCII character of the set (a bit per character).
    One(u128),
    /// Go on at both places.
    Fork(usize, usize),
    /// Go on there.
    Jump(usize),
    /// The end of the value.
    End,
}

/// How a part of a pattern is put together.
enum Expr {
    One(u128),
    Seq(Vec<Expr>),
    Any(Vec<Expr>),
    /// At least min times, and at most max.
    Repeat(Box<Expr>, usize, Option<usize>),
}

/// Reports whether all of v matches the XSD pattern p (implicitly
/// anchored), in time linear in v. It reads the part of the pattern
/// language the tables use: ASCII characters, `\d` and escaped
/// punctuation, `[...]` with ranges, groups, `|`, and the repetitions `?`,
/// `*`, `+`, `{n}`, `{n,}` and `{n,m}`. It returns None for any other
/// pattern.
pub fn pattern_matches(p: &str, v: &str) -> Option<bool> {
    thread_local!(static COMPILED: RefCell<HashMap<String, Option<Rc<[Step]>>>> = RefCell::default());
    let known = COMPILED.with(|c| c.borrow().get(p).cloned());
    let steps = known.unwrap_or_else(|| {
        let steps = compile(p);
        COMPILED.with(|c| c.borrow_mut().insert(p.to_string(), steps.clone()));
        steps
    })?;
    Some(run(&steps, v))
}

/// Follows every way through steps at once.
fn run(steps: &[Step], v: &str) -> bool {
    let mut seen = vec![usize::MAX; steps.len()];
    let (mut now, mut next) = (Vec::new(), Vec::new());
    let mut todo = vec![0];
    let mut at = 0;
    loop {
        // Every place reachable without reading a character.
        while let Some(i) = todo.pop() {
            if std::mem::replace(&mut seen[i], at) == at {
                continue;
            }
            match steps[i] {
                Step::Fork(a, b) => todo.extend([a, b]),
                Step::Jump(a) => todo.push(a),
                Step::One(_) | Step::End => next.push(i),
            }
        }
        std::mem::swap(&mut now, &mut next);
        next.clear();
        let Some(&c) = v.as_bytes().get(at) else {
            return now.iter().any(|&i| matches!(steps[i], Step::End));
        };
        for &i in &now {
            if let Step::One(set) = steps[i]
                && c.is_ascii()
                && set >> c & 1 == 1
            {
                todo.push(i + 1);
            }
        }
        if todo.is_empty() {
            return false;
        }
        at += 1;
    }
}

/// Compiles p, or returns None when it uses something `pattern_matches`
/// does not read.
fn compile(p: &str) -> Option<Rc<[Step]>> {
    let mut rest = p.as_bytes();
    let e = alternatives(&mut rest)?;
    if !rest.is_empty() {
        return None;
    }
    let mut steps = Vec::new();
    emit(&e, &mut steps);
    steps.push(Step::End);
    Some(steps.into())
}

/// Appends the steps of e, which go on after its last one.
fn emit(e: &Expr, out: &mut Vec<Step>) {
    match e {
        Expr::One(set) => out.push(Step::One(*set)),
        Expr::Seq(es) => es.iter().for_each(|e| emit(e, out)),
        Expr::Any(es) => {
            let mut ends = Vec::new();
            for (i, e) in es.iter().enumerate() {
                let fork = out.len();
                if i + 1 < es.len() {
                    out.push(Step::End);
                }
                emit(e, out);
                if i + 1 < es.len() {
                    ends.push(out.len());
                    out.push(Step::End);
                    out[fork] = Step::Fork(fork + 1, out.len());
                }
            }
            for i in ends {
                out[i] = Step::Jump(out.len());
            }
        }
        Expr::Repeat(e, min, max) => {
            (0..*min).for_each(|_| emit(e, out));
            for _ in *min..max.unwrap_or(min + 1) {
                let fork = out.len();
                out.push(Step::End);
                emit(e, out);
                if max.is_none() {
                    out.push(Step::Jump(fork));
                }
                out[fork] = Step::Fork(fork + 1, out.len());
            }
        }
    }
}

/// Reads alternatives up to a `)` or the end.
fn alternatives(p: &mut &[u8]) -> Option<Expr> {
    let mut all = Vec::new();
    loop {
        let mut seq = Vec::new();
        while !matches!(p.first(), None | Some(b'|' | b')')) {
            seq.push(repeated(p)?);
        }
        all.push(Expr::Seq(seq));
        if p.first() != Some(&b'|') {
            return Some(Expr::Any(all));
        }
        next(p);
    }
}

/// Reads one character, set or group with its repetition.
fn repeated(p: &mut &[u8]) -> Option<Expr> {
    let e = match next(p)? {
        b'(' => {
            let e = alternatives(p)?;
            (next(p)? == b')').then_some(e)?
        }
        b'[' => Expr::One(set(p)?),
        b'\\' => Expr::One(escaped(p)?),
        b'.' | b'*' | b'+' | b'?' | b'{' | b'}' | b']' | b'^' | b'$' => return None,
        c => Expr::One(bit(c)?),
    };
    let (min, max) = match p.first() {
        Some(b'?') => (0, Some(1)),
        Some(b'*') => (0, None),
        Some(b'+') => (1, None),
        Some(b'{') => {
            let end = p.iter().position(|&c| c == b'}')?;
            let s = std::str::from_utf8(&p[1..end]).ok()?;
            *p = &p[end..];
            match s.split_once(',') {
                None => (s.parse().ok()?, Some(s.parse().ok()?)),
                Some((min, "")) => (min.parse().ok()?, None),
                Some((min, max)) => (min.parse().ok()?, Some(max.parse().ok()?)),
            }
        }
        _ => return Some(e),
    };
    next(p);
    Some(Expr::Repeat(Box::new(e), min, max))
}

/// Reads a character set after its `[`.
fn set(p: &mut &[u8]) -> Option<u128> {
    let mut all = 0;
    loop {
        let from = match next(p)? {
            b']' => return Some(all),
            b'\\' => {
                all |= escaped(p)?;
                continue;
            }
            b'^' if all == 0 => return None,
            c => c,
        };
        let to = match p {
            [b'-', c, ..] if *c != b']' => {
                let c = *c;
                *p = &p[2..];
                c
            }
            _ => from,
        };
        for c in from..=to {
            all |= bit(c)?;
        }
    }
}

/// Reads what follows a backslash: a digit's class, or punctuation that
/// stands for itself.
fn escaped(p: &mut &[u8]) -> Option<u128> {
    match next(p)? {
        b'd' => Some((b'0'..=b'9').fold(0, |all, c| all | 1 << c)),
        c if c.is_ascii_punctuation() => bit(c),
        _ => None,
    }
}

/// Returns the set of the one character c.
fn bit(c: u8) -> Option<u128> {
    c.is_ascii().then(|| 1 << c)
}

/// Takes the next byte of p.
fn next(p: &mut &[u8]) -> Option<u8> {
    let (&c, rest) = p.split_first()?;
    *p = rest;
    Some(c)
}

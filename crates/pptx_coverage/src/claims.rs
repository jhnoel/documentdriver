use crate::*;
use std::sync::OnceLock;

/// Status is a coverage status. Read statuses say what the views show of
/// a path, write statuses what plans can do to it; an item has one of
/// each, and its overall status is the strongest (Overall).
pub type Status = &'static str;

/// projected in the JSON and SVG views
pub const READ_MODELLED: &str = "read-modelled";

/// settable through a plan
pub const WRITE_CODEC: &str = "write-codec";

/// settable, and written back as shown it is a no-op
pub const ROUND_TRIP_LAW: &str = "round-trip-law";

/// shown as raw XML, or carried untouched by the codec that rewrites its element
pub const PRESERVED_RAW: &str = "preserved-raw";

/// the read model records an omission
pub const OMITTED_WITH_REASON: &str = "omitted-with-reason";

/// excluded by the design
pub const NON_GOAL: &str = "non-goal";

/// none of the above: the gap list
pub const UNKNOWN: &str = "unknown";

/// Dim is the dimension a claim speaks for.
pub type Dim = &'static str;

/// Dimensions.
pub const READ: &str = "read";

pub const WRITE: &str = "write";

/// Claim declares what one reader or codec honours: the paths (patterns,
/// below) and, for an enumerated attribute, the values. Every claim except
/// non-goals is checked against behaviour by this package's tests: a read
/// claim by changing the path in a probe deck and comparing the views, a
/// write claim by a plan that sets it, a carry claim by a plan that
/// rewrites the element around it.
///
/// Patterns are universe paths with "*" for any run of characters within
/// one step, "**" for any number of whole steps (zero included) and
/// "{a,b}" for alternatives. Within a dimension the first matching claim
/// decides.
#[derive(Default)]
pub struct Claim {
    pub by: &'static str,
    pub dim: Dim,
    pub status: Status,
    pub paths: Vec<String>,
    /// Except are patterns the claim does not cover although Paths match.
    pub except: Vec<String>,
    /// Values, for an enumerated attribute, lists the values the claim
    /// covers; nil covers every value.
    pub values: Option<Vec<String>>,
    /// Facet names a per-value capability instead of a status: Has says
    /// which values have it, and the claim does not set the paths' status.
    /// Has reads the code's own table, so the facet follows the code.
    pub facet: &'static str,
    pub has: Option<fn(&str) -> bool>,
    pub note: &'static str,
    pub(crate) compiled: OnceLock<Compiled>,
}

/// The compiled patterns of a claim.
pub(crate) struct Compiled {
    paths: Vec<Pattern>,
    except: Vec<Pattern>,
}

impl Claim {
    /// Matches reports whether path matches one of the claim's patterns.
    pub fn matches(&self, path: &str) -> bool {
        let c = self.compiled.get_or_init(|| Compiled {
            paths: self.paths.iter().map(|p| compile_pattern(p)).collect(),
            except: self.except.iter().map(|p| compile_pattern(p)).collect(),
        });
        !c.except.iter().any(|re| re.matches(path)) && c.paths.iter().any(|re| re.matches(path))
    }

    /// Covers reports whether the claim covers value v (all values when it
    /// lists none).
    pub fn covers(&self, v: &str) -> bool {
        self.values
            .as_ref()
            .is_none_or(|vs| vs.iter().any(|x| x == v))
    }
}

/// A compiled coverage path pattern. It matches a whole path.
pub(crate) struct Pattern(Vec<Piece>);

/// One piece of a pattern, in matching order.
enum Piece {
    /// This text.
    Text(Vec<u8>),
    /// Any run of characters within one step.
    Star,
    /// One of these.
    Alt(Vec<Vec<Piece>>),
    /// Any number of whole steps, each with the slash after it.
    LeadingSteps,
    /// Any number of whole steps, each with the slash before it.
    Steps,
    /// Any text on one line.
    Any,
}

impl Pattern {
    /// Reports whether path matches the pattern.
    pub(crate) fn matches(&self, path: &str) -> bool {
        match_pieces(&self.0, path.as_bytes(), &|rest| rest.is_empty())
    }
}

/// Reports whether s starts with a match of ps whose rest satisfies then.
fn match_pieces(ps: &[Piece], s: &[u8], then: &dyn Fn(&[u8]) -> bool) -> bool {
    let Some((p, ps)) = ps.split_first() else {
        return then(s);
    };
    // The length of the step s starts with.
    let step = |s: &[u8]| s.iter().position(|&c| c == b'/').unwrap_or(s.len());
    match p {
        Piece::Text(t) => s
            .strip_prefix(&t[..])
            .is_some_and(|rest| match_pieces(ps, rest, then)),
        Piece::Star => (0..=step(s)).any(|n| match_pieces(ps, &s[n..], then)),
        Piece::Alt(alts) => alts
            .iter()
            .any(|a| match_pieces(a, s, &|rest| match_pieces(ps, rest, then))),
        Piece::LeadingSteps => {
            let mut s = s;
            loop {
                if match_pieces(ps, s, then) {
                    return true;
                }
                match step(s) {
                    n if n > 0 && n < s.len() => s = &s[n + 1..],
                    _ => return false,
                }
            }
        }
        Piece::Steps => {
            let mut s = s;
            loop {
                if match_pieces(ps, s, then) {
                    return true;
                }
                match s.strip_prefix(b"/") {
                    Some(rest) if step(rest) > 0 => s = &rest[step(rest)..],
                    _ => return false,
                }
            }
        }
        Piece::Any => !s.contains(&b'\n') && match_pieces(ps, &[], then),
    }
}

/// compilePattern compiles a coverage path pattern.
pub(crate) fn compile_pattern(p: &str) -> Pattern {
    if p == "**" {
        return Pattern(vec![Piece::Any]);
    }
    let mut out = Vec::new();
    let mut sep = false;
    for (i, s) in split_steps(p).into_iter().enumerate() {
        if s == "**" {
            // Zero or more whole steps.
            out.push(if i == 0 {
                Piece::LeadingSteps
            } else {
                Piece::Steps
            });
            continue;
        }
        if sep {
            out.push(Piece::Text(b"/".to_vec()));
        }
        out.extend(compile_step(s));
        sep = true;
    }
    Pattern(out)
}

/// splitSteps splits a pattern at the slashes outside braces.
pub(crate) fn split_steps(p: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (i, c) in p.bytes().enumerate() {
        match c {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'/' if depth == 0 => {
                out.push(&p[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&p[start..]);
    out
}

/// Compiles one pattern step. An alternative may span steps
/// ("a:buChar/@char"): its slashes are text.
fn compile_step(mut s: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    while !s.is_empty() {
        if let Some(rest) = s.strip_prefix('*') {
            out.push(Piece::Star);
            s = rest;
        } else if let Some((alts, rest)) = s.strip_prefix('{').and_then(|r| r.split_once('}')) {
            out.push(Piece::Alt(alts.split(',').map(compile_step).collect()));
            s = rest;
        } else {
            let n = s[1..].find(['*', '{']).map_or(s.len(), |i| i + 1);
            out.push(Piece::Text(s.as_bytes()[..n].to_vec()));
            s = &s[n..];
        }
    }
    out
}

/// Decide returns the first claim of dimension d (status claims, not
/// facets) matching path, or nil.
pub fn decide(d: &str, path: &str) -> Option<&'static Claim> {
    CLAIMS
        .iter()
        .find(|c| c.dim == d && c.facet.is_empty() && c.matches(path))
}

/// Facets returns the facet claims matching path.
pub fn facets(path: &str) -> Vec<&'static Claim> {
    CLAIMS
        .iter()
        .filter(|c| !c.facet.is_empty() && c.matches(path))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        for (p, path, want) in [
            ("**", "a/b", true),
            ("**", "", true),
            ("a/**", "a", true),
            ("a/**", "a/b/@c", true),
            ("a/**", "ab", false),
            ("a/**", "a/", false),
            ("a/**/c", "a/c", true),
            ("a/**/c", "a/b/b/c", true),
            ("a/**/c", "a/bc", false),
            ("**/c", "c", true),
            ("**/c", "a/b/c", true),
            ("**/c", "a/bc", false),
            ("**/{b,c}/**", "a/c/d", true),
            ("a/@*", "a/@x", true),
            ("a/@*", "a/@x/y", false),
            ("a/*/c", "a//c", true),
            ("(a:CT_X)/*/@val", "(a:CT_X)/a:b/@val", true),
            ("a/{b,b/@c}", "a/b/@c", true),
            ("a/{b,b/@c}/d", "a/b/@c/d", true),
            ("{a/b,c}/d", "a/b/d", true),
            ("{a/b,c}/d", "a/d", false),
            ("a.c", "abc", false),
        ] {
            assert_eq!(compile_pattern(p).matches(path), want, "{p} on {path}");
        }
    }

    #[test]
    fn covers() {
        let c = Claim::default();
        assert!(c.covers("x"));
        let c = Claim {
            values: Some(vec!["y".to_string()]),
            ..Claim::default()
        };
        assert!(!c.covers("x") && c.covers("y"));
    }
}

use std::collections::BTreeMap;
use std::sync::LazyLock;

/// symbolNames maps characters to the LaTeX command written for them; the
/// parser reads each command back as its character. Every character has
/// one command, so writing and reading are inverse.
pub(crate) static SYMBOL_NAMES: LazyLock<BTreeMap<char, &'static str>> = LazyLock::new(|| {
    BTreeMap::from([
        ('#', "#"),
        ('$', "$"),
        ('%', "%"),
        ('\u{5c}', "backslash"),
        ('_', "_"),
        ('{', "{"),
        ('}', "}"),
        ('\u{ac}', "neg"),
        ('\u{b0}', "degree"),
        ('\u{b1}', "pm"),
        ('\u{d7}', "times"),
        ('\u{f7}', "div"),
        ('\u{393}', "Gamma"),
        ('\u{394}', "Delta"),
        ('\u{398}', "Theta"),
        ('\u{39b}', "Lambda"),
        ('\u{39e}', "Xi"),
        ('\u{3a0}', "Pi"),
        ('\u{3a3}', "Sigma"),
        ('\u{3a5}', "Upsilon"),
        ('\u{3a6}', "Phi"),
        ('\u{3a8}', "Psi"),
        ('\u{3a9}', "Omega"),
        ('\u{3b1}', "alpha"),
        ('\u{3b2}', "beta"),
        ('\u{3b3}', "gamma"),
        ('\u{3b4}', "delta"),
        ('\u{3b5}', "varepsilon"),
        ('\u{3b6}', "zeta"),
        ('\u{3b7}', "eta"),
        ('\u{3b8}', "theta"),
        ('\u{3b9}', "iota"),
        ('\u{3ba}', "kappa"),
        ('\u{3bb}', "lambda"),
        ('\u{3bc}', "mu"),
        ('\u{3bd}', "nu"),
        ('\u{3be}', "xi"),
        ('\u{3c0}', "pi"),
        ('\u{3c1}', "rho"),
        ('\u{3c2}', "varsigma"),
        ('\u{3c3}', "sigma"),
        ('\u{3c4}', "tau"),
        ('\u{3c5}', "upsilon"),
        ('\u{3c6}', "varphi"),
        ('\u{3c7}', "chi"),
        ('\u{3c8}', "psi"),
        ('\u{3c9}', "omega"),
        ('\u{3d1}', "vartheta"),
        ('\u{3d5}', "phi"),
        ('\u{3d6}', "varpi"),
        ('\u{3f1}', "varrho"),
        ('\u{3f5}', "epsilon"),
        ('\u{2016}', "|"),
        ('\u{2020}', "dagger"),
        ('\u{2021}', "ddagger"),
        ('\u{2026}', "ldots"),
        ('\u{2032}', "prime"),
        ('\u{210f}', "hbar"),
        ('\u{2111}', "Im"),
        ('\u{2113}', "ell"),
        ('\u{2118}', "wp"),
        ('\u{211c}', "Re"),
        ('\u{2135}', "aleph"),
        ('\u{2190}', "leftarrow"),
        ('\u{2191}', "uparrow"),
        ('\u{2192}', "to"),
        ('\u{2193}', "downarrow"),
        ('\u{2194}', "leftrightarrow"),
        ('\u{2196}', "nwarrow"),
        ('\u{2197}', "nearrow"),
        ('\u{2198}', "searrow"),
        ('\u{2199}', "swarrow"),
        ('\u{21a6}', "mapsto"),
        ('\u{21a9}', "hookleftarrow"),
        ('\u{21aa}', "hookrightarrow"),
        ('\u{21cc}', "rightleftharpoons"),
        ('\u{21d0}', "Leftarrow"),
        ('\u{21d1}', "Uparrow"),
        ('\u{21d2}', "Rightarrow"),
        ('\u{21d3}', "Downarrow"),
        ('\u{21d4}', "Leftrightarrow"),
        ('\u{2200}', "forall"),
        ('\u{2202}', "partial"),
        ('\u{2203}', "exists"),
        ('\u{2204}', "nexists"),
        ('\u{2205}', "emptyset"),
        ('\u{2207}', "nabla"),
        ('\u{2208}', "in"),
        ('\u{2209}', "notin"),
        ('\u{220b}', "ni"),
        ('\u{2210}', "amalg"),
        ('\u{2213}', "mp"),
        ('\u{2216}', "setminus"),
        ('\u{2218}', "circ"),
        ('\u{2219}', "bullet"),
        ('\u{221a}', "surd"),
        ('\u{221d}', "propto"),
        ('\u{221e}', "infty"),
        ('\u{2220}', "angle"),
        ('\u{2223}', "mid"),
        ('\u{2225}', "parallel"),
        ('\u{2227}', "land"),
        ('\u{2228}', "lor"),
        ('\u{2229}', "cap"),
        ('\u{222a}', "cup"),
        ('\u{2234}', "therefore"),
        ('\u{2235}', "because"),
        ('\u{223c}', "sim"),
        ('\u{2240}', "wr"),
        ('\u{2243}', "simeq"),
        ('\u{2245}', "cong"),
        ('\u{2248}', "approx"),
        ('\u{2250}', "doteq"),
        ('\u{2260}', "neq"),
        ('\u{2261}', "equiv"),
        ('\u{2264}', "leq"),
        ('\u{2265}', "geq"),
        ('\u{226a}', "ll"),
        ('\u{226b}', "gg"),
        ('\u{227a}', "prec"),
        ('\u{227b}', "succ"),
        ('\u{2282}', "subset"),
        ('\u{2283}', "supset"),
        ('\u{2286}', "subseteq"),
        ('\u{2287}', "supseteq"),
        ('\u{228e}', "uplus"),
        ('\u{2293}', "sqcap"),
        ('\u{2294}', "sqcup"),
        ('\u{2295}', "oplus"),
        ('\u{2296}', "ominus"),
        ('\u{2297}', "otimes"),
        ('\u{2298}', "oslash"),
        ('\u{2299}', "odot"),
        ('\u{22a2}', "vdash"),
        ('\u{22a3}', "dashv"),
        ('\u{22a5}', "perp"),
        ('\u{22c5}', "cdot"),
        ('\u{22c6}', "star"),
        ('\u{22ee}', "vdots"),
        ('\u{22ef}', "cdots"),
        ('\u{22f1}', "ddots"),
        ('\u{2308}', "lceil"),
        ('\u{2309}', "rceil"),
        ('\u{230a}', "lfloor"),
        ('\u{230b}', "rfloor"),
        ('\u{25b3}', "triangle"),
        ('\u{27e6}', "llbracket"),
        ('\u{27e7}', "rrbracket"),
        ('\u{27e8}', "langle"),
        ('\u{27e9}', "rangle"),
        ('\u{27f5}', "longleftarrow"),
        ('\u{27f6}', "longrightarrow"),
        ('\u{27f8}', "Longleftarrow"),
        ('\u{27f9}', "Longrightarrow"),
        ('\u{27fa}', "iff"),
        ('\u{2aaf}', "preceq"),
        ('\u{2ab0}', "succeq"),
    ])
});

/// symbolAliases are commands the parser also reads, for the characters
/// above or for characters with no command of their own.
pub(crate) static SYMBOL_ALIASES: LazyLock<BTreeMap<&'static str, char>> = LazyLock::new(|| {
    BTreeMap::from([
        ("&", '&'),
        ("Vert", '\u{2016}'),
        ("ast", '*'),
        ("cdotp", '\u{22c5}'),
        ("colon", ':'),
        ("dots", '\u{2026}'),
        ("ge", '\u{2265}'),
        ("geqslant", '\u{2265}'),
        ("gets", '\u{2190}'),
        ("gt", '>'),
        ("implies", '\u{27f9}'),
        ("lVert", '\u{2016}'),
        ("lbrace", '{'),
        ("lbrack", '['),
        ("le", '\u{2264}'),
        ("leqslant", '\u{2264}'),
        ("lnot", '\u{ac}'),
        ("lt", '<'),
        ("lvert", '|'),
        ("ne", '\u{2260}'),
        ("rVert", '\u{2016}'),
        ("rbrace", '}'),
        ("rbrack", ']'),
        ("rightarrow", '\u{2192}'),
        ("rvert", '|'),
        ("vee", '\u{2228}'),
        ("vert", '|'),
        ("wedge", '\u{2227}'),
    ])
});

/// spaceCommands map spacing characters to commands; "~" is the no-break
/// space. \qquad is two em spaces.
pub(crate) static SPACE_COMMANDS: LazyLock<BTreeMap<char, &'static str>> = LazyLock::new(|| {
    BTreeMap::from([
        (' ', "\\ "),
        ('\u{a0}', "~"),
        ('\u{2002}', "\\enspace"),
        ('\u{2003}', "\\quad"),
        ('\u{2005}', "\\;"),
        ('\u{2009}', "\\,"),
        ('\u{205f}', "\\:"),
    ])
});

/// spaceAliases are the other spacing commands the parser reads.
pub(crate) static SPACE_ALIASES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            (" ", " "),
            ("!", ""),
            (",", "\u{2009}"),
            (":", "\u{205f}"),
            (";", "\u{2005}"),
            ("enspace", "\u{2002}"),
            ("medspace", "\u{205f}"),
            ("negthinspace", ""),
            ("qquad", "\u{2003}\u{2003}"),
            ("quad", "\u{2003}"),
            ("thickspace", "\u{2005}"),
            ("thinspace", "\u{2009}"),
        ])
    });

/// naryNames are the large operators; other n-ary characters are written
/// \mathop{c}.
pub(crate) static NARY_NAMES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("∏", "prod"),
            ("∐", "coprod"),
            ("∑", "sum"),
            ("∫", "int"),
            ("∬", "iint"),
            ("∭", "iiint"),
            ("∮", "oint"),
            ("∯", "oiint"),
            ("∰", "oiiint"),
            ("⋀", "bigwedge"),
            ("⋁", "bigvee"),
            ("⋂", "bigcap"),
            ("⋃", "bigcup"),
            ("⨀", "bigodot"),
            ("⨁", "bigoplus"),
            ("⨂", "bigotimes"),
            ("⨄", "biguplus"),
            ("⨆", "bigsqcup"),
        ])
    });

/// accentNames are the accents; other accent characters are written
/// \docxaccent{c}{x}.
pub(crate) static ACCENT_NAMES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("̀", "grave"),
            ("́", "acute"),
            ("̂", "hat"),
            ("̃", "tilde"),
            ("̅", "bar"),
            ("̆", "breve"),
            ("̇", "dot"),
            ("̈", "ddot"),
            ("̊", "mathring"),
            ("̌", "check"),
            ("⃖", "overleftarrow"),
            ("⃗", "vec"),
            ("⃛", "dddot"),
            ("⃡", "overleftrightarrow"),
        ])
    });

/// accentAliases are other accent commands the parser reads.
pub(crate) static ACCENT_ALIASES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("overrightarrow", "⃗"),
            ("widecheck", "̌"),
            ("widehat", "̂"),
            ("widetilde", "̃"),
        ])
    });

/// groupNames are the grouping characters with their position.
pub(crate) static GROUP_NAMES: LazyLock<BTreeMap<&'static str, (&'static str, bool)>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("overbrace", ("⏞", true)),
            ("overbracket", ("⎴", true)),
            ("overparen", ("⏜", true)),
            ("underbrace", ("⏟", false)),
            ("underbracket", ("⎵", false)),
            ("underparen", ("⏝", false)),
        ])
    });

/// operatorNames are written \name for an upright run of that name. The
/// limit names take limits below and above (\lim_{x} is m:limLow).
pub(crate) static OPERATOR_NAMES: LazyLock<BTreeMap<&'static str, bool>> = LazyLock::new(|| {
    BTreeMap::from([
        ("arccos", true),
        ("arcsin", true),
        ("arctan", true),
        ("arg", true),
        ("cos", true),
        ("cosh", true),
        ("cot", true),
        ("coth", true),
        ("csc", true),
        ("deg", true),
        ("dim", true),
        ("exp", true),
        ("hom", true),
        ("ker", true),
        ("lg", true),
        ("ln", true),
        ("log", true),
        ("sec", true),
        ("sin", true),
        ("sinh", true),
        ("tan", true),
        ("tanh", true),
    ])
});

pub(crate) static LIMIT_NAMES: LazyLock<BTreeMap<&'static str, bool>> = LazyLock::new(|| {
    BTreeMap::from([
        ("Pr", true),
        ("det", true),
        ("gcd", true),
        ("inf", true),
        ("lim", true),
        ("liminf", true),
        ("limsup", true),
        ("max", true),
        ("min", true),
        ("sup", true),
    ])
});

/// styleCommands set m:sty; scriptCommands set m:scr.
pub(crate) static STYLE_COMMANDS: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("bm", "bi"),
            ("boldsymbol", "bi"),
            ("mathbf", "b"),
            ("mathit", "i"),
            ("mathrm", "p"),
            ("mathup", "p"),
        ])
    });

pub(crate) static SCRIPT_COMMANDS: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("mathbb", "double-struck"),
            ("mathcal", "script"),
            ("mathfrak", "fraktur"),
            ("mathscr", "script"),
            ("mathsf", "sans-serif"),
            ("mathtt", "monospace"),
        ])
    });

pub(crate) static STYLE_NAMES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("b", "mathbf"),
            ("bi", "boldsymbol"),
            ("i", "mathit"),
            ("p", "mathrm"),
        ])
    });

pub(crate) static SCRIPT_NAMES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("double-struck", "mathbb"),
            ("fraktur", "mathfrak"),
            ("monospace", "mathtt"),
            ("sans-serif", "mathsf"),
            ("script", "mathcal"),
        ])
    });

/// delimiterNames are the delimiters \left and \right write by name.
pub(crate) static DELIMITER_NAMES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("", "."),
            ("\\", "\\backslash"),
            ("{", "\\{"),
            ("}", "\\}"),
            ("‖", "\\|"),
            ("⌈", "\\lceil"),
            ("⌉", "\\rceil"),
            ("⌊", "\\lfloor"),
            ("⌋", "\\rfloor"),
            ("⟦", "\\llbracket"),
            ("⟧", "\\rrbracket"),
            ("⟨", "\\langle"),
            ("⟩", "\\rangle"),
        ])
    });

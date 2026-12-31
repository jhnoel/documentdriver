//! The methods of a Python document class, one or more per command.
use crate::pytext::{ident, literal, quote, title, tuple};
use crate::*;

/// One parameter of a generated method.
#[derive(Clone, Default)]
pub struct Param {
    /// The Python name, the annotation and the default ("" for a required
    /// parameter).
    pub name: String,
    pub typ: String,
    pub def: &'static str,
    /// The flag it sets ("--view"); "" for an argument.
    pub flag: String,
    /// The expression the method's body passes on.
    pub value: String,
    /// What the flag does, in the SDK's words.
    pub doc: String,
}

impl Param {
    /// Returns the parameter as the signature declares it.
    pub fn decl(&self) -> String {
        let def = if self.def.is_empty() {
            String::new()
        } else {
            format!(" = {}", self.def)
        };
        format!("{}: {}{def}", self.name, self.typ)
    }

    /// Returns an Optional[typ] parameter that defaults to None and is
    /// passed on as it is.
    fn optional(name: &str, typ: &str, flag: &str) -> Param {
        Param {
            name: name.into(),
            typ: format!("Optional[{typ}]"),
            def: "None",
            flag: flag.into(),
            value: name.into(),
            doc: String::new(),
        }
    }
}

/// One generated method of a Document class.
#[derive(Clone, Default)]
pub struct Method {
    pub name: String,
    /// Marks a classmethod, which also gets a module-level function.
    pub class: bool,
    /// The positional parameters, and the keyword-only ones.
    pub args: Vec<Param>,
    pub keywords: Vec<Param>,
    /// The return annotation.
    pub result: &'static str,
    /// The base-class method the body calls, and what it is passed.
    pub call: &'static str,
    pub passed: Vec<String>,
    /// The docstring's first line, and what the command does.
    pub summary: String,
    pub help: String,
    /// The method whose docstring has the help, when this one leaves it out.
    pub see: String,
}

/// Returns the parameter of a positional argument, by a closed table.
fn positional(format: &str, arg: &str, omittable: bool) -> Result<Param> {
    let of = |name: &str, typ: &str, value: String| Param {
        name: name.into(),
        typ: typ.into(),
        value,
        ..Default::default()
    };
    let mut p = match arg {
        "query" | "address" => of(arg, "str", arg.into()),
        "part|address" => of("part_or_address", "str", "part_or_address".into()),
        "plan.json|-" => of(
            "plan",
            "PlanInput",
            format!("plan_bytes(plan, {})", quote(format)),
        ),
        _ if arg == format!("other.{format}") => of(
            "other",
            r#"Union["Document", Source]"#,
            "Other(other)".into(),
        ),
        _ => {
            return Err(format!(
                "argument {arg:?} has no parameter in the table of docs/python-sdk-design.md, section 4"
            ));
        }
    };
    if omittable {
        (p.typ, p.def) = (format!("Optional[{}]", p.typ), "None");
    }
    Ok(p)
}

/// Returns c's positional arguments after the document, each with whether it
/// may be left out.
pub fn operands<'a>(format: &str, c: &'a cli::Command) -> Result<Vec<(&'a str, bool)>> {
    let mut args = &c.args[..];
    if !c.no_document {
        match args.split_first() {
            Some((first, rest)) if first.ends_with(&format!(".{format}")) => args = rest,
            _ => {
                return Err(format!(
                    "the first argument is not a .{format} document: {args:?}"
                ));
            }
        }
    }
    Ok(args
        .iter()
        .map(|a| (a.as_str(), false))
        .chain(c.optional.iter().map(|a| (a.as_str(), true)))
        .collect())
}

/// Returns the keyword parameter of a flag, by a closed table.
fn flag_param(format: &str, f: &cli::Flag) -> Result<Param> {
    let name = &ident(&f.name)?;
    let flag = &format!("--{}", f.name);
    if f.value.is_empty() {
        return Ok(Param {
            name: name.into(),
            typ: "bool".into(),
            def: "False",
            flag: flag.into(),
            value: name.into(),
            doc: String::new(),
        });
    }
    if !f.enum_.is_empty() {
        return Ok(Param::optional(name, &literal(&f.enum_), flag));
    }
    if f.value.ends_with(&format!(".{format}")) {
        let p = Param::optional(name, r#"Union["Document", Source]"#, flag);
        return Ok(Param {
            value: format!("None if {name} is None else Other({name})"),
            ..p
        });
    }
    if f.value == "doc.html|-" {
        // The program reads it from a file the call holds.
        return Ok(Param {
            value: format!("None if {name} is None else Other(text_bytes({name}))"),
            ..Param::optional(name, "Text", flag)
        });
    }
    let typ = match (f.value.as_str(), f.name.as_str()) {
        // The table does not say whether n is an integer, so each is listed.
        ("n", "limit" | "offset") => "int",
        ("n", "scale") => "float",
        ("ids" | "ids,sites,glue" | "colours" | "names", _) => "Union[str, Sequence[str]]",
        ("x,y,w,h", _) => "Sequence[float]",
        ("slideN" | "pageN" | "masterN" | "sheet:Name" | "address", _) => "str",
        _ => {
            return Err(format!(
                "flag {flag} has the value {:?}, which has no type in the table of docs/python-sdk-design.md, section 4",
                f.value
            ));
        }
    };
    if f.required {
        return Ok(Param {
            name: name.into(),
            typ: typ.into(),
            flag: flag.into(),
            value: name.into(),
            ..Default::default()
        });
    }
    Ok(Param::optional(name, typ, flag))
}

/// Returns the name of the argument that is short for one of several flags
/// ("page or master"), in words.
pub fn place_words(place: &cli::Place) -> String {
    place.flags.join(" or ")
}

/// Takes the parameter of c's place out of its flags' ones: the flag itself
/// where the argument is short for one, which its name still sets; one of
/// its own where it is short for several, which the program tells apart.
fn place_param(place: &cli::Place, flags: &mut Vec<Param>) -> Result<Param> {
    if let [name] = place.flags {
        let flag = format!("--{name}");
        let at = (flags.iter().position(|p| p.flag == flag))
            .ok_or_else(|| format!("no flag {flag} to be short for"))?;
        return Ok(flags.remove(at));
    }
    let words = place_words(place);
    let name = ident(&words.replace(' ', "-"))?;
    Ok(Param {
        value: name.clone(),
        doc: format!("short for {words}"),
        ..Param::optional(&name, "str", "")
    })
}

/// Reports whether c has the named flag.
pub fn has_flag(c: &cli::Command, name: &str) -> bool {
    c.flags.iter().any(|f| f.name == name)
}

/// Returns the views of c's --format flag that are not JSON. Text is what the
/// result has too, in lines for a shell: no method gives it.
pub fn views(c: &cli::Command, f: &cli::Flag) -> Result<Vec<String>> {
    if !c.json || !f.enum_.iter().any(|v| v == "json") {
        return Err(format!(
            "flag --format has no json view to be the default: {:?}",
            f.enum_
        ));
    }
    Ok(f.enum_
        .iter()
        .filter(|v| !matches!(v.as_str(), "json" | "text"))
        .cloned()
        .collect())
}

/// Returns the ("--flag", value) pair of each parameter.
fn flag_pairs(flags: &[Param]) -> Vec<String> {
    flags
        .iter()
        .map(|f| format!("({}, {})", quote(&f.flag), f.value))
        .collect()
}

/// Returns a command's summary as a sentence.
fn sentence(summary: &str) -> Result<String> {
    let s = summary.split_whitespace().collect::<Vec<_>>().join(" ");
    match s.strip_suffix('.').unwrap_or(&s) {
        "" => Err("the command has no summary".into()),
        s => Ok(title(s) + "."),
    }
}

/// Returns the methods of command c, by the shape its table facts give it.
pub fn methods(format: &str, c: &cli::Command) -> Result<Vec<Method>> {
    let operands = operands(format, c)?;
    if !c.optional.is_empty() && operands.len() > 1 {
        return Err(format!(
            "optional arguments {:?} beside others have no shape",
            c.optional
        ));
    }
    let args = operands
        .iter()
        .map(|(a, optional)| positional(format, a, *optional))
        .collect::<Result<Vec<_>>>()?;
    let (mut flags, mut other_views, mut at) = (Vec::new(), Vec::new(), 0);
    for f in c
        .flags
        .iter()
        .filter(|f| !f.hidden && !matches!(f.name.as_str(), "out" | "dry-run" | "empty"))
    {
        if f.name == "format" {
            (other_views, at) = (views(c, f)?, flags.len());
        } else {
            flags.push(Param {
                doc: f.help.clone(),
                ..flag_param(format, f)?
            });
        }
    }
    let name = ident(&c.name)?;
    let base = Method {
        name: name.clone(),
        args,
        summary: sentence(&c.summary)?,
        help: c.help.clone(),
        ..Default::default()
    };
    let pairs = flag_pairs(&flags);
    let mut base = base;
    if let Some(place) = &c.place {
        if !base.args.is_empty() {
            return Err("a place after other arguments has no shape".into());
        }
        base.args.push(place_param(place, &mut flags)?);
    }
    let base = Method {
        keywords: flags,
        ..base
    };
    if c.no_document {
        return base.create(c);
    }
    if has_flag(c, "dry-run") && c.args.iter().any(|a| a.ends_with("|-")) {
        return base.apply(c);
    }
    if has_flag(c, "out") {
        return Ok(vec![base.sending(
            "",
            "Output",
            "self._file",
            &c.name,
            &pairs,
        )]);
    }
    if !c.json {
        let raw = Method {
            summary: format!("The same as {name}, as undecoded bytes."),
            ..base.clone()
        };
        return Ok(vec![
            base.sending("", "str", "self._text", &c.name, &pairs),
            raw.sending("_bytes", "bytes", "self._bytes", &c.name, &pairs),
        ]);
    }
    let mut out = vec![
        base.clone()
            .sending("", "Result", "self._json", &c.name, &pairs),
    ];
    for view in other_views {
        let mut pairs = pairs.clone();
        pairs.insert(at, format!(r#"("--format", {})"#, quote(&view)));
        let summary = format!("The same as {name}, as {} text.", view.to_uppercase());
        let m = Method {
            summary,
            ..base.clone()
        };
        out.push(m.sending(
            &format!("_{}", ident(&view)?),
            "str",
            "self._text",
            &c.name,
            &pairs,
        ));
    }
    Ok(out)
}

impl Method {
    /// Returns the method under its name and suffix: its body passes the
    /// command, the flag pairs and the arguments to the base class.
    fn sending(
        mut self,
        suffix: &str,
        result: &'static str,
        call: &'static str,
        command: &str,
        pairs: &[String],
    ) -> Method {
        self.name += suffix;
        (self.result, self.call) = (result, call);
        self.passed = vec![quote(command)];
        // An argument that sets a flag is one of the pairs.
        let args: Vec<&Param> = self.args.iter().filter(|a| a.flag.is_empty()).collect();
        if !pairs.is_empty() || !args.is_empty() {
            self.passed.extend(tuple(pairs));
        }
        match &args[..] {
            [] => {}
            [a] if a.def == "None" => self
                .passed
                .push(format!("() if {} is None else ({},)", a.name, a.value)),
            args => self.passed.extend(tuple(
                &args.iter().map(|a| a.value.clone()).collect::<Vec<_>>(),
            )),
        }
        self
    }

    /// Returns apply and apply_dry_run.
    fn apply(mut self, c: &cli::Command) -> Result<Vec<Method>> {
        if c.name != "apply"
            || self.args.len() != 1
            || self.args[0].name != "plan"
            || !has_flag(c, "out")
        {
            return Err("a command with --dry-run and an input argument must be apply <document> <plan.json|-> with -o".into());
        }
        self.passed = vec!["plan".into()];
        self.passed.extend(tuple(&flag_pairs(&self.keywords)));
        self.passed.push("files=files".into());
        self.keywords.push(files_param());
        let dry = self.clone().dry_run("self._dry_run");
        Ok(vec![
            Method {
                call: "self._apply",
                result: r#""Applied[Document]""#,
                ..self
            },
            dry,
        ])
    }

    /// Returns create and create_dry_run.
    fn create(mut self, c: &cli::Command) -> Result<Vec<Method>> {
        if c.name != "create"
            || self.args.len() != 1
            || !has_flag(c, "out")
            || !has_flag(c, "dry-run")
        {
            return Err(
                "a command with no document must be create with one input, -o and --dry-run".into(),
            );
        }
        let input = &self.args[0];
        self.class = true;
        self.passed = vec![if input.def.is_empty() {
            input.value.clone()
        } else {
            format!("None if {} is None else {}", input.name, input.value)
        }];
        self.passed.extend(tuple(&flag_pairs(&self.keywords)));
        self.passed
            .extend(["files=files".into(), "engine=engine".into()]);
        self.keywords.extend([files_param(), engine_param()]);
        let dry = self.clone().dry_run("cls._create_dry_run");
        Ok(vec![
            Method {
                call: "cls._create",
                result: r#""Created[Document]""#,
                ..self
            },
            dry,
        ])
    }

    /// Returns the dry run of the method, which refers to it for the help.
    fn dry_run(self, call: &'static str) -> Method {
        Method {
            summary: format!(
                "Check what {} would do, without making a document.",
                self.name
            ),
            name: format!("{}_dry_run", self.name),
            call,
            result: "EditResult",
            see: self.name.clone(),
            ..self
        }
    }
}

/// The parameter of the shapes that take a plan.
fn files_param() -> Param {
    Param {
        flag: String::new(),
        ..Param::optional("files", "Files", "")
    }
}

/// The parameter of the shapes that make a document.
fn engine_param() -> Param {
    Param {
        flag: String::new(),
        ..Param::optional("engine", "Engine", "")
    }
}

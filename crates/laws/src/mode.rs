//! The change-mode laws: how direct mode relates to track mode.
use crate::*;
use gostd::{Error, Result};

/// TRACK is track mode, as a format's plans name it.
pub const TRACK: &str = "track";
/// DIRECT is direct mode, as a format's plans name it.
pub const DIRECT: &str = "direct";

/// ModeClass is how an operation's direct mode relates to its track mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeClass {
    /// Direct equals track with the revisions the plan authored accepted.
    AcceptAuthored,
    /// The operation replaces or deletes content whole, and in direct mode
    /// the revisions others left in that content go with it: AcceptAuthored,
    /// except that on an input with revisions the two may differ in others'
    /// revisions, and agree once every revision is accepted.
    Whole,
    /// The operation writes no revision; both modes give one result.
    Same,
    /// Track mode refuses the operation.
    OnlyDirect,
    /// Direct mode is its own path; only refusal parity and the rejection
    /// law are checked.
    OwnPath,
}

/// ModeSuite is the change-mode law of one operation (or plan) as a table
/// entry. accept_authored is required for the AcceptAuthored and Whole
/// classes.
pub struct ModeSuite<'a> {
    /// name names the suite in failures.
    pub name: String,
    /// class is how the two modes relate.
    pub class: ModeClass,
    /// apply applies the suite's plan to src in mode, writing dst: (src,
    /// dst, mode).
    pub apply: Box<dyn Fn(&str, &str, &str) -> Result<()> + 'a>,
    /// refused reports whether err is the format's refusal of the plan
    /// (rather than a failure of the engine).
    pub refused: Box<dyn Fn(&Error) -> bool + 'a>,
    /// guarded reports whether a refusal in one mode only is one the
    /// format documents for that mode; None: none.
    #[allow(clippy::type_complexity)]
    pub guarded: Option<Box<dyn Fn(&str, &Error) -> bool + 'a>>,
    /// project returns what the document at path means, as the format's
    /// views show it: two documents that project the same are equal.
    pub project: Box<dyn Fn(&str) -> Result<String> + 'a>,
    /// settle accepts or rejects every revision of src, writing dst: (src,
    /// dst, accept).
    pub settle: Box<dyn Fn(&str, &str, bool) -> Result<()> + 'a>,
    /// accept_authored accepts the revisions the suite's plan authored in
    /// src (and no other), writing dst.
    #[allow(clippy::type_complexity)]
    pub accept_authored: Option<Box<dyn Fn(&str, &str) -> Result<()> + 'a>>,
}

impl ModeSuite<'_> {
    /// check runs the change-mode laws on the document src (a private copy
    /// is used):
    ///
    ///   - refusal parity per mode: track and direct both apply or are both
    ///     refused, except a refusal guarded documents for its mode, and
    ///     OnlyDirect, where track is always refused;
    ///   - AcceptAuthored: direct projects as track with its authored
    ///     revisions accepted;
    ///   - Whole: the same, or, when the input holds revisions, both with
    ///     every revision accepted project the same;
    ///   - Same: track projects as direct;
    ///   - rejection: rejecting every revision of the tracked output
    ///     projects as rejecting every revision of the input (not as the
    ///     input: the input may hold revisions of its own), for every class
    ///     with a tracked form that writes revisions (AcceptAuthored and
    ///     OwnPath).
    pub fn check(&self, src: &str) {
        if let Err(e) = self.run(src) {
            panic!("{}: {src}: {e}", self.name);
        }
    }

    /// run is check, returning the first broken law.
    pub fn run(&self, src: &str) -> std::result::Result<(), String> {
        let (dir, input) = (TempDir::new(), private(src));
        let file = |n: &str| dir.file(&format!("{n}{}", ext(src)));
        let (track, direct) = (file("track"), file("direct"));
        let terr = (self.apply)(&input.path, &track, TRACK).err();
        let derr = (self.apply)(&input.path, &direct, DIRECT).err();
        if let Some(e) = [&terr, &derr]
            .into_iter()
            .flatten()
            .find(|e| !(self.refused)(e))
        {
            return Err(e.to_string());
        }
        if self.class == ModeClass::OnlyDirect {
            return if terr.is_some() {
                Ok(())
            } else {
                Err("track mode applied an operation only direct mode may".into())
            };
        }
        match (&terr, &derr) {
            (None, None) => {}
            (Some(_), Some(_)) => return Ok(()),
            (Some(e), None) => return self.one_mode(TRACK, e),
            (None, Some(e)) => return self.one_mode(DIRECT, e),
        }
        match self.class {
            ModeClass::Same => return self.same("track equals direct", &track, &direct),
            ModeClass::AcceptAuthored | ModeClass::Whole => {
                let accepted = file("accepted");
                let accept = self
                    .accept_authored
                    .as_ref()
                    .expect("the class needs accept_authored");
                accept(&track, &accepted)
                    .map_err(|e| format!("accepting the authored revisions: {e}"))?;
                let law = "direct equals accept(authored) of track";
                let strict = self.same(law, &accepted, &direct);
                if self.class == ModeClass::Whole && strict.is_err() {
                    self.settled_alike([&input.path, &accepted, &direct], file)?;
                } else {
                    strict?;
                }
            }
            _ => {}
        }
        let (rt, ri) = (file("rejected-track"), file("rejected-input"));
        (self.settle)(&track, &rt, false)
            .map_err(|e| format!("rejecting the tracked output: {e}"))?;
        (self.settle)(&input.path, &ri, false).map_err(|e| format!("rejecting the input: {e}"))?;
        self.same("reject-all(track) equals reject-all(input)", &rt, &ri)
    }

    /// settled_alike fails unless the input holds revisions and accepting
    /// every revision of the other two gives documents that project the same.
    fn settled_alike(
        &self,
        [input, accepted, direct]: [&str; 3],
        file: impl Fn(&str) -> String,
    ) -> std::result::Result<(), String> {
        let settled = |name: &str, src: &str| {
            let dst = file(name);
            (self.settle)(src, &dst, true)
                .map(|()| dst)
                .map_err(|e| format!("accepting every revision of {name}: {e}"))
        };
        let plain = settled("settled-input", input)?;
        let law = "direct equals accept(authored) of track";
        if self.same(law, input, &plain).is_ok() {
            return self.same(law, accepted, direct);
        }
        self.same(
            "accept-all(direct) equals accept-all(track)",
            &settled("settled-track", accepted)?,
            &settled("settled-direct", direct)?,
        )
    }

    /// one_mode judges a refusal err in mode alone.
    fn one_mode(&self, mode: &str, err: &Error) -> std::result::Result<(), String> {
        if self.guarded.as_ref().is_some_and(|g| g(mode, err)) {
            Ok(())
        } else {
            Err(format!("refused in {mode} mode only: {err}"))
        }
    }

    /// same fails unless the documents at a and b project the same.
    fn same(&self, law: &str, a: &str, b: &str) -> std::result::Result<(), String> {
        let show = |p: &str| (self.project)(p).map_err(|e| format!("{law}: {e}"));
        let (a, b) = (show(a)?, show(b)?);
        if a == b {
            Ok(())
        } else {
            Err(format!("{law}: {}", first_diff(&a, &b)))
        }
    }
}

/// first_diff describes where two projections first differ.
fn first_diff(a: &str, b: &str) -> String {
    let i = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let near = |s: &str| {
        String::from_utf8_lossy(&s.as_bytes()[i.saturating_sub(60)..s.len().min(i + 60)])
            .into_owned()
    };
    format!("differ at {i}: {:?} vs {:?}", near(a), near(b))
}

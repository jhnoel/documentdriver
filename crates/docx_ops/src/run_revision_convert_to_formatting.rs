use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

/// ConvertRevisionsToFormatting is revision.convert_to_formatting (docxdriver's convert_revisions_to_formatting).
#[derive(Clone, Default, godrive::Plan)]
pub struct ConvertRevisionsToFormatting {
    #[tag(
        json = "at",
        doc = "One revision (`revision:7`), or the paragraph, or list of them, whose revisions are converted. Not with `all`.",
        default_ = "null"
    )]
    pub at: Option<RevisionScope>,
    #[tag(
        json = "all,omitzero",
        doc = "Every revision: those of the body, of the headers and footers the sections use, and of footnotes and endnotes.",
        default_ = "false"
    )]
    pub all: bool,
    #[tag(
        json = "author",
        doc = "Only this author's revisions (with all or paragraphs).",
        default_ = "null"
    )]
    pub author: Option<RevisionAuthor>,
}

impl Spec for ConvertRevisionsToFormatting {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opRevisionConvertToFormatting is revision.convert_to_formatting's entry in the operation table.
pub(crate) fn op_revision_convert_to_formatting() -> OpDef {
    OpDef {
        name: "revision.convert_to_formatting".into(),
        new: Some(Rc::new(
            || Box::new(ConvertRevisionsToFormatting::default()),
        )),
        rules: convert_rules(),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl ConvertRevisionsToFormatting {
    /// Run settles the selected revisions into amendment formatting
    /// (revisions.rs convert_to_formatting): insertions underlined, deletions
    /// struck through and live again, paragraph marks and rows kept unmarked,
    /// property changes accepted (revise.Convert). A revision address converts
    /// the one revision it names (revisionAt, as revision.accept and
    /// revision.reject resolve it: the revision read lists under that number,
    /// "N" or "N~k", in the body, a header or footer, or a footnote or
    /// endnote read shows; none is not_found, only in notes read does not
    /// show operation_failed; docxdriver
    /// converts every revision with the id and writes the file when there is
    /// none). With all (or an author alone), the other stories all covers
    /// are converted too, as revision.accept and revision.reject settle them
    /// (revisionStoryParts: the headers and footers the sections use, the
    /// footnotes and endnotes; docxdriver 0.5.2 leaves the notes). It writes
    /// no revision, so both change modes run it alike.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (main, x) = env.main()?;
        if let Some(at) = self.at.as_ref().filter(|at| !at.id.is_empty()) {
            let (part, px, rev) = env.revision_at(&env.read_model(), &main, &x, &at.id)?;
            let opt = docx_revise::ConvertOptions {
                select: Some(Rc::new(move |n| n == rev)),
                ..Default::default()
            };
            return convert_part(env, &part, &px, &opt);
        }
        let mut opt = docx_revise::ConvertOptions::default();
        if let Some(author) = &self.author {
            opt.select = docx_revise::selection(None, Some(&author.0));
        }
        if let Some(at) = &self.at {
            let set = opt.paragraphs.insert(HashMap::new());
            for a in &at.paragraphs {
                let (p, _) = env.paragraph(a)?;
                set.insert(p, true);
            }
        }
        convert_part(env, &main, &x, &opt)?;
        if opt.paragraphs.is_some() {
            return Ok(());
        }
        for part in env.revision_story_parts(&env.read_model(), &x)? {
            let Some(px) = env.part(&part) else {
                continue;
            };
            // The part is opened as a region only when it has something
            // to convert, so that an untouched part stays undeclared.
            if !docx_revise::scope(&px)
                .is_some_and(|scope| has_revision(scope, opt.select.as_deref()))
            {
                continue;
            }
            convert_part(env, &part, &px, &opt)?;
        }
        Ok(())
    }
}

/// convert_part converts the revisions opt picks in the story of part,
/// whose tree is x.
fn convert_part(
    env: &Env,
    part: &str,
    x: &docx_model::XML,
    opt: &docx_revise::ConvertOptions,
) -> std::result::Result<(), gostd::Error> {
    let Some(scope) = docx_revise::scope(x) else {
        return Ok(());
    };
    docx_revise::convert(&env.story(part, scope), scope, opt)?;
    Ok(())
}

/// hasRevision reports whether scope holds a revision element sel picks.
pub(crate) fn has_revision(scope: Node, sel: Option<&dyn Fn(Node) -> bool>) -> bool {
    !docx_model::descendants(scope, &mut |n| {
        docx_model::is_element(n)
            && docx_model::is_w(n, n.local())
            && REVISION_LOCAL.contains_key(n.local())
            && sel.is_none_or(|sel| sel(n))
    })
    .is_empty()
}

pub(crate) static REVISION_LOCAL: LazyLock<std::collections::BTreeMap<&'static str, bool>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("cellDel", true),
            ("cellIns", true),
            ("cellMerge", true),
            ("del", true),
            ("ins", true),
            ("moveFrom", true),
            ("moveTo", true),
            ("numberingChange", true),
            ("pPrChange", true),
            ("rPrChange", true),
            ("sectPrChange", true),
            ("tblGridChange", true),
            ("tblPrChange", true),
            ("tblPrExChange", true),
            ("tcPrChange", true),
            ("trPrChange", true),
        ])
    });

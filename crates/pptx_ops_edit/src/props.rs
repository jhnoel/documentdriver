use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// extLst is the DrawingML extension list the pptx extension helpers use.
pub(crate) fn ext_lst() -> ooxml_edit::Name {
    a("extLst")
}

impl Handle {
    /// AppendExt adds an extension to the element at parent in every branch:
    /// its a:extLst (made through Ensure, where the schema puts it) gains, at
    /// the end, an a:ext with the given uri holding the nodes parsed from
    /// frag (core.Handle.AppendExt). frag's prefixes resolve through ns,
    /// mapped to the namespace family member in scope, or through
    /// declarations in frag itself, which is how PowerPoint writes extension
    /// content (asvg:svgBlip declares asvg). It fails, changing nothing,
    /// unless every branch has the parent and none has an extension with that
    /// uri already, and the fragment parses as elements only.
    pub fn append_ext(
        &self,
        parent: &ooxml_edit::Path,
        uri: &str,
        frag: &[u8],
        ns: &BTreeMap<String, String>,
    ) -> std::result::Result<(), gostd::Error> {
        self.handle.append_ext(parent, &ext_lst(), uri, frag, ns)
    }

    /// ExtChild returns, for reading, the child named (space, local) of the
    /// a:ext with the given uri in the a:extLst of the element at p in branch
    /// i, or nil.
    pub fn ext_child(
        &self,
        i: i64,
        p: &ooxml_edit::Path,
        uri: &str,
        space: &str,
        local: &str,
    ) -> Option<Node> {
        self.handle.ext_child(i, p, &ext_lst(), uri, space, local)
    }

    /// SetExtRelAttr sets the relationship-id attribute local of the child
    /// (space, local name child) of the extension uri under the element at p,
    /// in every branch. It fails, changing nothing, unless every branch has
    /// that child.
    pub fn set_ext_rel_attr(
        &self,
        p: &ooxml_edit::Path,
        uri: &str,
        space: &str,
        child: &str,
        local: &str,
        value: &str,
    ) -> std::result::Result<(), gostd::Error> {
        self.handle
            .set_ext_rel_attr(p, &ext_lst(), uri, space, child, local, value)
    }

    /// RemoveExt removes the a:ext with the given uri from the a:extLst of the
    /// element at p in every branch, and the a:extLst when nothing is left in
    /// it. It changes nothing when no branch has the extension, and fails,
    /// changing nothing, when only some do.
    pub fn remove_ext(
        &self,
        p: &ooxml_edit::Path,
        uri: &str,
    ) -> std::result::Result<(), gostd::Error> {
        self.handle.remove_ext(p, &ext_lst(), uri)
    }

    /// SetGuide sets the fmla attribute of the child of the element at p whose
    /// name attribute is name, in every branch. Setting the formula a guide
    /// already has changes nothing. It fails, changing nothing, unless every
    /// branch has the guide.
    pub fn set_guide(
        &self,
        p: &ooxml_edit::Path,
        name: &str,
        fmla: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let mut named = |c: Node| c.attr("name").unwrap_or_default() == name;
        self.set_child_attr(
            p,
            &mut named,
            &format!("guide {}", gostd::fmt::q(name)),
            "fmla",
            fmla,
        )
    }

    /// CNvPr returns branch i's cNvPr for reading, nil if it has none.
    pub fn c_nv_pr(&self, i: i64) -> Option<Node> {
        c_nv_pr(self.elem(i))
    }
}

/// CNvPrOf returns object element e's own cNvPr (in its nv*Pr), nil when
/// it has none: the element CNvPr reads, for a tree no handle holds (an
/// object's input form, from Original).
pub fn c_nv_pr_of(e: Node) -> Option<Node> {
    c_nv_pr(e)
}

impl Handle {
    /// SetCNvPrAttr sets an attribute of the cNvPr in every branch.
    pub fn set_c_nv_pr_attr(
        &self,
        name: &str,
        value: &str,
    ) -> std::result::Result<(), gostd::Error> {
        self.set_attr_at(&mut c_nv_pr, "cNvPr", name, value)
    }

    /// RemoveCNvPrAttr removes an attribute of the cNvPr in every branch (a
    /// branch without it is left as it is).
    pub fn remove_c_nv_pr_attr(&self, name: &str) -> std::result::Result<(), gostd::Error> {
        self.remove_attr_at(&mut c_nv_pr, "cNvPr", name)
    }

    /// ResolveGlue resolves a glue id on the handle's slide (see
    /// Workspace.ResolveGlue).
    pub fn resolve_glue(&self, raw: &str) -> std::result::Result<Ref, gostd::Error> {
        self.w.resolve_glue(&self.ref_.part, raw)
    }
}

impl Workspace {
    /// GlueID returns the id glue to ref must write. It fails when ref's id is
    /// shared by several objects on the slide: such glue is ambiguous, so it
    /// is never written.
    pub fn glue_id(&self, ref_: &Ref) -> std::result::Result<String, gostd::Error> {
        self.resolve_glue(&ref_.part, &ref_.id)
            .map_err(|err| gostd::errorf!(wrap err; "cannot glue to {ref_}: {err}"))?;
        Ok(ref_.id.clone())
    }
}

impl Handle {
    /// Groups returns the groups enclosing branch i, innermost first, for
    /// reading.
    pub fn groups(&self, i: i64) -> Vec<Node> {
        let mut out = Vec::new();
        let mut next = self.elem(i).parent();
        while let Some(p) = next {
            if pptx_derive::is(p, pptx_derive::PML, "spTree") {
                break;
            }
            if is_group(p) {
                out.push(p);
            }
            next = p.parent();
        }
        out
    }

    /// ColorCtx returns the colour context of the handle's slide, as the read
    /// model builds it (derive.SlideColorCtx).
    pub fn color_ctx(&self) -> std::result::Result<pptx_derive::ColorCtx, gostd::Error> {
        self.w.color_ctx(&self.ref_.part)
    }
}

impl Workspace {
    /// ColorCtx returns the colour context of a slide part: its colour map
    /// after overrides, and its theme's colour and format schemes.
    pub fn color_ctx(
        &self,
        part: &str,
    ) -> std::result::Result<pptx_derive::ColorCtx, gostd::Error> {
        let Some(sld) = self.tree(part)?.root() else {
            gostd::bail!("{part} has no root element");
        };
        let (mut lay, mut mst, mut theme) = (None, None, None);
        let (lay_name, lay_doc) = self.related(part, ooxml_ctypes::REL_SLIDE_LAYOUT)?;
        if let Some(lay_doc) = lay_doc {
            lay = lay_doc.root();
            let (m_name, m_doc) = self.related(&lay_name, ooxml_ctypes::REL_SLIDE_MASTER)?;
            if let Some(m_doc) = m_doc {
                mst = m_doc.root();
                let (_, t_doc) = self.related(&m_name, ooxml_ctypes::REL_THEME)?;
                theme = t_doc.and_then(|d| d.root());
            }
        }
        Ok(pptx_derive::slide_color_ctx(sld, lay, mst, theme))
    }
}

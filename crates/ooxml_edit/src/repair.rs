use crate::*;
use gostd::strconv::quote;
use gostd::strings::fields;
use gostd::{Result, errorf};
use ooxml_tree::{Kind, Node};
use std::borrow::Cow;

/// MC is the markup-compatibility namespace (ECMA-376 Part 3) of
/// mc:Ignorable and mc:AlternateContent, shared by every vocabulary.
pub const MC: NS = NS {
    uris: &[MC_URI],
    prefix: "mc",
    table: "",
};

/// The URI of MC.
const MC_URI: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

impl Workspace {
    /// EnsureRootNamespace makes sure the root element of part declares
    /// xmlns:prefix="uri" and, when ignorable, lists prefix in mc:Ignorable
    /// (appended at the end; the attribute, and the mc declaration, made when
    /// absent), so that attributes in that namespace written anywhere in the
    /// part resolve. A root in that namespace itself is never marked
    /// ignorable: Word reads a part whose own vocabulary is ignorable as
    /// having no content it understands. It declares exactly these changes in
    /// the write set (plan.WriteSet.DeclareRootNamespace) and changes nothing
    /// when all are present. It fails, changing nothing, when the root binds
    /// prefix to another namespace. What it adds is recorded, and taken back
    /// by DropUnusedRootNamespaces once nothing in the part uses it.
    pub fn ensure_root_namespace(
        &self,
        part: &str,
        prefix: &str,
        uri: &str,
        ignorable: bool,
    ) -> Result<()> {
        let Some(root) = self.tree(part)?.root() else {
            return Err(errorf!("edit: {part} has no root element"));
        };
        let decl = format!("xmlns:{prefix}");
        if let Some(got) = root.attr(&decl)
            && got != uri
        {
            return Err(errorf!(
                "edit: {part}: the root binds {prefix} to {}, not {}",
                quote(&got),
                quote(uri)
            ));
        }
        let ignorable = ignorable && root.space() != uri;
        // The prefix a new mc:Ignorable list takes, the list's qualified
        // name, and its value.
        let mut mc_prefix = None;
        let mut list_name = Cow::Borrowed("");
        let mut list = Cow::Borrowed("");
        if ignorable {
            let have = root
                .attrs_seq()
                .find(|(name, _)| match name.split_once(':') {
                    Some((p, "Ignorable")) if p != "xmlns" => root.lookup_prefix(p) == Some(MC_URI),
                    _ => false,
                });
            if let Some((name, value)) = have {
                (list_name, list) = (name.into(), value);
            } else {
                let p = match root.lookup_namespace(MC_URI) {
                    Some(p) if !p.is_empty() => p,
                    _ => match root.lookup_prefix(MC.prefix) {
                        Some(got) if got != MC_URI => {
                            return Err(errorf!(
                                "edit: {part}: the root binds mc to {}",
                                quote(got)
                            ));
                        }
                        _ => MC.prefix,
                    },
                };
                mc_prefix = Some(p);
                list_name = format!("{p}:Ignorable").into();
            }
        }
        self.ws.declare_root_namespace(part, prefix, uri, ignorable);
        if root.attr(&decl).is_none() {
            root.set_attr(&decl, uri)?;
            self.root_record_for(part, root).note_decl(prefix);
        }
        let mut toks = fields(&list);
        if !ignorable || toks.contains(&prefix) {
            return Ok(());
        }
        if let Some(p) = mc_prefix
            && root.lookup_prefix(p).is_none()
        {
            self.ws.declare_root_namespace(part, p, MC_URI, false);
            root.set_attr(&format!("xmlns:{p}"), MC_URI)?;
            let rec = self.root_record_for(part, root);
            rec.note_decl(p);
            *rec.mc.borrow_mut() = p.to_string();
        }
        toks.push(prefix);
        root.set_attr(&list_name, &toks.join(" "))?;
        self.root_record_for(part, root)
            .note_token(&list_name, prefix);
        Ok(())
    }

    /// Repair sets attribute qname of element n in part to value, declaring
    /// it as a repair (plan.WriteSet.DeclareRepair): n may be inside a unit no
    /// operation targeted. It is for identity attributes a format restores on
    /// every save (a missing, malformed or duplicate w14:paraId); the prefix
    /// of qname must be in scope at n (declare it on the root first with
    /// EnsureRootNamespace).
    pub fn repair(
        &self,
        part: &str,
        n: impl Into<Option<Node>>,
        qname: &str,
        value: &str,
    ) -> Result<()> {
        let Some(n) = n.into().filter(|n| n.kind() == Kind::ElementNode) else {
            return Err(errorf!("edit: repair of {qname}: not an element"));
        };
        self.ws.declare_repair(part, n, qname);
        n.set_attr(qname, value)
    }
}

gostd::sentinel! {
    /// ErrNotCreated is returned by SetCreatedAttr for an element the plan did
    /// not create.
    pub fn err_not_created = "edit: element was not created by this plan"
}

impl Workspace {
    /// SetCreatedAttr sets attribute qname of element n to value, for ids
    /// assigned after an element was created (a fresh w:id on a cloned
    /// revision, a w14:paraId on a copied paragraph). n must be one this
    /// workspace created (Created), which places it inside a declared target
    /// or container; it fails with ErrNotCreated otherwise.
    pub fn set_created_attr(
        &self,
        n: impl Into<Option<Node>>,
        qname: &str,
        value: &str,
    ) -> Result<()> {
        match n.into() {
            Some(n) if self.created(n) => n.set_attr(qname, value),
            _ => Err(err_not_created()),
        }
    }
}

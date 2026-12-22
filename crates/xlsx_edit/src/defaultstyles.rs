use crate::*;
use gostd::{Result, path};

/// DefaultStyles returns the minimal styles part in namespace ns: the
/// one xlsx create's blank workbook carries (internal/xlsx/create
/// Template, experiment E8's e8-blank.xlsx; provenance in
/// internal/xlsx/experiments_test.go). One font (Calibri 11), the two
/// fills every styles part needs (none, gray125), one empty border, one
/// cell style xf, one cellXfs entry (0: General, font 0, fill 0, border
/// 0) and the Normal cell style. Its cellXfs entry 0 is the format a
/// workbook without a styles part gives every cell, so adding the part
/// changes how no existing cell looks.
pub fn default_styles(ns: &str) -> String {
    [
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"",
        ns,
        concat!(
            r#"">"#,
            r#"<fonts count="1"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>"#,
            r#"<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>"#,
            r#"<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>"#,
            r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#,
            r#"<cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>"#,
            r#"<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>"#,
            r#"<dxfs count="0"/><tableStyles count="0" defaultTableStyle="TableStyleMedium2" defaultPivotStyle="PivotStyleLight16"/></styleSheet>"#,
        ),
    ]
    .concat()
}

impl Workspace {
    /// addStylesPart adds DefaultStyles in namespace ns beside the workbook
    /// part (styles.xml, or stylesN.xml with the first free N when a part of
    /// that name exists without being the workbook's styles), its content
    /// type override and a workbook relationship, all declared in the write
    /// set, and returns the part's name. Styles.apply calls it when a plan
    /// first needs a style the workbook without a styles part does not have.
    pub(crate) fn add_styles_part(&self, ns: &str) -> Result<String> {
        let dir = path::dir(&self.wb);
        let mut base = "styles.xml".to_string();
        let mut n = 2;
        while self.pkg.has(&path::join(&[&dir, &base])) {
            base = format!("styles{n}.xml");
            n += 1;
        }
        let name = path::join(&[&dir, &base]);
        self.add_part(
            &name,
            default_styles(ns).as_bytes(),
            ooxml_ctypes::CT_SPREADSHEETML_STYLES,
        )?;
        let rels = self.pkg.rels(&self.wb)?;
        self.core.declare_part(&rels.name());
        rels.add(ooxml_ctypes::REL_STYLES, &base, false)?;
        Ok(name)
    }
}

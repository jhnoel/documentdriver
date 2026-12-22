/// futureFunctions are the functions newer than the 2007 file format that
/// a workbook stores with a prefix: _xlfn., or _xlfn._xlws. for the
/// worksheet-only FILTER, SORT and PY. The source is the table of
/// [MS-XLSX] 2.2.3 "Functions" (learn.microsoft.com, revision dated
/// 2024-04-16), checked entry by entry on 2026-11-14: every prefixed name
/// there is here with its prefix. The four names that table lists without
/// a prefix (ECMA.CEILING, ISO.CEILING, NETWORKDAYS.INTL, WORKDAY.INTL) are
/// not here, so they are written as given, as Excel-written corpus files
/// store them. Kept beyond that table: ANCHORARRAY and SINGLE (the stored
/// forms of # and @, MS-XLSX 2.2.2 and the corpus), XMATCH (corpus), and
/// ARRAYTOTEXT, VALUETOTEXT, IMAGE, STOCKHISTORY and ENCODEURL, newer than
/// the table's revision and not yet confirmed by a file Excel wrote.
/// LookupFunction consults the corpus table first and this list second.
/// A function without its prefix gives #NAME? (E6). Names on neither list
/// are written as given (approver ruling, 2026-11-14).
pub(crate) static FUTURE_FUNCTIONS: &[(&str, &str)] = &[
    ("ACOT", "_xlfn."),
    ("ACOTH", "_xlfn."),
    ("AGGREGATE", "_xlfn."),
    ("ANCHORARRAY", "_xlfn."),
    ("ARABIC", "_xlfn."),
    ("ARRAYTOTEXT", "_xlfn."),
    ("BASE", "_xlfn."),
    ("BETA.DIST", "_xlfn."),
    ("BETA.INV", "_xlfn."),
    ("BINOM.DIST", "_xlfn."),
    ("BINOM.DIST.RANGE", "_xlfn."),
    ("BINOM.INV", "_xlfn."),
    ("BITAND", "_xlfn."),
    ("BITLSHIFT", "_xlfn."),
    ("BITOR", "_xlfn."),
    ("BITRSHIFT", "_xlfn."),
    ("BITXOR", "_xlfn."),
    ("BYCOL", "_xlfn."),
    ("BYROW", "_xlfn."),
    ("CEILING.MATH", "_xlfn."),
    ("CEILING.PRECISE", "_xlfn."),
    ("CHISQ.DIST", "_xlfn."),
    ("CHISQ.DIST.RT", "_xlfn."),
    ("CHISQ.INV", "_xlfn."),
    ("CHISQ.INV.RT", "_xlfn."),
    ("CHISQ.TEST", "_xlfn."),
    ("CHOOSECOLS", "_xlfn."),
    ("CHOOSEROWS", "_xlfn."),
    ("COMBINA", "_xlfn."),
    ("CONCAT", "_xlfn."),
    ("CONFIDENCE.NORM", "_xlfn."),
    ("CONFIDENCE.T", "_xlfn."),
    ("COT", "_xlfn."),
    ("COTH", "_xlfn."),
    ("COVARIANCE.P", "_xlfn."),
    ("COVARIANCE.S", "_xlfn."),
    ("CSC", "_xlfn."),
    ("CSCH", "_xlfn."),
    ("DAYS", "_xlfn."),
    ("DECIMAL", "_xlfn."),
    ("DROP", "_xlfn."),
    ("ENCODEURL", "_xlfn."),
    ("ERF.PRECISE", "_xlfn."),
    ("ERFC.PRECISE", "_xlfn."),
    ("EXPAND", "_xlfn."),
    ("EXPON.DIST", "_xlfn."),
    ("F.DIST", "_xlfn."),
    ("F.DIST.RT", "_xlfn."),
    ("F.INV", "_xlfn."),
    ("F.INV.RT", "_xlfn."),
    ("F.TEST", "_xlfn."),
    ("FIELDVALUE", "_xlfn."),
    ("FILTERXML", "_xlfn."),
    ("FLOOR.MATH", "_xlfn."),
    ("FLOOR.PRECISE", "_xlfn."),
    ("FORECAST.ETS", "_xlfn."),
    ("FORECAST.ETS.CONFINT", "_xlfn."),
    ("FORECAST.ETS.SEASONALITY", "_xlfn."),
    ("FORECAST.ETS.STAT", "_xlfn."),
    ("FORECAST.LINEAR", "_xlfn."),
    ("FORMULATEXT", "_xlfn."),
    ("GAMMA", "_xlfn."),
    ("GAMMA.DIST", "_xlfn."),
    ("GAMMA.INV", "_xlfn."),
    ("GAMMALN.PRECISE", "_xlfn."),
    ("GAUSS", "_xlfn."),
    ("HSTACK", "_xlfn."),
    ("HYPGEOM.DIST", "_xlfn."),
    ("IFNA", "_xlfn."),
    ("IFS", "_xlfn."),
    ("IMAGE", "_xlfn."),
    ("IMCOSH", "_xlfn."),
    ("IMCOT", "_xlfn."),
    ("IMCSC", "_xlfn."),
    ("IMCSCH", "_xlfn."),
    ("IMSEC", "_xlfn."),
    ("IMSECH", "_xlfn."),
    ("IMSINH", "_xlfn."),
    ("IMTAN", "_xlfn."),
    ("ISFORMULA", "_xlfn."),
    ("ISOMITTED", "_xlfn."),
    ("ISOWEEKNUM", "_xlfn."),
    ("LAMBDA", "_xlfn."),
    ("LET", "_xlfn."),
    ("LOGNORM.DIST", "_xlfn."),
    ("LOGNORM.INV", "_xlfn."),
    ("MAKEARRAY", "_xlfn."),
    ("MAP", "_xlfn."),
    ("MAXIFS", "_xlfn."),
    ("MINIFS", "_xlfn."),
    ("MODE.MULT", "_xlfn."),
    ("MODE.SNGL", "_xlfn."),
    ("MUNIT", "_xlfn."),
    ("NEGBINOM.DIST", "_xlfn."),
    ("NORM.DIST", "_xlfn."),
    ("NORM.INV", "_xlfn."),
    ("NORM.S.DIST", "_xlfn."),
    ("NORM.S.INV", "_xlfn."),
    ("NUMBERVALUE", "_xlfn."),
    ("PDURATION", "_xlfn."),
    ("PERCENTILE.EXC", "_xlfn."),
    ("PERCENTILE.INC", "_xlfn."),
    ("PERCENTRANK.EXC", "_xlfn."),
    ("PERCENTRANK.INC", "_xlfn."),
    ("PERMUTATIONA", "_xlfn."),
    ("PHI", "_xlfn."),
    ("POISSON.DIST", "_xlfn."),
    ("QUARTILE.EXC", "_xlfn."),
    ("QUARTILE.INC", "_xlfn."),
    ("QUERYSTRING", "_xlfn."),
    ("RANDARRAY", "_xlfn."),
    ("RANK.AVG", "_xlfn."),
    ("RANK.EQ", "_xlfn."),
    ("REDUCE", "_xlfn."),
    ("RRI", "_xlfn."),
    ("SCAN", "_xlfn."),
    ("SEC", "_xlfn."),
    ("SECH", "_xlfn."),
    ("SEQUENCE", "_xlfn."),
    ("SHEET", "_xlfn."),
    ("SHEETS", "_xlfn."),
    ("SINGLE", "_xlfn."),
    ("SKEW.P", "_xlfn."),
    ("SORTBY", "_xlfn."),
    ("STDEV.P", "_xlfn."),
    ("STDEV.S", "_xlfn."),
    ("STOCKHISTORY", "_xlfn."),
    ("SWITCH", "_xlfn."),
    ("T.DIST", "_xlfn."),
    ("T.DIST.2T", "_xlfn."),
    ("T.DIST.RT", "_xlfn."),
    ("T.INV", "_xlfn."),
    ("T.INV.2T", "_xlfn."),
    ("T.TEST", "_xlfn."),
    ("TAKE", "_xlfn."),
    ("TEXTAFTER", "_xlfn."),
    ("TEXTBEFORE", "_xlfn."),
    ("TEXTJOIN", "_xlfn."),
    ("TEXTSPLIT", "_xlfn."),
    ("TOCOL", "_xlfn."),
    ("TOROW", "_xlfn."),
    ("UNICHAR", "_xlfn."),
    ("UNICODE", "_xlfn."),
    ("UNIQUE", "_xlfn."),
    ("VALUETOTEXT", "_xlfn."),
    ("VAR.P", "_xlfn."),
    ("VAR.S", "_xlfn."),
    ("VSTACK", "_xlfn."),
    ("WEBSERVICE", "_xlfn."),
    ("WEIBULL.DIST", "_xlfn."),
    ("WRAPCOLS", "_xlfn."),
    ("WRAPROWS", "_xlfn."),
    ("XLOOKUP", "_xlfn."),
    ("XMATCH", "_xlfn."),
    ("XOR", "_xlfn."),
    ("Z.TEST", "_xlfn."),
    ("FILTER", "_xlfn._xlws."),
    ("SORT", "_xlfn._xlws."),
    ("PQSOURCE", "_xlfn."),
    ("PYTHON_STR", "_xlfn."),
    ("PYTHON_TYPE", "_xlfn."),
    ("PYTHON_TYPENAME", "_xlfn."),
    ("PY", "_xlfn._xlws."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    /// Where the corpus table and Microsoft's list both name a function, they
    /// agree on its prefix.
    #[test]
    fn future_functions_agree_with_corpus() {
        for (i, (name, prefix)) in FUTURE_FUNCTIONS.iter().enumerate() {
            assert!(
                FUTURE_FUNCTIONS[..i].iter().all(|f| f.0 != *name),
                "{name} listed twice"
            );
            if let Some(c) = FUNCTION_TABLE.iter().find(|c| c.name == *name) {
                assert_eq!(c.prefix, *prefix, "{name}");
            }
        }
        assert_eq!(lookup_function("xlookup").unwrap().prefix, PREFIX_FUTURE);
        assert!(FUNCTION_TABLE.is_sorted_by_key(|f| f.name));
    }

    /// Excel's array-returning functions spill even when the corpus never
    /// showed them spilling, prefixed or not.
    #[test]
    fn dynamic_arrays_by_name() {
        for n in [
            "FILTER",
            "_xlfn._xlws.SORT",
            "_xlfn.UNIQUE",
            "VSTACK",
            "TRANSPOSE",
            "SEQUENCE",
        ] {
            assert!(is_dynamic_array(n), "{n}");
        }
        for n in ["SUM", "VLOOKUP", "IF", "XLOOKUP", "NOSUCH"] {
            assert!(!is_dynamic_array(n), "{n}");
        }
    }
}

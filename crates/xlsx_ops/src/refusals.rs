/// Refusal is one thing an operation refuses because of what the workbook
/// holds, as `help <op>` lists it: the error's code, the field its path
/// names ("" for the operation), what is refused, and what the error's detail holds ("" when the
/// message says it all). It is built as a refusal of operation_failed at
/// at; the methods change that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub path: &'static str,
    pub text: &'static str,
    pub detail: &'static str,
}

/// A refusal of text: operation_failed at at.
pub const fn no(text: &'static str) -> Refusal {
    Refusal {
        code: cli::CODE_OPERATION_FAILED,
        path: "at",
        text,
        detail: "",
    }
}

impl Refusal {
    /// The refusal with another code.
    pub(crate) const fn code(self, code: &'static str) -> Refusal {
        Refusal { code, ..self }
    }

    /// The refusal at another field.
    pub(crate) const fn at(self, path: &'static str) -> Refusal {
        Refusal { path, ..self }
    }

    /// The refusal with what its detail holds.
    pub(crate) const fn detail(self, detail: &'static str) -> Refusal {
        Refusal { detail, ..self }
    }

    /// The refusal as unreadable_target: a defect of the workbook.
    pub(crate) const fn unreadable(self) -> Refusal {
        self.code(cli::CODE_UNREADABLE_TARGET)
    }

    /// The refusal as one line of help: the text, then the code and the path
    /// where they are not operation_failed at at, then the detail.
    pub fn help(&self) -> String {
        let mut said = Vec::new();
        if self.code != cli::CODE_OPERATION_FAILED {
            said.push(self.code.to_string());
        }
        if !matches!(self.path, "at" | "") {
            said.push(format!("at {}", self.path));
        }
        let mut line = self.text.to_string();
        if !said.is_empty() {
            line += &format!(" ({})", said.join(" "));
        }
        if !self.detail.is_empty() {
            line += &format!("; detail: {}", self.detail);
        }
        line
    }
}

/// What a write of cell values refuses, wherever the values come from.
pub(crate) const IN_ARRAY: Refusal = no(
    "a cell inside an array formula, a dynamic-array spill or a data table, its first cell included",
)
.detail("an array formula at B2:B5");
pub(crate) const IN_HEADER: Refusal =
    no("a cell in a table's header row").detail("the header of table Sales");
pub(crate) const SHARED_FORMULA: Refusal =
    no("a cell whose formula other cells share, when their own cannot be written out");
pub(crate) const NO_STYLES: Refusal =
    no("a date or time in a workbook whose styles cannot be read, or a Strict one without styles")
        .unreadable();
pub(crate) const CONTENT_TYPES: Refusal =
    no("a new part, when the package's content types cannot be read").unreadable();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(no("a cut").help(), "a cut");
        assert_eq!(
            no("a name").at("name").detail("table Sales").help(),
            "a name (at name); detail: table Sales"
        );
        assert_eq!(
            no("a part").unreadable().help(),
            "a part (unreadable_target)"
        );
        let missing = no("no such place").code(cli::CODE_NOT_FOUND).at("location");
        assert_eq!(missing.help(), "no such place (not_found at location)");
    }
}

/// Declares plan types that hold a value of an OOXML enumeration as OOXML
/// spells it. A plan gives the snake_case form or the token itself, and the
/// canonical plan and help show the snake_case form.
macro_rules! tokens {
    ($($(#[$doc:meta])* $name:ident = $values:expr;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
        pub struct $name(pub String);

        impl $name {
            /// The values a plan takes, as OOXML spells them.
            pub const VALUES: &[&str] = &$values;

            /// Reads either form.
            pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
                if let Some(token) = d.token(v, path, Self::VALUES) {
                    self.0 = token.to_string();
                }
            }

            /// Writes the snake_case form.
            pub fn encode_plan(&self) -> cli::Encoded {
                cli::Encoded::String(cli::snake(&self.0))
            }
        }
    )*};
}

tokens! {
    /// How a border is drawn.
    BorderStyle = [
        "nil", "none", "single", "double", "dotted", "dashed", "dotDash", "dotDotDash", "triple",
        "wave", "doubleWave",
    ];

    /// A palette entry of Word's text highlight, or none, which turns it off.
    HighlightColor = [
        "black", "blue", "cyan", "green", "magenta", "red", "yellow", "white", "darkBlue",
        "darkCyan", "darkGreen", "darkMagenta", "darkRed", "darkYellow", "darkGray", "lightGray",
        "none",
    ];

    /// What a row's height means.
    HeightRule = ["auto", "atLeast", "exact"];

    /// A list level's numbering, or bullets.
    ListFormat = ["bullet", "decimal", "lowerLetter", "upperLetter", "lowerRoman", "upperRoman"];

    /// How page numbers are written.
    PageNumberFormat = ["decimal", "upperRoman", "lowerRoman", "upperLetter", "lowerLetter"];

    /// Where a section starts.
    SectionBreak = ["nextPage", "continuous", "oddPage", "evenPage", "nextColumn"];
}

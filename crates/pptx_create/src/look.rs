use gostd::{Result, strings};

/// Size is the slide size of a new deck.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Size {
    /// 16:9, 960 x 540 pt.
    #[default]
    Wide,
    /// 4:3, 720 x 540 pt.
    Standard,
}

impl Size {
    /// NAMES are the sizes as `--size` takes them, the default first.
    pub const NAMES: [&'static str; 2] = ["16:9", "4:3"];

    /// parse returns the size named name; "" is the default.
    pub fn parse(name: &str) -> Option<Size> {
        match name {
            "" | "16:9" => Some(Size::Wide),
            "4:3" => Some(Size::Standard),
            _ => None,
        }
    }

    /// width returns the slide's width in points.
    pub fn width(self) -> i64 {
        match self {
            Size::Wide => 960,
            Size::Standard => 720,
        }
    }
}

/// Look is what a caller may choose about the template: the slide size,
/// the accent colours and the fonts of the theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub size: Size,
    /// accents are the theme's accent1 to accent6, each RRGGBB.
    pub accents: [String; 6],
    /// heading is the font of titles, body the font of all other text.
    pub heading: String,
    pub body: String,
}

/// ACCENTS are the default accent colours. White text on each has a
/// contrast of at least 4.5 (template_test holds them to it), and
/// neighbours differ in hue, so that a chart made of shapes can take them
/// in order.
pub const ACCENTS: [&str; 6] = ["2360C4", "B9560B", "0B7F75", "7446B8", "BE2F55", "56657A"];

/// FONT is the default font of titles and text: every Office installation
/// since 2007 has it, and other programs have a font of the same metrics
/// (Carlito).
pub const FONT: &str = "Calibri";

impl Default for Look {
    /// default is the look of a deck created without options.
    fn default() -> Look {
        Look {
            size: Size::Wide,
            accents: ACCENTS.map(String::from),
            heading: FONT.into(),
            body: FONT.into(),
        }
    }
}

impl Look {
    /// set_accents reads `--accents`: one to six colours #RRGGBB, separated
    /// by commas, for accent1 on; the others keep their defaults.
    pub fn set_accents(&mut self, arg: &str) -> Result<()> {
        let fail = |msg: String| {
            cli::err!(cli::CODE_USAGE, "--accents", "{msg}")
                .with_hint("one to six colours, accent1 first: \"#1F4E79,#C55A11\"")
        };
        let colors: Vec<&str> = arg.split(',').map(strings::trim_space).collect();
        if colors.len() > self.accents.len() {
            return Err(fail(format!(
                "a theme has six accent colours, not {}",
                colors.len()
            ))
            .into());
        }
        for (slot, color) in self.accents.iter_mut().zip(colors) {
            match color.strip_prefix('#') {
                Some(hex) if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) => {
                    *slot = hex.to_ascii_uppercase();
                }
                _ => {
                    return Err(
                        fail(format!("a colour is #RRGGBB, not {}", gostd::fmt::q(color))).into(),
                    );
                }
            }
        }
        Ok(())
    }

    /// set_fonts reads `--fonts`: one font name for all text, or two
    /// separated by a comma, the titles' first.
    pub fn set_fonts(&mut self, arg: &str) -> Result<()> {
        let fail = |msg: &str| {
            cli::err!(cli::CODE_USAGE, "--fonts", "{msg}")
                .with_hint("one font, or the titles' and the text's: \"Georgia,Calibri\"")
        };
        let fonts: Vec<&str> = arg.split(',').map(strings::trim_space).collect();
        let (heading, body) = match fonts[..] {
            [one] => (one, one),
            [heading, body] => (heading, body),
            _ => return Err(fail("a theme has two fonts").into()),
        };
        for f in [heading, body] {
            if f.is_empty() {
                return Err(fail("a font name is empty").into());
            }
            // A Windows font name has at most 31 characters; "+" opens a
            // reference to a theme font.
            if f.chars().count() > 31 || f.starts_with('+') || f.chars().any(char::is_control) {
                return Err(fail(
                    "a font name has at most 31 characters, no control character and no + in front",
                )
                .into());
            }
        }
        (self.heading, self.body) = (heading.into(), body.into());
        Ok(())
    }
}

//! Colors as stored in theme files.

use std::fmt;

use serde::{Deserialize, Serialize};

/// An sRGB color with alpha, written as `#RRGGBB` or `#RRGGBBAA` (alpha omitted when opaque).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color {
    /// Red, 0 to 255.
    pub r: u8,
    /// Green, 0 to 255.
    pub g: u8,
    /// Blue, 0 to 255.
    pub b: u8,
    /// Alpha, 0 (transparent) to 255 (opaque).
    pub a: u8,
}

/// Why a color string was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a color: expected #RRGGBB or #RRGGBBAA")]
pub struct ColorParseError(String);

impl Color {
    /// White.
    pub const WHITE: Self = Self::rgb(0xFF, 0xFF, 0xFF);

    /// An opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Parses `#RRGGBB` or `#RRGGBBAA`, in either letter case.
    pub fn parse(text: &str) -> Result<Self, ColorParseError> {
        let error = || ColorParseError(text.to_owned());
        let digits = text.strip_prefix('#').ok_or_else(error)?;
        if !digits.is_ascii() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(error());
        }
        let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).map_err(|_| error());
        match digits.len() {
            6 => Ok(Self::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Ok(Self {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
                a: byte(6)?,
            }),
            _ => Err(error()),
        }
    }

    /// Whether nothing is painted with this color.
    pub fn is_transparent(self) -> bool {
        self.a == 0
    }

    /// Mixes this color toward white: `amount` 0 keeps it, 1 gives white. Alpha is kept.
    pub fn tinted(self, amount: f32) -> Self {
        let mix = |c: u8| {
            let c = f32::from(c);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mixed = (c + (255.0 - c) * amount.clamp(0.0, 1.0)).round() as u8;
            mixed
        };
        Self {
            r: mix(self.r),
            g: mix(self.g),
            b: mix(self.b),
            a: self.a,
        }
    }

    /// The same color with another alpha.
    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)?;
        if self.a != 255 {
            write!(f, "{:02X}", self.a)?;
        }
        Ok(())
    }
}

impl TryFrom<String> for Color {
    type Error = ColorParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_and_eight_digit_colors_parse_in_either_case() {
        assert_eq!(Color::parse("#176B73"), Ok(Color::rgb(0x17, 0x6B, 0x73)));
        assert_eq!(
            Color::parse("#176b7380"),
            Ok(Color {
                r: 0x17,
                g: 0x6B,
                b: 0x73,
                a: 0x80
            })
        );
    }

    #[test]
    fn malformed_colors_are_refused() {
        for bad in [
            "", "176B73", "#176B7", "#GGGGGG", "#176B73F", "#é76B73", "red",
        ] {
            assert!(Color::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn colors_print_without_alpha_when_opaque() {
        assert_eq!(Color::rgb(1, 2, 255).to_string(), "#0102FF");
        assert_eq!(Color::rgb(1, 2, 255).with_alpha(0).to_string(), "#0102FF00");
    }

    #[test]
    fn tinting_moves_toward_white_and_keeps_alpha() {
        let color = Color::rgb(0, 100, 200).with_alpha(0x40);
        assert_eq!(color.tinted(0.0), color);
        assert_eq!(color.tinted(1.0), Color::WHITE.with_alpha(0x40));
        assert_eq!(Color::rgb(0, 0, 0).tinted(0.5), Color::rgb(128, 128, 128));
    }
}

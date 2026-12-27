//! What kind of character a character is, as far as choosing a font goes: its script, whether
//! it is an emoji, whether it needs a glyph at all.

/// The ISO 15924 code of the script of `ch`, for the scripts the bundled fonts may lack;
/// `None` for punctuation, symbols and scripts not listed here.
pub(crate) fn script_of(ch: char) -> Option<[u8; 4]> {
    const SCRIPTS: &[(u32, u32, [u8; 4])] = &[
        (0x0370, 0x03FF, *b"Grek"),
        (0x0400, 0x052F, *b"Cyrl"),
        (0x0530, 0x058F, *b"Armn"),
        (0x0590, 0x05FF, *b"Hebr"),
        (0x0600, 0x06FF, *b"Arab"),
        (0x0700, 0x074F, *b"Syrc"),
        (0x0750, 0x077F, *b"Arab"),
        (0x0780, 0x07BF, *b"Thaa"),
        (0x08A0, 0x08FF, *b"Arab"),
        (0x0900, 0x097F, *b"Deva"),
        (0x0980, 0x09FF, *b"Beng"),
        (0x0A00, 0x0A7F, *b"Guru"),
        (0x0A80, 0x0AFF, *b"Gujr"),
        (0x0B00, 0x0B7F, *b"Orya"),
        (0x0B80, 0x0BFF, *b"Taml"),
        (0x0C00, 0x0C7F, *b"Telu"),
        (0x0C80, 0x0CFF, *b"Knda"),
        (0x0D00, 0x0D7F, *b"Mlym"),
        (0x0D80, 0x0DFF, *b"Sinh"),
        (0x0E00, 0x0E7F, *b"Thai"),
        (0x0E80, 0x0EFF, *b"Laoo"),
        (0x0F00, 0x0FFF, *b"Tibt"),
        (0x1000, 0x109F, *b"Mymr"),
        (0x10A0, 0x10FF, *b"Geor"),
        (0x1100, 0x11FF, *b"Hang"),
        (0x1200, 0x139F, *b"Ethi"),
        (0x1780, 0x17FF, *b"Khmr"),
        (0x1800, 0x18AF, *b"Mong"),
        (0x1F00, 0x1FFF, *b"Grek"),
        (0x2E80, 0x2FDF, *b"Hani"),
        (0x3000, 0x303F, *b"Hani"),
        (0x3040, 0x309F, *b"Hira"),
        (0x30A0, 0x30FF, *b"Kana"),
        (0x3100, 0x312F, *b"Bopo"),
        (0x3130, 0x318F, *b"Hang"),
        (0x31A0, 0x31BF, *b"Bopo"),
        (0x31F0, 0x31FF, *b"Kana"),
        (0x3200, 0x33FF, *b"Hani"),
        (0x3400, 0x4DBF, *b"Hani"),
        (0x4E00, 0x9FFF, *b"Hani"),
        (0xA8E0, 0xA8FF, *b"Deva"),
        (0xA960, 0xA97F, *b"Hang"),
        (0xA980, 0xA9DF, *b"Java"),
        (0xAC00, 0xD7FF, *b"Hang"),
        (0xF900, 0xFAFF, *b"Hani"),
        (0xFB1D, 0xFB4F, *b"Hebr"),
        (0xFB50, 0xFDFF, *b"Arab"),
        (0xFE30, 0xFE4F, *b"Hani"),
        (0xFE70, 0xFEFF, *b"Arab"),
        (0xFF00, 0xFF65, *b"Hani"),
        (0xFF66, 0xFF9F, *b"Kana"),
        (0xFFA0, 0xFFDC, *b"Hang"),
        (0x20000, 0x3FFFF, *b"Hani"),
    ];
    let code = u32::from(ch);
    SCRIPTS
        .iter()
        .find(|(start, end, _)| (*start..=*end).contains(&code))
        .map(|(_, _, script)| *script)
}

/// Whether `ch` is an emoji that shows as a picture by default. Emoji are drawn from colour
/// fonts, which a tagged PDF cannot carry reliably, so they never print.
pub fn is_emoji(ch: char) -> bool {
    matches!(
        u32::from(ch),
        0x1F000..=0x1F0FF
            | 0x1F1E6..=0x1F1FF
            | 0x1F300..=0x1F64F
            | 0x1F680..=0x1F6FF
            | 0x1F7E0..=0x1F7FF
            | 0x1F900..=0x1FAFF
    )
}

/// Whether `ch` is drawn with a glyph: not a space, a control character or an invisible
/// formatting character (joiners, direction marks, variation selectors, the soft hyphen). The
/// Ogham space mark is white space that fonts draw as a stroke, so it needs one.
pub fn needs_glyph(ch: char) -> bool {
    !(ch.is_whitespace() && ch != '\u{1680}'
        || ch.is_control()
        || matches!(
            u32::from(ch),
            0x00AD
                | 0x034F
                | 0x061C
                | 0x180B..=0x180F
                | 0x200B..=0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0xFE00..=0xFE0F
                | 0xFEFF
                | 0xE0000..=0xE0FFF
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_of_the_languages_a_resume_may_be_in() {
        assert_eq!(script_of('日'), Some(*b"Hani"));
        assert_eq!(script_of('ひ'), Some(*b"Hira"));
        assert_eq!(script_of('カ'), Some(*b"Kana"));
        assert_eq!(script_of('한'), Some(*b"Hang"));
        assert_eq!(script_of('ع'), Some(*b"Arab"));
        assert_eq!(script_of('ש'), Some(*b"Hebr"));
        assert_eq!(script_of('ह'), Some(*b"Deva"));
        assert_eq!(script_of('A'), None);
    }

    #[test]
    fn pictures_are_emoji_and_text_symbols_are_not() {
        assert!(is_emoji('😀'));
        assert!(is_emoji('🚀'));
        assert!(!is_emoji('★'));
        assert!(!is_emoji('→'));
    }

    #[test]
    fn spaces_and_invisible_marks_need_no_glyph() {
        for ch in [
            ' ', '\n', '\u{00A0}', '\u{200B}', '\u{200D}', '\u{FE0F}', '\u{00AD}',
        ] {
            assert!(!needs_glyph(ch), "{ch:?}");
        }
        assert!(needs_glyph('a'));
        assert!(needs_glyph('日'));
        assert!(needs_glyph('\u{1680}'));
    }
}

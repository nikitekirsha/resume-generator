//! File names of exports: the template of Settings, expanded and made safe for any file system.

use std::collections::HashSet;

use unicode_segmentation::UnicodeSegmentation as _;

/// The default template: "{name} - {version}.pdf".
pub const DEFAULT_FILE_NAME_TEMPLATE: &str = "{name} - {version}.pdf";

/// The longest file name produced, in UTF-8 bytes, extension included. File systems allow 255
/// bytes (APFS, ext4) or 255 UTF-16 units (NTFS), and a name in UTF-8 never has fewer bytes than
/// UTF-16 units; the rest is room for the " (2)" of a repeated name.
const MAX_NAME_BYTES: usize = 200;

/// Characters no mainstream file system accepts in a name.
const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Names of devices that Windows refuses as file names, whatever the extension.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// The values a template is filled with.
pub(crate) struct NameValues<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub language: &'a str,
    pub date: &'a str,
}

/// Fills `{name}`, `{version}`, `{language}` and `{date}` and makes the result a safe name.
pub(crate) fn expand(template: &str, values: &NameValues<'_>) -> String {
    let filled = template
        .replace("{name}", values.name)
        .replace("{version}", values.version)
        .replace("{language}", values.language)
        .replace("{date}", values.date);
    sanitize(&filled)
}

/// Turns any text into a file name: path separators and other forbidden characters become `-`,
/// control characters go, runs of spaces collapse, leading and trailing spaces and dots go,
/// device names get an underscore, and the length is limited with the extension kept. An empty
/// result is "Resume".
pub fn sanitize(text: &str) -> String {
    let mapped: String = text
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if FORBIDDEN.contains(&c) { '-' } else { c })
        .collect();
    let collapsed = mapped.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches(|c: char| c == '.' || c == ' ');
    let mut name = limit(trimmed);
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    if RESERVED.contains(&stem.trim_end().to_lowercase().as_str()) {
        name.insert(0, '_');
    }
    if name.is_empty() {
        "Resume".to_owned()
    } else {
        name
    }
}

/// Cuts a name to the limit between two letters as people see them (a letter keeps its accent),
/// keeping a short extension.
fn limit(name: &str) -> String {
    if name.len() <= MAX_NAME_BYTES {
        return name.to_owned();
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if extension.chars().count() <= 5 => {
            (stem, format!(".{extension}"))
        }
        _ => (name, String::new()),
    };
    let room = MAX_NAME_BYTES - extension.len();
    let end = stem
        .grapheme_indices(true)
        .map(|(at, letter)| at + letter.len())
        .take_while(|end| *end <= room)
        .last()
        .unwrap_or(0);
    // Windows drops a trailing dot or space, which would make two names the same.
    let cut = stem[..end].trim_end_matches(['.', ' ']);
    format!("{cut}{extension}")
}

/// Keeps names unique within one archive, ignoring case (macOS and Windows do): a repeat gets
/// " (2)", " (3)" before the extension.
#[derive(Default)]
pub(crate) struct UniqueNames(HashSet<String>);

impl UniqueNames {
    pub(crate) fn claim(&mut self, name: &str) -> String {
        let (stem, extension) = match name.rsplit_once('.') {
            Some((stem, extension)) => (stem, format!(".{extension}")),
            None => (name, String::new()),
        };
        let mut candidate = name.to_owned();
        let mut counter = 1;
        while !self.0.insert(candidate.to_lowercase()) {
            counter += 1;
            candidate = format!("{stem} ({counter}){extension}");
        }
        candidate
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    fn values() -> NameValues<'static> {
        NameValues {
            name: "Alex Morgan",
            version: "Platform \u{b7} Stripe",
            language: "de",
            date: "2026-11-21",
        }
    }

    #[test]
    fn the_default_template_names_the_person_and_the_version() {
        assert_eq!(
            expand(DEFAULT_FILE_NAME_TEMPLATE, &values()),
            "Alex Morgan - Platform \u{b7} Stripe.pdf"
        );
    }

    #[test]
    fn language_and_date_fill_in() {
        assert_eq!(
            expand("{name}_{language}_{date}.pdf", &values()),
            "Alex Morgan_de_2026-11-21.pdf"
        );
    }

    #[test]
    fn path_separators_and_forbidden_characters_cannot_escape_the_folder() {
        assert_eq!(sanitize("../../etc/passwd"), "-..-etc-passwd");
        assert_eq!(sanitize("a:b*c?d\"e<f>g|h"), "a-b-c-d-e-f-g-h");
        assert_eq!(sanitize("tab\there\u{7}"), "tabhere");
    }

    #[test]
    fn spaces_collapse_and_edges_are_trimmed() {
        assert_eq!(sanitize("  Alex   Morgan  . "), "Alex Morgan");
    }

    #[test]
    fn device_names_and_empty_names_get_a_safe_form() {
        assert_eq!(sanitize("CON.pdf"), "_CON.pdf");
        assert_eq!(sanitize("lpt1"), "_lpt1");
        assert_eq!(sanitize(" . "), "Resume");
        assert_eq!(sanitize(""), "Resume");
    }

    #[test]
    fn long_names_are_cut_and_keep_their_extension() {
        let long = format!("{}.pdf", "x".repeat(400));
        let name = sanitize(&long);
        assert_eq!(name.len(), MAX_NAME_BYTES);
        assert!(name.to_lowercase().ends_with(".pdf"));
    }

    #[test]
    fn long_names_in_any_script_fit_the_byte_limit_of_file_systems() {
        for letter in ["\u{416}", "\u{4e2d}", "\u{1f600}", "e\u{301}"] {
            let name = sanitize(&format!("{}.pdf", letter.repeat(200)));
            assert!(
                name.len() <= MAX_NAME_BYTES,
                "{letter}: {} bytes",
                name.len()
            );
            assert!(name.encode_utf16().count() <= 255);
            assert!(name.to_lowercase().ends_with(".pdf"));
        }
    }

    #[test]
    fn a_cut_name_keeps_an_accent_with_its_letter() {
        // "e" and a combining acute accent: three bytes for one letter.
        let name = sanitize(&format!("xx{}.pdf", "e\u{301}".repeat(200)));
        let stem = name.strip_suffix(".pdf").unwrap();
        assert!(stem.ends_with("e\u{301}"), "{stem:?}");
    }

    #[test]
    fn a_cut_name_does_not_end_in_a_dot_or_a_space() {
        let name = sanitize(&format!("{}. {}.pdf", "x".repeat(194), "y".repeat(40)));
        assert_eq!(name, format!("{}.pdf", "x".repeat(194)));
    }

    #[test]
    fn a_repeated_name_in_one_archive_gets_a_counter_ignoring_case() {
        let mut names = UniqueNames::default();
        assert_eq!(names.claim("A.pdf"), "A.pdf");
        assert_eq!(names.claim("a.pdf"), "a (2).pdf");
        assert_eq!(names.claim("A.pdf"), "A (3).pdf");
    }
}

//! What a select offers: values with their labels, the list that its search narrows with the
//! best match first, and the width that list needs to show every label whole.

use gpui_kit::component::IndexPath;
use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};
use gpui_kit::{AnyElement, App, IntoElement, Pixels, SharedString, Task, Window, px, rems};

/// What a list row adds around its label: the popup's border and padding, the row's padding,
/// the check mark and the scrollbar.
const ROW_CHROME: f32 = 56.;
/// The text size of a select's rows, in rems: the kit's `text_sm`.
const ROW_TEXT: f32 = 0.875;

/// A value of a select with its label.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<V> {
    value: V,
    label: SharedString,
    /// What the closed select shows, when it is narrower than the label.
    short: Option<SharedString>,
}

impl<V> Choice<V> {
    /// The value `value` shown as `label`.
    pub fn new(value: V, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            short: None,
        }
    }

    /// Shows `short` in the closed select in place of the label, for a select narrower than
    /// its list.
    pub fn short(mut self, short: impl Into<SharedString>) -> Self {
        self.short = Some(short.into());
        self
    }
}

impl<V: Clone + PartialEq + 'static> SearchableListItem for Choice<V> {
    type Value = V;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn display_title(&self) -> Option<AnyElement> {
        self.short.clone().map(IntoElement::into_any_element)
    }

    fn value(&self) -> &V {
        &self.value
    }

    fn matches(&self, query: &str) -> bool {
        rank(query, &self.label).is_some()
    }
}

/// The choices of a searchable select: typing narrows them to those that match, the best
/// match first.
#[derive(Debug, Clone)]
pub struct Choices<V> {
    all: Vec<Choice<V>>,
    /// The choices shown, as indices into `all`.
    shown: Vec<usize>,
}

impl<V> Choices<V> {
    /// Every one of `all`, in its order.
    pub fn new(all: Vec<Choice<V>>) -> Self {
        Self {
            shown: (0..all.len()).collect(),
            all,
        }
    }

    /// The width the list needs to show every label whole.
    pub fn list_width(&self, window: &mut Window) -> Pixels {
        list_width(self.all.iter().map(|choice| choice.label.as_ref()), window)
    }
}

impl<V> FromIterator<Choice<V>> for Choices<V> {
    fn from_iter<I: IntoIterator<Item = Choice<V>>>(iter: I) -> Self {
        Self::new(iter.into_iter().collect())
    }
}

impl<V: Clone + PartialEq + 'static> SearchableListDelegate for Choices<V> {
    type Item = Choice<V>;

    fn items_count(&self, _: usize) -> usize {
        self.shown.len()
    }

    fn item(&self, ix: IndexPath) -> Option<&Choice<V>> {
        self.all.get(*self.shown.get(ix.row)?)
    }

    fn position<T>(&self, value: &T) -> Option<IndexPath>
    where
        Choice<V>: SearchableListItem<Value = T>,
        T: PartialEq,
    {
        self.shown
            .iter()
            .position(|index| {
                self.all
                    .get(*index)
                    .is_some_and(|choice| choice.value() == value)
            })
            .map(|row| IndexPath::default().row(row))
    }

    fn perform_search(&mut self, query: &str, _: &mut Window, _: &mut App) -> Task<()> {
        let mut ranked: Vec<(u8, usize)> = self
            .all
            .iter()
            .enumerate()
            .filter_map(|(index, choice)| Some((rank(query, &choice.label)?, index)))
            .collect();
        ranked.sort_unstable();
        self.shown = ranked.into_iter().map(|(_, index)| index).collect();
        Task::ready(())
    }
}

/// How well `text` matches what was typed: 0 when it starts with the query, 1 when one of its
/// words does, 2 when the query is inside a word; `None` when it does not match. Case,
/// diacritics and punctuation are ignored, so "+7" and "7" find "Russia (+7)" and "zurich"
/// finds "Zürich". An empty query matches everything equally.
pub fn rank(query: &str, text: &str) -> Option<u8> {
    let query = searchable(query);
    if query.is_empty() {
        return Some(0);
    }
    let text = searchable(text);
    if text.starts_with(&query) {
        Some(0)
    } else if text.contains(&format!(" {query}")) {
        Some(1)
    } else if text.contains(&query) {
        Some(2)
    } else {
        None
    }
}

/// `text` as a search compares it: lower case, without diacritics, its words separated by one
/// space whatever stood between them.
fn searchable(text: &str) -> String {
    deunicode::deunicode(text)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The width a select's list needs to show the widest of `labels` whole.
fn list_width<'a>(labels: impl IntoIterator<Item = &'a str>, window: &mut Window) -> Pixels {
    let size = rems(ROW_TEXT).to_pixels(window.rem_size());
    let widest = labels
        .into_iter()
        .map(|label| {
            let run = window.text_style().to_run(label.len());
            window
                .text_system()
                .shape_line(label.to_owned().into(), size, &[run], None)
                .width
        })
        .fold(px(0.), Pixels::max);
    widest + px(ROW_CHROME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_by_its_beginning_before_a_word_inside_it() {
        assert_eq!(rank("гвинея", "Гвинея (+224)"), Some(0));
        assert_eq!(rank("гвинея", "Папуа — Новая Гвинея (+675)"), Some(1));
        assert_eq!(rank("винея", "Гвинея (+224)"), Some(2));
        assert_eq!(rank("грузия", "Германия (+49)"), None);
    }

    #[test]
    fn case_diacritics_and_punctuation_do_not_matter() {
        assert_eq!(rank("ГРУЗИЯ", "Грузия (+995)"), Some(0));
        assert_eq!(rank("cote d", "Côte d’Ivoire (+225)"), Some(0));
        assert_eq!(rank("zurich", "Zürich"), Some(0));
    }

    #[test]
    fn a_calling_code_is_found_with_or_without_its_plus() {
        assert_eq!(rank("+7", "Russia (+7)"), Some(1));
        assert_eq!(rank("7", "Russia (+7)"), Some(1));
        assert_eq!(rank("7", "United Arab Emirates (+971)"), Some(2));
        assert_eq!(rank("+49", "Russia (+7)"), None);
    }

    #[test]
    fn an_empty_query_matches_everything() {
        assert_eq!(rank("", "Germany (+49)"), Some(0));
        assert_eq!(rank("  ", "Germany (+49)"), Some(0));
    }
}

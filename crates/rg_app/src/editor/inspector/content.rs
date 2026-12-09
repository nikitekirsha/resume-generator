//! The Content tab: the job post the open version targets with how its keywords match, and
//! what the version includes, ticked node by node.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div, px,
};
use rg_i18n::{tr, trf};
use rg_session::{IncludedNode, Intent, KeywordMatch, Session};

use crate::editor::Editor;

/// The rows of the job post.
const JOB_POST_ROWS: usize = 5;
/// How far a row of the tree sits in for each level, in pixels.
const TREE_INDENT: f32 = 20.;

/// The job post field and what the tab shows of the keyword match.
pub struct ContentControls {
    job_post: Entity<TextareaState>,
    /// The post as last sent to the session or read from it, to tell typing from an undo.
    job_sent: String,
    /// Whether the keyword match shows under the post.
    pub keywords_shown: bool,
    /// Whether the keywords the version has are listed.
    matches_open: bool,
}

impl ContentControls {
    /// The job post field with the open version's post, and what makes typing in it an intent.
    pub fn new(
        session: &Session,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> (Self, Subscription) {
        let text = session.job_text().to_owned();
        let job_post = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(JOB_POST_ROWS)
                .placeholder(job_post_hint())
                .default_value(text.clone())
        });
        let subscription =
            cx.subscribe_in(&job_post, window, |editor, field, event, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let text = field.read(cx).value().to_string();
                if text == editor.session().job_text() {
                    return;
                }
                editor.content.job_sent.clone_from(&text);
                editor.apply(Intent::SetJobText { text }, window, cx);
            });
        let controls = Self {
            job_post,
            job_sent: text,
            keywords_shown: false,
            matches_open: false,
        };
        (controls, subscription)
    }

    /// Takes the post the session holds when it changed behind the field: an undo, a redo,
    /// another version.
    pub fn sync(&mut self, session: &Session, window: &mut Window, cx: &mut gpui_kit::App) {
        let stored = session.job_text();
        let typed = self.job_post.read(cx).value();
        if stored != self.job_sent && stored != typed.as_ref() {
            stored.clone_into(&mut self.job_sent);
            let text = self.job_sent.clone();
            self.job_post
                .update(cx, |field, cx| field.set_value(text, window, cx));
        }
    }

    /// Writes the field's hint again in the interface language.
    pub fn relabel(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        self.job_post.update(cx, |field, cx| {
            field.set_placeholder(job_post_hint(), window, cx);
        });
    }

    /// Puts the keyboard in the job post field.
    pub fn focus_job_post(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        self.job_post
            .update(cx, |field, cx| field.focus(window, cx));
    }
}

/// The hint of the empty job post field.
fn job_post_hint() -> std::borrow::Cow<'static, str> {
    tr("Paste a job post or its link. Keywords are matched on this Mac.")
}

/// The Content tab of `editor`.
pub(super) fn render(
    editor: &mut Editor,
    _: &mut Window,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let shown = editor.content.keywords_shown;
    let matches_open = editor.content.matches_open;
    let job = v_flex()
        .w_full()
        .gap_3()
        .child(rg_ui::heading(tr("Target a job"), cx))
        .child(Textarea::new(&editor.content.job_post).aria_label(tr("Job post")))
        .child(
            h_flex().child(
                Button::new("match-keywords")
                    .outline()
                    .icon(IconName::Target)
                    .label(tr("Match keywords"))
                    .on_click(cx.listener(|editor, _, _, cx| {
                        editor.content.keywords_shown = true;
                        cx.notify();
                    })),
            ),
        )
        .when(shown, |job| {
            let found = editor.session().keyword_match().cloned();
            job.child(match found {
                Some(found) => keyword_match(&found, matches_open, cx).into_any_element(),
                None => rg_ui::caption(tr("Paste a job post to see its keywords."), cx)
                    .into_any_element(),
            })
        });
    rg_ui::panel().child(job).child(included(editor, cx))
}

/// How the job post's keywords match the open version, and "Fit to the job".
fn keyword_match(found: &KeywordMatch, matches_open: bool, cx: &mut Context<Editor>) -> AnyElement {
    let (matched, total) = (found.matched(), found.total());
    let mut match_view = rg_ui::stack().child(
        v_flex()
            .gap_2()
            .child(div().font_semibold().child(trf(
                "{matched} of {total} keywords are in this version",
                &[("matched", &matched), ("total", &total)],
            )))
            .child(
                Progress::new("keywords-progress")
                    .value(f32::from(found.percent()))
                    .color(cx.theme().success)
                    .accessibility_label(tr("Keywords in this version")),
            ),
    );
    if !found.title.missing.is_empty() {
        let words: Vec<String> = found
            .title
            .missing
            .iter()
            .map(|word| format!("\"{word}\""))
            .collect();
        match_view = match_view.child(rg_ui::problem(
            trf(
                "Your title lacks {words}. It weighs most; each version can have its own title.",
                &[("words", &words.join(", "))],
            ),
            cx,
        ));
    }
    if !found.missing.is_empty() {
        match_view = match_view.child(missing_keywords(found, cx));
    }
    if !found.elsewhere.is_empty() {
        match_view = match_view.child(hidden_keywords(found, cx));
    }
    if !found.in_version.is_empty() {
        match_view = match_view.child(matched_keywords(found, matches_open, cx));
    }
    match_view
        .child(
            Button::new("fit-to-job")
                .primary()
                .w_full()
                .icon(IconName::Zap)
                .label(tr("Fit to the job"))
                .on_click(cx.listener(|editor, _, window, cx| editor.fit_to_job_now(window, cx))),
        )
        .into_any_element()
}

/// "Not in the resume": the keywords the resume lacks, each with a cross that stops counting it.
fn missing_keywords(found: &KeywordMatch, cx: &mut Context<Editor>) -> impl IntoElement {
    let chips = found.missing.iter().enumerate().map(|(index, hit)| {
        let keyword = hit.keyword.clone();
        Tag::secondary().small().child(
            h_flex()
                .gap_1()
                .items_center()
                .child(hit.keyword.clone())
                .child(
                    Button::new(("ignore-keyword", index))
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .tooltip(tr("Do not count this word"))
                        .on_click(cx.listener(move |editor, _, window, cx| {
                            let keyword = keyword.clone();
                            editor.apply(
                                Intent::IgnoreKeyword {
                                    keyword,
                                    ignored: true,
                                },
                                window,
                                cx,
                            );
                        })),
                ),
        )
    });
    v_flex()
        .gap_2()
        .child(rg_ui::heading(
            trf(
                "Not in the resume · {count}",
                &[("count", &found.missing.len())],
            ),
            cx,
        ))
        .child(h_flex().flex_wrap().gap_1().children(chips))
        .child(rg_ui::caption(
            tr("Add only what you have really done, to the skills and to the bullets. The cross ignores a word that does not matter."),
            cx,
        ))
}

/// "You have it, but not in this version": keywords only hidden content has, each with Include.
fn hidden_keywords(found: &KeywordMatch, cx: &mut Context<Editor>) -> impl IntoElement {
    let rows = found.elsewhere.iter().enumerate().map(|(index, hit)| {
        let keyword = hit.keyword.clone();
        let label = match hit.places.first() {
            Some(place) => trf(
                "{keyword} · in \"{place}\"",
                &[("keyword", &hit.keyword), ("place", &place.label)],
            ),
            None => hit.keyword.clone(),
        };
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                Button::new(("include-keyword", index))
                    .outline()
                    .small()
                    .label(tr("Include"))
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        let keyword = keyword.clone();
                        editor.apply(Intent::ShowKeyword { keyword }, window, cx);
                    })),
            )
    });
    v_flex()
        .gap_2()
        .child(rg_ui::heading(
            trf(
                "You have it, but not in this version · {count}",
                &[("count", &found.elsewhere.len())],
            ),
            cx,
        ))
        .children(rows)
}

/// "Matches": the keywords the version has, folded until asked for.
fn matched_keywords(
    found: &KeywordMatch,
    open: bool,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let label = trf("Matches · {count}", &[("count", &found.in_version.len())]);
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .id("keyword-matches")
                .gap_2()
                .items_center()
                .cursor_pointer()
                .text_color(cx.theme().muted_foreground)
                .child(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .small(),
                )
                .child(label)
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.content.matches_open = !editor.content.matches_open;
                    cx.notify();
                })),
        )
        .when(open, |matches| {
            matches.child(
                h_flex().flex_wrap().gap_1().children(
                    found
                        .in_version
                        .iter()
                        .map(|hit| Tag::secondary().small().child(hit.keyword.clone())),
                ),
            )
        })
}

/// "Included in": every section, entry, bullet and skill group with its box for the open
/// version, and how many show.
fn included(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let tree = editor.session().included_tree();
    let mut rows = Vec::new();
    for node in &tree.sections {
        flatten(node, 0, &mut rows);
    }
    let muted = cx.theme().muted_foreground;
    let radius = cx.theme().radius;
    v_flex()
        .w_full()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .justify_between()
                .items_center()
                .pb_2()
                .child(
                    rg_ui::heading(
                        trf(
                            "Included in \"{version}\"",
                            &[("version", &tree.version_name)],
                        ),
                        cx,
                    )
                    .flex_1()
                    .min_w_0()
                    .truncate(),
                )
                .child(rg_ui::caption(
                    trf(
                        "{shown} of {total}",
                        &[("shown", &tree.shown), ("total", &tree.total)],
                    ),
                    cx,
                )),
        )
        .children(rows.into_iter().enumerate().map(|(index, (node, depth))| {
            let (id, ticked) = (node.id.clone(), node.ticked);
            let label = SharedString::from(node.label.clone());
            let toggle = {
                let id = id.clone();
                cx.listener(move |editor: &mut Editor, _: &bool, window, cx| {
                    cx.stop_propagation();
                    let node = id.clone();
                    editor.apply(
                        Intent::SetIncluded {
                            node,
                            included: !ticked,
                        },
                        window,
                        cx,
                    );
                })
            };
            ListItem::new(("included-row", index))
                .accessibility_label(label.clone())
                .py_0p5()
                .pl(px(TREE_INDENT * f32::from(depth) + 8.))
                .rounded(radius)
                .on_click(cx.listener(move |editor, _, window, cx| {
                    let node = id.clone();
                    editor.apply(
                        Intent::SetIncluded {
                            node,
                            included: !ticked,
                        },
                        window,
                        cx,
                    );
                }))
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(
                            Checkbox::new(("included", index))
                                .checked(ticked)
                                .accessibility_label(label.clone())
                                .on_click(toggle),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .when(!ticked, |text| text.text_color(muted))
                                .child(label),
                        ),
                )
        }))
}

/// `node` and everything inside it, in display order, with how deep each sits.
fn flatten<'a>(node: &'a IncludedNode, depth: u16, out: &mut Vec<(&'a IncludedNode, u16)>) {
    out.push((node, depth));
    for child in &node.children {
        flatten(child, depth + 1, out);
    }
}

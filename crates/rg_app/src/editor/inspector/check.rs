//! The Check tab: the screening score of the open version, whether its PDF can be exported,
//! what blocks it, what is fine and what could be better, each problem with a way to its place
//! on the page.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Context, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use rg_i18n::{tr, trf, trn};
use rg_session::{Finding, Rule, ScoreBand};

use crate::editor::Editor;

/// The Check tab of `editor`.
pub(super) fn render(editor: &mut Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let report = editor.session().check().clone();
    let color = score_color(report.score, cx);
    let (errors, hints) = (report.errors.len(), report.hints.len());
    let (status, detail) = if report.ready {
        (
            Tag::success().small().child(tr("Ready to send")),
            trn(
                hints as u64,
                "Hints, not rules.\n{count} thing could be better.",
                "Hints, not rules.\n{count} things could be better.",
                &[],
            ),
        )
    } else {
        (
            Tag::danger().small().child(tr("Not ready to export")),
            trf(
                "{errors}, {hints}",
                &[
                    (
                        "errors",
                        &trn(
                            errors as u64,
                            "{count} error blocks the PDF",
                            "{count} errors block the PDF",
                            &[],
                        ),
                    ),
                    (
                        "hints",
                        &trn(hints as u64, "{count} hint", "{count} hints", &[]),
                    ),
                ],
            ),
        )
    };
    let score = v_flex()
        .w_full()
        .gap_2()
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_2xl()
                        .font_semibold()
                        .text_color(color)
                        .child(report.score.to_string()),
                )
                .child(rg_ui::caption(tr("of 100"), cx))
                .child(status),
        )
        .child(
            Progress::new("screening-progress")
                .value(f32::from(report.score))
                .color(color)
                .accessibility_label(tr("Screening score")),
        )
        .child(rg_ui::caption(detail, cx).text_center());
    let mut panel = rg_ui::panel().child(score);
    if !report.errors.is_empty() {
        panel = panel.child(rg_ui::section(tr("Blocks the PDF"), cx).children(problems(
            &report.errors,
            Problem::Error,
            cx,
        )));
    }
    if !report.passes.is_empty() {
        panel = panel.child(rg_ui::stack().children(report.passes.iter().map(|finding| {
            h_flex()
                .w_full()
                .gap_3()
                .items_center()
                .child(
                    Icon::new(IconName::Check)
                        .small()
                        .flex_none()
                        .text_color(cx.theme().success),
                )
                .child(div().flex_1().min_w_0().child(finding.title.clone()))
        })));
    }
    if !report.hints.is_empty() {
        panel = panel.child(rg_ui::section(tr("Hints"), cx).children(problems(
            &report.hints,
            Problem::Hint,
            cx,
        )));
    }
    panel.child(tools(cx))
}

/// Other ways to look at the resume: as a parser reads it, and as fields for a form.
fn tools(cx: &mut Context<Editor>) -> impl IntoElement {
    rg_ui::stack()
        .child(
            Button::new("parser-view")
                .outline()
                .w_full()
                .icon(IconName::ScanText)
                .label(tr("View as a parser sees it"))
                .on_click(
                    cx.listener(|editor, _, window, cx| editor.view_as_parser_now(window, cx)),
                ),
        )
        .child(
            Button::new("fill-form")
                .outline()
                .w_full()
                .icon(IconName::ClipboardList)
                .label(tr("Fill a form"))
                .on_click(cx.listener(|editor, _, window, cx| editor.fill_form_now(window, cx))),
        )
}

/// The color of a score: good, fair or poor.
fn score_color(score: u8, cx: &Context<Editor>) -> Hsla {
    match ScoreBand::of(score) {
        ScoreBand::Good => cx.theme().success,
        ScoreBand::Fair => cx.theme().warning,
        ScoreBand::Poor => cx.theme().danger,
    }
}

/// How serious a problem of the check is.
#[derive(Clone, Copy)]
enum Problem {
    /// It blocks the PDF.
    Error,
    /// It could be better.
    Hint,
}

/// `findings` as rows of problems of `kind`.
fn problems(
    findings: &[Finding],
    kind: Problem,
    cx: &mut Context<Editor>,
) -> Vec<gpui_kit::AnyElement> {
    findings
        .iter()
        .enumerate()
        .map(|(index, finding)| problem(finding, kind, index, cx).into_any_element())
        .collect()
}

/// A problem as a row: its icon, its title and advice, and Open when it has a place, or Add
/// when what it lacks can be added.
fn problem(
    finding: &Finding,
    kind: Problem,
    index: usize,
    cx: &mut Context<Editor>,
) -> impl IntoElement {
    let (icon, color, id) = match kind {
        Problem::Error => (IconName::CircleMinus, cx.theme().danger, "error-open"),
        Problem::Hint => (IconName::TriangleAlert, cx.theme().warning, "hint-open"),
    };
    let action = (!finding.targets.is_empty()).then(|| {
        let (label, tip) = if finding.rule.adds_missing() {
            (tr("Add"), None)
        } else if finding.rule == Rule::PhotoShown {
            (
                tr("Open"),
                Some(tr("Hide or remove the photo in the Design tab")),
            )
        } else {
            (tr("Open"), Some(tr("Go to the text and fix it")))
        };
        let finding = finding.clone();
        Button::new(SharedString::from(format!("{id}-{index}")))
            .outline()
            .small()
            .label(label)
            .when_some(tip, Button::tooltip)
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.act_on_finding(&finding, window, cx);
            }))
    });
    h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .child(
            Icon::new(icon)
                .small()
                .mt_0p5()
                .flex_none()
                .text_color(color),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().child(finding.title.clone()))
                .children(
                    (!finding.detail.is_empty())
                        .then(|| rg_ui::caption(finding.detail.clone(), cx)),
                ),
        )
        .children(action)
}

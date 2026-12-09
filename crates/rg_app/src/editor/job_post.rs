//! What the editor does with the open version's job post: showing how its keywords match, and
//! "Fit to the job", which unticks the bullets without a keyword as one undo step.

use gpui_kit::component::notification::Notification;
use gpui_kit::{Context, Window};
use rg_i18n::{tr, trn};
use rg_session::Intent;

use super::Editor;
use super::flows::undo_action;
use super::inspector::InspectorTab;
use crate::commands;
use crate::notices::{Topic, show_failure, toast};

impl Editor {
    /// Shows the keyword match in the Content tab; without a job post, the post's field.
    pub(super) fn match_keywords_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_tab(InspectorTab::Content, cx);
        self.content.keywords_shown = true;
        if self.session().job_text().trim().is_empty() {
            self.content.focus_job_post(window, cx);
        }
    }

    /// Unticks the bullets that have no keyword of the job post and says how many, with an
    /// Undo; without a job post, asks for one in the Content tab.
    pub(super) fn fit_to_job_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session().job_text().trim().is_empty() {
            self.match_keywords_now(window, cx);
            return;
        }
        let change = match self.session().apply(Intent::FitToJob) {
            Ok(change) => change,
            Err(error) => {
                show_failure(&error.message(), window, cx);
                return;
            }
        };
        self.refresh(window, cx);
        if change.affected == 0 {
            toast(
                &Topic::Job,
                Notification::info(tr("Nothing to untick: every bullet has a keyword.")),
                None,
                window,
                cx,
            );
            return;
        }
        let message = trn(
            change.affected as u64,
            "Fitted to the job: {count} point unticked.",
            "Fitted to the job: {count} points unticked.",
            &[],
        );
        toast(
            &Topic::Job,
            Notification::info(message),
            Some(undo_action(cx.weak_entity())),
            window,
            cx,
        );
    }

    pub(super) fn match_keywords(
        &mut self,
        _: &commands::MatchKeywords,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.match_keywords_now(window, cx);
    }

    pub(super) fn fit_to_job(
        &mut self,
        _: &commands::FitToJob,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fit_to_job_now(window, cx);
    }
}

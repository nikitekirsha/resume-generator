//! Settings → Import & export: how PDFs are named and made, where they go, and what an import
//! keeps.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::component::{Sizable as _, label::Label};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, ParentElement as _, PathPromptOptions, SharedString};
use rg_i18n::tr;

use super::{change, current, switch};
use crate::data::AppData;

/// The Import & export pane.
pub(super) fn page(cx: &App) -> SettingPage {
    let pdf_folder = cx.global::<AppData>().workspace().pdf_folder();
    SettingPage::new(tr("Import & export"))
        .icon(IconName::FileDown)
        .description(tr("How resumes come in and how PDFs go out.").into_owned())
        .group(
            SettingGroup::new().title(tr("Export defaults")).items([
                SettingItem::new(
                    tr("File name"),
                    SettingField::input(
                        |cx| current(cx).export.file_name_template.into(),
                        |template: SharedString, cx| {
                            change(cx, |settings| {
                                settings.export.file_name_template = template.to_string();
                            });
                        },
                    ),
                )
                .description(
                    tr("{name}, {version}, {language} and {date} are filled in.").into_owned(),
                ),
                SettingItem::new(
                    tr("Embed structured data"),
                    switch(
                        |settings| settings.export.embed_structured_data,
                        |settings, on| settings.export.embed_structured_data = on,
                    ),
                )
                .description(
                    tr("Adds machine-readable contacts and dates for screening tools.")
                        .into_owned(),
                ),
                SettingItem::new(
                    tr("Make links clickable"),
                    switch(
                        |settings| settings.export.clickable_links,
                        |settings, on| settings.export.clickable_links = on,
                    ),
                )
                .description(tr("The address is always printed as text too.").into_owned()),
                SettingItem::new(tr("Save PDFs to"), pdf_folder_field())
                    .description(pdf_folder.display().to_string()),
            ]),
        )
        .group(
            SettingGroup::new().title(tr("Import")).items([
                SettingItem::new(
                    tr("Keep the original file"),
                    switch(
                        |settings| settings.import.keep_original,
                        |settings, on| settings.import.keep_original = on,
                    ),
                )
                .description(
                    tr("Stores a copy of the imported PDF or ZIP with the resume.").into_owned(),
                ),
                SettingItem::new(
                    tr("Supported files"),
                    SettingField::render(|_, _, _| {
                        Label::new(tr("PDF, DOCX, plain text, JSON backups."))
                    }),
                ),
            ]),
        )
}

/// "Use default" while another folder is chosen, and "Change..." to choose one.
fn pdf_folder_field() -> SettingField<SharedString> {
    SettingField::render(|_, _, cx| {
        let chosen = current(cx).export.pdf_folder.is_some();
        rg_ui::buttons()
            .when(chosen, |row| {
                row.child(
                    Button::new("pdf-folder-default")
                        .ghost()
                        .small()
                        .label(tr("Use default"))
                        .on_click(|_, _, cx| {
                            change(cx, |settings| settings.export.pdf_folder = None);
                        }),
                )
            })
            .child(
                Button::new("pdf-folder-change")
                    .outline()
                    .small()
                    .label(tr("Change..."))
                    .on_click(|_, _, cx| choose_pdf_folder(cx)),
            )
    })
}

fn choose_pdf_folder(cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = chosen.await else {
            return;
        };
        let Some(folder) = paths.into_iter().next() else {
            return;
        };
        cx.update(|cx| {
            change(cx, |settings| {
                settings.export.pdf_folder = Some(folder.display().to_string());
            });
        });
    })
    .detach();
}

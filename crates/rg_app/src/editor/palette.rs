//! The editor's palette: its commands with their keys, the sections to go to, the versions and
//! languages to open, and the other resumes.

use gpui_kit::assets::IconName;
use gpui_kit::{Context, Window};
use rg_i18n::{tr, trf};
use rg_session::{LibraryItem, language_name};

use super::outline::section_icon;
use super::{Editor, EditorEvent};
use crate::commands::{CONTEXT, Scope};
use crate::data::AppData;
use crate::palette::{Entry, Groups};

/// Opens the palette over the editor.
pub(super) fn open(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let groups = groups(editor, cx);
    crate::palette::open(groups, Some(CONTEXT), window, cx);
}

/// The rows of the palette for `editor`, group by group.
fn groups(editor: &Editor, cx: &mut Context<Editor>) -> Groups {
    let this = cx.entity();
    let commands = crate::palette::commands_of(&[Scope::App, Scope::Editor, Scope::Page])
        .iter()
        .map(|command| {
            // The command runs where the editor's keys run it.
            let focus = editor.focus.clone();
            Entry::command(command, move |window, cx| focus.focus(window, cx))
        })
        .collect();
    let sections = editor
        .outline
        .sections
        .iter()
        .map(|section| {
            let (this, id) = (this.clone(), section.id.clone());
            Entry::new(
                trf("Go to {section}", &[("section", &section.label)]),
                section_icon(section.kind),
                move |_, cx| this.update(cx, |editor, cx| editor.go_to(Some(&id), cx)),
            )
        })
        .collect();
    let versions = editor
        .outline
        .versions
        .iter()
        .filter(|version| !version.open)
        .map(|version| {
            let (this, id) = (this.clone(), version.id.clone());
            Entry::new(
                trf("Open {name}", &[("name", &version.name)]),
                IconName::FileText,
                move |window, cx| {
                    this.update(cx, |editor, cx| editor.open_version(&id, window, cx));
                },
            )
        })
        .collect();
    let session = editor.session();
    let open = session.language().clone();
    let languages = session
        .resume()
        .languages
        .all()
        .filter(|lang| **lang != open)
        .map(|lang| {
            let (this, lang) = (this.clone(), lang.clone());
            Entry::new(
                trf(
                    "Write in {language}",
                    &[("language", &language_name(&lang))],
                ),
                IconName::Languages,
                move |window, cx| {
                    this.update(cx, |editor, cx| editor.open_language(&lang, window, cx));
                },
            )
        })
        .collect();
    drop(session);
    let resumes = cx
        .global::<AppData>()
        .workspace()
        .library()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| match item {
            LibraryItem::Resume(resume) if !resume.archived && resume.id != editor.id => {
                let (this, id) = (this.clone(), resume.id);
                Some(Entry::new(
                    trf("Open {name}", &[("name", &resume.name)]),
                    IconName::FileText,
                    move |_, cx| {
                        this.update(cx, |editor, cx| {
                            editor.save_before_closing();
                            cx.emit(EditorEvent::Open(id.clone()));
                        });
                    },
                ))
            }
            _ => None,
        })
        .collect();
    vec![
        (tr("Commands").into_owned(), commands),
        (tr("Sections").into_owned(), sections),
        (tr("Versions").into_owned(), versions),
        (tr("Languages").into_owned(), languages),
        (tr("Resumes").into_owned(), resumes),
    ]
}

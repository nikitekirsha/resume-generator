//! Resumes in scripts the bundled fonts lack print with fonts installed on the system; what no
//! font prints is named by the layout and refused by the PDF writer in words. What is installed
//! differs by machine: a script no installed font covers is skipped, with a note.

use rg_export::{ExportError, PdfOptions, pdf};
use rg_layout::{Layout, LayoutOptions, Layouter};
use rg_model::fixtures::alex_morgan;
use rg_model::resolve::ResolvedBody;
use rg_model::{LangTag, PageSize, ResolvedResume, resolve};
use rg_theme::builtin_by_id;

/// The sample resume in `lang` with its name, headline and first bullet replaced.
fn resume_in(lang: &str, name: &str, headline: &str, bullet: &str) -> ResolvedResume {
    let resume = alex_morgan();
    let mut resolved = resolve(
        &resume,
        &resume.versions[0].id,
        &LangTag::parse(lang).expect("valid tag"),
    );
    name.clone_into(&mut resolved.header.name.text);
    headline.clone_into(&mut resolved.header.headline.text);
    let first_entries = resolved
        .sections
        .iter_mut()
        .find_map(|section| match &mut section.body {
            ResolvedBody::Entries(entries) => entries.first_mut(),
            _ => None,
        })
        .expect("the sample has entries");
    bullet.clone_into(&mut first_entries.bullets[0].text.text);
    resolved
}

fn lay_out(resolved: &ResolvedResume) -> Layout {
    let theme = builtin_by_id("standard").expect("the standard theme");
    Layouter::new().layout(
        resolved,
        theme,
        PageSize::A4,
        &LayoutOptions::for_resume(resolved),
    )
}

/// Whether an installed font prints every character of `text`.
fn installed(text: &str, lang: &str) -> bool {
    let arimo = rg_fonts::match_face(rg_fonts::Family::Arimo, 400, false);
    text.chars()
        .all(|ch| rg_fonts::font_for(arimo, ch, lang).is_some())
}

#[test]
fn a_resume_in_a_script_the_bundled_fonts_lack_exports_with_an_installed_font() {
    let samples = [
        (
            "ja",
            "山田 太郎",
            "ソフトウェアエンジニア",
            "決済サービスの応答時間を40%短縮した",
        ),
        (
            "zh",
            "王小明",
            "软件工程师",
            "将支付服务的响应时间缩短了40%",
        ),
        (
            "ko",
            "김민준",
            "소프트웨어 엔지니어",
            "결제 서비스 응답 시간을 40% 단축",
        ),
        (
            "ar",
            "أحمد علي",
            "مهندس برمجيات",
            "خفضت زمن الاستجابة بنسبة 40%",
        ),
        (
            "hi",
            "राहुल शर्मा",
            "सॉफ्टवेयर इंजीनियर",
            "भुगतान सेवा का समय 40% कम किया",
        ),
    ];
    for (lang, name, headline, bullet) in samples {
        if !installed(&format!("{name}{headline}{bullet}"), lang) {
            eprintln!("no installed font prints {lang}; skipped");
            continue;
        }
        let layout = lay_out(&resume_in(lang, name, headline, bullet));
        assert_eq!(
            layout.report.unprintable_characters,
            Vec::<char>::new(),
            "{lang}"
        );
        let bytes = pdf(
            &layout.document,
            &rg_scene::Images::new(),
            &PdfOptions::default(),
        )
        .unwrap_or_else(|error| panic!("{lang} does not export: {error}"));
        assert!(bytes.starts_with(b"%PDF"));
        // The page uses a font found on the system.
        let fonts: Vec<_> = layout
            .document
            .pages
            .iter()
            .flat_map(|page| &page.items)
            .filter_map(|item| match item {
                rg_scene::Item::Text(run) if !run.font.is_bundled() => Some(run.font),
                _ => None,
            })
            .collect();
        assert!(!fonts.is_empty(), "{lang}");
    }
}

#[test]
fn an_emoji_is_named_by_the_layout_and_refused_by_the_pdf_writer_in_words() {
    let layout = lay_out(&resume_in(
        "en",
        "Alex \u{1F600} Morgan",
        "Engineer",
        "Shipped \u{1F680} the thing",
    ));
    assert_eq!(
        layout.report.unprintable_characters,
        ['\u{1F600}', '\u{1F680}']
    );
    assert_eq!(layout.report.unprintable_targets.len(), 2);
    let error = pdf(
        &layout.document,
        &rg_scene::Images::new(),
        &PdfOptions::default(),
    )
    .unwrap_err();
    assert_eq!(
        error,
        ExportError::Unprintable(vec!['\u{1F600}', '\u{1F680}'])
    );
    assert_eq!(
        error.to_string(),
        "these characters cannot be printed: \u{1F600}\u{1F680}"
    );
}

//! Derived views of a session, computed lazily and cached.
//!
//! Every view is keyed by the document revision, the open version, the open language and the
//! interface language (the page's hints and the check's findings are written in it), so a change
//! or a switch makes it stale and the next read computes it again; reading twice computes once.

use rg_check::{CheckReport, KeywordMatch, match_job};
use rg_layout::Layout;
use rg_model::{LangTag, NodeId, Resume, untranslated_fields};
use rg_scene::Images;

use crate::pipeline::{EditorAids, check_version, layout_version};
use crate::session::{Session, Shared};
use crate::views::{self, ComputeCounts, IncludedTree, Outline, StatusBar, Untranslated};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    revision: u64,
    version: NodeId,
    lang: LangTag,
    interface: &'static str,
}

#[derive(Debug)]
struct Cached<T> {
    key: Key,
    value: T,
}

/// The caches of one session.
#[derive(Debug, Default)]
pub(crate) struct Views {
    page: Option<Cached<Layout>>,
    /// What the editor added to the page when it was laid out.
    page_aids: EditorAids,
    /// The page as the exports see it, kept apart while the editor's page differs from it.
    exported: Option<Cached<Layout>>,
    check: Option<Cached<CheckReport>>,
    keywords: Option<Cached<Option<KeywordMatch>>>,
    scores: Option<Cached<Vec<(NodeId, u8)>>>,
}

/// What a page is laid out from besides the editor's aids.
struct PageInput<'a> {
    shared: &'a Shared,
    resume: &'a Resume,
    images: &'a Images,
    key: &'a Key,
}

/// The cached page, computed when missing or stale.
fn page_slot<'a>(
    slot: &'a mut Option<Cached<Layout>>,
    laid_out_for: &mut EditorAids,
    aids: &EditorAids,
    counts: &mut ComputeCounts,
    input: &PageInput<'_>,
) -> &'a Layout {
    let PageInput {
        shared,
        resume,
        images,
        key,
    } = *input;
    fresh(slot, key);
    if laid_out_for != aids {
        *slot = None;
    }
    let cached = slot.get_or_insert_with(|| {
        counts.layouts += 1;
        laid_out_for.clone_from(aids);
        Cached {
            key: key.clone(),
            value: layout_version(
                &shared.layouter,
                resume,
                &key.version,
                &key.lang,
                aids,
                images,
            ),
        }
    });
    &cached.value
}

fn fresh<T>(slot: &mut Option<Cached<T>>, key: &Key) {
    if slot.as_ref().is_some_and(|cached| cached.key != *key) {
        *slot = None;
    }
}

impl Session {
    fn view_key(&self) -> Key {
        Key {
            revision: self.document_revision,
            version: self.version.clone(),
            lang: self.lang.clone(),
            interface: rg_i18n::language(),
        }
    }

    fn aids(&self) -> EditorAids {
        EditorAids {
            editing: self.editing.clone(),
            placeholders: self.placeholders,
        }
    }

    /// The laid-out page of the open version in the open language, with its design applied
    /// (theme, accent, density, font, fit to one page), and the facts about it: pages, words,
    /// whether fit to one page succeeded. This is the page the editor shows: an empty field
    /// has a hint (when [`Session::set_placeholders`] asked for them) and the field being
    /// edited keeps its line. What is exported is [`Session::exported_page`].
    pub fn page(&mut self) -> &Layout {
        let key = self.view_key();
        let aids = self.aids();
        let images = self.page_images();
        page_slot(
            &mut self.views.page,
            &mut self.views.page_aids,
            &aids,
            &mut self.counts,
            &PageInput {
                shared: &self.shared,
                resume: &self.resume,
                images: &images,
                key: &key,
            },
        )
    }

    /// Asks for a hint in every empty field of the editor's page. The exports, the checks and
    /// the status bar are not affected.
    pub fn set_placeholders(&mut self, placeholders: bool) {
        self.placeholders = placeholders;
    }

    /// The page as the PDF, the plain text, the check and the status bar see it: no hints and
    /// no line kept for the field being edited. It is the editor's page itself while the
    /// editor adds nothing.
    pub fn exported_page(&mut self) -> &Layout {
        let key = self.view_key();
        let aids = self.aids();
        let images = self.page_images();
        let input = PageInput {
            shared: &self.shared,
            resume: &self.resume,
            images: &images,
            key: &key,
        };
        if aids == EditorAids::default() {
            return page_slot(
                &mut self.views.page,
                &mut self.views.page_aids,
                &aids,
                &mut self.counts,
                &input,
            );
        }
        page_slot(
            &mut self.views.exported,
            &mut EditorAids::default(),
            &EditorAids::default(),
            &mut self.counts,
            &input,
        )
    }

    /// The screening check of the open version, with the page-count and overflow hints that the
    /// layout adds.
    pub fn check(&mut self) -> &CheckReport {
        let key = self.view_key();
        fresh(&mut self.views.check, &key);
        let cached = if let Some(cached) = self.views.check.take() {
            cached
        } else {
            let layout = self.exported_page().report.clone();
            let now = self.shared.clock.now();
            self.counts.checks += 1;
            Cached {
                value: check_version(&self.resume, &key.version, &key.lang, now, &layout),
                key,
            }
        };
        &self.views.check.insert(cached).value
    }

    /// Which keywords of the version's job post the version has, only has hidden, or lacks.
    /// `None` when the version has no job post.
    pub fn keyword_match(&mut self) -> Option<&KeywordMatch> {
        let key = self.view_key();
        fresh(&mut self.views.keywords, &key);
        let counts = &mut self.counts;
        let cached = self.views.keywords.get_or_insert_with(|| {
            let job = self
                .resume
                .version(&key.version)
                .and_then(|v| v.job.as_ref())
                .filter(|job| !job.text.trim().is_empty());
            let value = job.map(|job| {
                counts.keyword_matches += 1;
                match_job(&job.text, &self.resume, &key.version, &key.lang)
            });
            Cached { key, value }
        });
        cached.value.as_ref()
    }

    /// The outline: contacts, sections with their counts and hidden marks, versions with their
    /// screening scores. Scores come from the same layout and check as everywhere else, in the
    /// open language, and are computed once per document revision.
    pub fn outline(&mut self) -> Outline {
        let key = self.view_key();
        let score_key = Key {
            version: NodeId::header(),
            ..key.clone()
        };
        fresh(&mut self.views.scores, &score_key);
        if self.views.scores.is_none() {
            let open_score = self.check().score;
            let images = self.page_images();
            let now = self.shared.clock.now();
            let scores = self
                .resume
                .versions
                .iter()
                .map(|v| {
                    if v.id == key.version {
                        return (v.id.clone(), open_score);
                    }
                    self.counts.layouts += 1;
                    self.counts.checks += 1;
                    let layout = layout_version(
                        &self.shared.layouter,
                        &self.resume,
                        &v.id,
                        &key.lang,
                        &EditorAids::default(),
                        &images,
                    );
                    let report = check_version(&self.resume, &v.id, &key.lang, now, &layout.report);
                    (v.id.clone(), report.score)
                })
                .collect();
            self.views.scores = Some(Cached {
                key: score_key,
                value: scores,
            });
        }
        let scores = self
            .views
            .scores
            .as_ref()
            .map_or_default(|cached| cached.value.as_slice());
        views::outline(&self.resume, &key.version, &key.lang, scores)
    }

    /// "What's included": the sections, entries, bullets and skill groups of the open version
    /// with their ticks and the "26 of 29" counts.
    pub fn included_tree(&self) -> IncludedTree {
        views::included_tree(&self.resume, &self.version, &self.lang)
    }

    /// The texts the open language lacks, for the banner; `None` for the main language and
    /// when nothing is missing.
    pub fn untranslated(&self) -> Option<Untranslated> {
        if self.lang == self.resume.languages.primary {
            return None;
        }
        let fields = untranslated_fields(&self.resume, &self.version, &self.lang);
        (!fields.is_empty()).then(|| Untranslated {
            language: self.lang.clone(),
            fields,
        })
    }

    /// The status bar: save status, pages, words, screening score.
    pub fn status_bar(&mut self) -> StatusBar {
        let (pages, words) = {
            let report = &self.exported_page().report;
            (report.pages, report.words)
        };
        let screening_score = self.check().score;
        StatusBar {
            save: self.save_status(),
            pages,
            words,
            screening_score,
        }
    }
}

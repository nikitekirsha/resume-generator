//! "Fit to the job": untick the bullets that carry none of the job's keywords.

use rg_model::{NodeId, Op, Resume, SectionBody};

use crate::content::{effective_text, version_or_default};
use crate::keywords::KeywordMatch;
use crate::vocabulary::vocabulary;
use rg_model::{FieldKind, FieldRef};

/// The ops that untick the bullets of `version` that contain none of the job's keywords
/// (`job` is the result of [`match_job`](crate::match_job); ignored keywords do not count).
///
/// Every entry keeps at least one bullet: when none of an entry's bullets has a keyword, its
/// first bullet stays. Entries with one bullet are left alone, and so is everything when the job
/// has no keywords or the version is unknown. Bullets that are already hidden are not touched.
/// The caller applies the ops as one undo group; their number is the "6 points unticked" of the
/// toast.
pub fn fit_to_job(resume: &Resume, version: &NodeId, job: &KeywordMatch) -> Vec<Op> {
    let keywords = job.terms();
    if keywords.is_empty() || resume.version(version).is_none() {
        return Vec::new();
    }
    let version_data = version_or_default(resume, version);
    let primary = &resume.languages.primary;
    let vocabulary = vocabulary();
    let mut ops = Vec::new();
    // What the version or the post's language leaves out is not on the page to begin with.
    let shown =
        |id: &NodeId| !version_data.excluded.contains(id) && !resume.languages.hides(&job.lang, id);
    for section in resume.sections.iter().filter(|s| shown(&s.id)) {
        let SectionBody::Entries(entries) = &section.body else {
            continue;
        };
        for entry in entries.iter().filter(|e| shown(&e.id)) {
            let kept: Vec<_> = entry
                .bullets
                .iter()
                .filter(|b| shown(&b.id))
                .map(|bullet| {
                    let field = FieldRef::new(bullet.id.clone(), FieldKind::Bullet);
                    let text =
                        effective_text(&version_data, &field, &bullet.text, &job.lang, primary);
                    let has_keyword = vocabulary
                        .find(&text)
                        .iter()
                        .any(|found| keywords.contains(&found.term));
                    (bullet, has_keyword)
                })
                .collect();
            let any_keyword = kept.iter().any(|(_, has)| *has);
            ops.extend(
                kept.iter()
                    .enumerate()
                    .filter(|(index, (_, has))| !has && (any_keyword || *index > 0))
                    .map(|(_, (bullet, _))| Op::SetIncluded {
                        version: version.clone(),
                        node: bullet.id.clone(),
                        included: false,
                    }),
            );
        }
    }
    ops
}

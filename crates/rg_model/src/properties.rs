//! Property tests: ops on the fixture keep the document valid, and history undoes and redoes
//! them exactly.

use proptest::prelude::*;

use crate::field::{FieldKind, FieldRef};
use crate::history::History;
use crate::id::{IdSource, SeededIds};
use crate::node::{NodeData, NodeKind, ParentRef};
use crate::op::{NodeValue, Op, TextScope, apply};
use crate::resume::Resume;
use crate::section::{Bullet, ItemsDisplay};
use crate::styled_text::StyledText;
use crate::testing::{fixture, lang};
use crate::text::Text;
use crate::validate::validate;
use crate::version::{Density, Version, VersionPatch};

/// One random choice: which kind of op, and three numbers that pick its operands.
type Pick = (u8, u32, u32, u32);

fn choose<T>(items: &[T], n: u32) -> Option<&T> {
    if items.is_empty() {
        None
    } else {
        items.get(n as usize % items.len())
    }
}

/// A text for `field`, partly bold and linked where the field takes styles.
fn random_text(field: FieldKind, n: u32) -> StyledText {
    let mut text = StyledText::from(format!("text {n}"));
    if field.is_styled() {
        let end = text.len();
        text.set_bold(&(0..n as usize % end), true);
        text.set_link(
            &(n as usize % 4..end),
            n.is_multiple_of(2).then_some("alex.dev"),
        );
    }
    text
}

/// Builds a valid op from the current document, or `None` when the choice has no operand.
#[allow(clippy::too_many_lines)] // one arm per kind of op
fn op_from(resume: &Resume, ids: &mut SeededIds, (kind, a, b, c): Pick) -> Option<Op> {
    let nodes = resume.nodes();
    let of_kind = |k: NodeKind| -> Vec<_> {
        nodes
            .iter()
            .filter(|(_, nk)| *nk == k)
            .map(|(id, _)| id.clone())
            .collect()
    };
    let languages: Vec<_> = resume.languages.all().cloned().collect();
    let texts = resume.texts();
    Some(match kind % 17 {
        0 | 1 => {
            let (field, _) = choose(&texts, a)?;
            let language = choose(&languages, b)?.clone();
            let value = (c % 4 != 0).then(|| random_text(field.field, c));
            Op::SetText {
                field: field.clone(),
                lang: language,
                scope: TextScope::Shared,
                value,
            }
        }
        2 => {
            let versions = of_kind(NodeKind::Version);
            let version = choose(&versions, a)?.clone();
            let (field, _) = choose(&texts, b)?;
            let language = choose(&languages, c)?.clone();
            let value = (c % 3 != 0).then(|| random_text(field.field, c));
            Op::SetText {
                field: field.clone(),
                lang: language,
                scope: TextScope::Version(version),
                value,
            }
        }
        3 => {
            let entries = of_kind(NodeKind::Entry);
            let entry = choose(&entries, a)?.clone();
            let index = b as usize % (entry_bullets(resume, &entry) + 1);
            let bullet = Bullet {
                id: ids.next_id(),
                text: Text::of(&resume.languages.primary, "new bullet"),
            };
            Op::Insert {
                parent: ParentRef::EntryBullets { entry },
                index,
                node: NodeData::Bullet(bullet),
            }
        }
        4 => {
            let removable: Vec<_> = nodes
                .iter()
                .filter(|(_, k)| !matches!(k, NodeKind::Resume | NodeKind::Version))
                .map(|(id, _)| id.clone())
                .collect();
            Op::Remove {
                node: choose(&removable, a)?.clone(),
            }
        }
        5 => {
            let bullets = of_kind(NodeKind::Bullet);
            let entries = of_kind(NodeKind::Entry);
            let entry = choose(&entries, b)?.clone();
            let len = entry_bullets(resume, &entry);
            let moving = choose(&bullets, a)?.clone();
            let own = entry_has_bullet(resume, &entry, &moving);
            let max = if own { len - 1 } else { len };
            Op::Move {
                node: moving,
                parent: ParentRef::EntryBullets { entry },
                index: c as usize % (max + 1),
            }
        }
        6 => {
            let sections = of_kind(NodeKind::Section);
            let moving = choose(&sections, a)?.clone();
            Op::Move {
                node: moving,
                parent: ParentRef::Sections,
                index: b as usize % resume.sections.len(),
            }
        }
        7 => {
            let versions = of_kind(NodeKind::Version);
            let includable: Vec<_> = nodes
                .iter()
                .filter(|(_, k)| k.is_includable())
                .map(|(id, _)| id.clone())
                .collect();
            Op::SetIncluded {
                version: choose(&versions, a)?.clone(),
                node: choose(&includable, b)?.clone(),
                included: c % 2 == 0,
            }
        }
        8 => {
            let versions = of_kind(NodeKind::Version);
            let patch = VersionPatch {
                name: Some(format!("v{a}")),
                density: Some(if b % 2 == 0 {
                    Density::Compact
                } else {
                    Density::Regular
                }),
                fit_to_one_page: Some(c % 2 == 0),
                ..VersionPatch::default()
            };
            Op::SetVersion {
                version: choose(&versions, a)?.clone(),
                patch,
            }
        }
        9 => Op::CreateVersion {
            version: Version::new(ids.next_id(), "new"),
            index: a as usize % (resume.versions.len() + 1),
        },
        10 => {
            let versions = of_kind(NodeKind::Version);
            Op::RemoveVersion {
                version: choose(&versions, a)?.clone(),
            }
        }
        11 => {
            let candidates: Vec<_> = ["fr", "es", "pt-BR", "it"]
                .into_iter()
                .map(lang)
                .filter(|l| !resume.languages.contains(l))
                .collect();
            Op::AddLanguage {
                lang: choose(&candidates, a)?.clone(),
                index: None,
            }
        }
        12 => {
            let others = &resume.languages.others;
            if b % 2 == 0 {
                Op::RemoveLanguage {
                    lang: choose(others, a)?.clone(),
                }
            } else {
                Op::SetPrimaryLanguage {
                    lang: choose(others, a)?.clone(),
                }
            }
        }
        14 => {
            let includable: Vec<_> = nodes
                .iter()
                .filter(|(_, k)| k.is_includable())
                .map(|(id, _)| id.clone())
                .collect();
            Op::SetShownInLanguage {
                lang: choose(&languages, a)?.clone(),
                node: choose(&includable, b)?.clone(),
                shown: c % 3 == 0,
            }
        }
        13 => {
            let versions = of_kind(NodeKind::Version);
            Op::MoveVersion {
                version: choose(&versions, a)?.clone(),
                index: b as usize % resume.versions.len(),
            }
        }
        15 => {
            let entries = of_kind(NodeKind::Entry);
            Op::SetValue {
                node: choose(&entries, a)?.clone(),
                value: NodeValue::OwnEntryLink {
                    lang: choose(&languages, b)?.clone(),
                    link: (c % 3 != 0).then(|| format!("alex.dev/{c}")),
                },
            }
        }
        _ => {
            let sections = of_kind(NodeKind::Section);
            let node = choose(&sections, a)?.clone();
            let display = if b % 2 == 0 {
                ItemsDisplay::AsBullets
            } else {
                ItemsDisplay::InRow
            };
            Op::SetValue {
                node,
                value: NodeValue::ItemsDisplay(display),
            }
        }
    })
}

fn entry_bullets(resume: &Resume, entry: &crate::id::NodeId) -> usize {
    resume
        .texts()
        .iter()
        .filter(|(f, _)| f.field == FieldKind::Bullet)
        .filter(|(f, _)| entry_has_bullet(resume, entry, &f.node))
        .count()
}

fn entry_has_bullet(
    resume: &Resume,
    entry: &crate::id::NodeId,
    bullet: &crate::id::NodeId,
) -> bool {
    use crate::section::SectionBody;
    resume.sections.iter().any(|s| match &s.body {
        SectionBody::Entries(entries) => entries
            .iter()
            .any(|e| &e.id == entry && e.bullets.iter().any(|b| &b.id == bullet)),
        _ => false,
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn undoing_every_group_restores_the_fixture_and_redoing_restores_the_result(
        picks in proptest::collection::vec(any::<Pick>(), 1..40)
    ) {
        let original = fixture();
        let mut resume = original.clone();
        let mut history = History::new();
        let mut ids = SeededIds::new(4242);
        let mut applied = 0;
        for pick in picks {
            let Some(op) = op_from(&resume, &mut ids, pick) else { continue };
            let result = history.apply_group(&mut resume, "step".into(), vec![op.clone()], None);
            prop_assert!(result.is_ok(), "{op:?}: {result:?}");
            prop_assert_eq!(validate(&resume), vec![], "after {:?}", op);
            applied += 1;
        }
        let final_state = resume.clone();
        for _ in 0..applied {
            let label = history.undo(&mut resume).unwrap();
            prop_assert_eq!(label.as_deref(), Some("step"));
        }
        prop_assert_eq!(&resume, &original);
        prop_assert_eq!(history.undo(&mut resume).unwrap(), None);
        for _ in 0..applied {
            let label = history.redo(&mut resume).unwrap();
            prop_assert_eq!(label.as_deref(), Some("step"));
        }
        prop_assert_eq!(&resume, &final_state);
    }

    #[test]
    fn every_op_applied_alone_is_undone_exactly_by_its_inverse(pick in any::<Pick>()) {
        let original = fixture();
        let mut resume = original.clone();
        let mut ids = SeededIds::new(9);
        if let Some(op) = op_from(&resume, &mut ids, pick) {
            let inverse = apply(&mut resume, op).unwrap();
            apply(&mut resume, inverse).unwrap();
            prop_assert_eq!(&resume, &original);
        }
    }
}

#[test]
fn field_refs_of_the_fixture_all_resolve() {
    let resume = fixture();
    for (field, _) in resume.texts() {
        let FieldRef { node, field: kind } = &field;
        let location = resume.locate(node).unwrap();
        assert!(resume.has_text(location, *kind), "{field}");
    }
}

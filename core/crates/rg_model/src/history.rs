//! Undo and redo of groups of ops.

use crate::error::OpError;
use crate::field::FieldRef;
use crate::lang::LangTag;
use crate::op::{Op, TextScope, apply_all};
use crate::resume::Resume;

/// Groups with the same key, applied one after another, form one undo step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalesceKey(String);

impl CoalesceKey {
    /// A key from any string.
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The key of typing in one text: same field, language and scope.
    pub fn for_text(field: &FieldRef, lang: &LangTag, scope: &TextScope) -> Self {
        Self(match scope {
            TextScope::Shared => format!("text:{field}:{lang}"),
            TextScope::Version(version) => format!("text:{field}:{lang}:{version}"),
        })
    }
}

/// A step on a stack: the ops that revert (or redo) it.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    label: String,
    ops: Vec<Op>,
}

/// The undo and redo stacks of one open resume.
#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    last_key: Option<CoalesceKey>,
}

impl History {
    /// An empty history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `ops` all or nothing (the document is unchanged on error) as one undo step.
    /// A group with the same `coalesce` key as the previous group joins its step. Clears redo.
    pub fn apply_group(
        &mut self,
        resume: &mut Resume,
        label: String,
        ops: Vec<Op>,
        coalesce: Option<CoalesceKey>,
    ) -> Result<(), OpError> {
        let mut reverts = apply_all(resume, ops)?;
        self.redo.clear();
        let joins = coalesce.is_some() && coalesce == self.last_key;
        match self.undo.last_mut() {
            Some(step) if joins => {
                reverts.append(&mut step.ops);
                step.ops = reverts;
            }
            _ => self.undo.push(Step {
                label,
                ops: reverts,
            }),
        }
        self.last_key = coalesce;
        Ok(())
    }

    /// Reverts the last step and returns its label; `None` when there is nothing to undo.
    pub fn undo(&mut self, resume: &mut Resume) -> Result<Option<String>, OpError> {
        self.last_key = None;
        let Some(step) = self.undo.pop() else {
            return Ok(None);
        };
        match apply_all(resume, step.ops.clone()) {
            Ok(ops) => {
                let label = step.label.clone();
                self.redo.push(Step {
                    label: step.label,
                    ops,
                });
                Ok(Some(label))
            }
            Err(error) => {
                self.undo.push(step);
                Err(error)
            }
        }
    }

    /// Reapplies the last undone step and returns its label.
    pub fn redo(&mut self, resume: &mut Resume) -> Result<Option<String>, OpError> {
        self.last_key = None;
        let Some(step) = self.redo.pop() else {
            return Ok(None);
        };
        match apply_all(resume, step.ops.clone()) {
            Ok(ops) => {
                let label = step.label.clone();
                self.undo.push(Step {
                    label: step.label,
                    ops,
                });
                Ok(Some(label))
            }
            Err(error) => {
                self.redo.push(step);
                Err(error)
            }
        }
    }

    /// Label of the step `undo` would revert.
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    /// Label of the step `redo` would reapply.
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::field::FieldKind;
    use crate::node::{NodeData, ParentRef};
    use crate::testing::{fixture, job, lang, new_bullet};

    fn typing(resume: &Resume, text: &str) -> (Vec<Op>, CoalesceKey) {
        let field = FieldRef::new(
            job(resume, "Clinic Labs").bullets[0].id.clone(),
            FieldKind::Bullet,
        );
        let key = CoalesceKey::for_text(&field, &lang("en"), &TextScope::Shared);
        let op = Op::SetText {
            field,
            lang: lang("en"),
            scope: TextScope::Shared,
            value: Some(text.to_owned()),
        };
        (vec![op], key)
    }

    fn first_bullet(resume: &Resume) -> String {
        job(resume, "Clinic Labs").bullets[0]
            .text
            .get(&lang("en"))
            .unwrap()
            .to_owned()
    }

    #[test]
    fn groups_with_the_same_key_merge_into_one_undo_step() {
        let original = fixture();
        let mut resume = original.clone();
        let mut history = History::new();
        for text in ["H", "He", "Hel"] {
            let (ops, key) = typing(&resume, text);
            history
                .apply_group(&mut resume, "Typing".into(), ops, Some(key))
                .unwrap();
        }
        assert_eq!(first_bullet(&resume), "Hel");
        assert_eq!(
            history.undo(&mut resume).unwrap().as_deref(),
            Some("Typing")
        );
        assert_eq!(resume, original);
        assert_eq!(history.undo(&mut resume).unwrap(), None);
        history.redo(&mut resume).unwrap();
        assert_eq!(first_bullet(&resume), "Hel");
    }

    #[test]
    fn groups_with_different_keys_or_none_stay_separate_steps() {
        let mut resume = fixture();
        let mut history = History::new();
        let (ops, key) = typing(&resume, "A");
        history
            .apply_group(&mut resume, "First".into(), ops, Some(key))
            .unwrap();
        let (ops, _) = typing(&resume, "B");
        history
            .apply_group(
                &mut resume,
                "Second".into(),
                ops,
                Some(CoalesceKey::new("other")),
            )
            .unwrap();
        let (ops, _) = typing(&resume, "C");
        history
            .apply_group(&mut resume, "Third".into(), ops, None)
            .unwrap();
        let (ops, _) = typing(&resume, "D");
        history
            .apply_group(&mut resume, "Fourth".into(), ops, None)
            .unwrap();
        let labels: Vec<_> = std::iter::from_fn(|| history.undo(&mut resume).unwrap()).collect();
        assert_eq!(labels, ["Fourth", "Third", "Second", "First"]);
    }

    #[test]
    fn typing_after_an_undo_starts_a_new_step() {
        let mut resume = fixture();
        let mut history = History::new();
        let (ops, key) = typing(&resume, "A");
        history
            .apply_group(&mut resume, "Typing".into(), ops, Some(key.clone()))
            .unwrap();
        let (ops, _) = typing(&resume, "B");
        history
            .apply_group(
                &mut resume,
                "Other".into(),
                ops,
                Some(CoalesceKey::new("x")),
            )
            .unwrap();
        history.undo(&mut resume).unwrap();
        let (ops, _) = typing(&resume, "C");
        history
            .apply_group(&mut resume, "Typing again".into(), ops, Some(key))
            .unwrap();
        assert_eq!(history.undo_label(), Some("Typing again"));
        history.undo(&mut resume).unwrap();
        assert_eq!(history.undo_label(), Some("Typing"));
    }

    #[test]
    fn a_group_that_fails_leaves_the_document_and_history_unchanged() {
        let original = fixture();
        let mut resume = original.clone();
        let mut history = History::new();
        let clinic = job(&resume, "Clinic Labs").id.clone();
        let good = Op::Insert {
            parent: ParentRef::EntryBullets { entry: clinic },
            index: 0,
            node: NodeData::Bullet(new_bullet("new")),
        };
        let bad = Op::Remove {
            node: crate::id::NodeId::parse("aaaaaaaaaa").unwrap(),
        };
        let result = history.apply_group(&mut resume, "Group".into(), vec![good, bad], None);
        assert!(matches!(result, Err(OpError::UnknownNode(_))));
        assert_eq!(resume, original);
        assert_eq!(history.undo_label(), None);
    }

    #[test]
    fn a_new_group_clears_redo() {
        let mut resume = fixture();
        let mut history = History::new();
        let (ops, _) = typing(&resume, "A");
        history
            .apply_group(&mut resume, "One".into(), ops, None)
            .unwrap();
        history.undo(&mut resume).unwrap();
        assert_eq!(history.redo_label(), Some("One"));
        let (ops, _) = typing(&resume, "B");
        history
            .apply_group(&mut resume, "Two".into(), ops, None)
            .unwrap();
        assert_eq!(history.redo_label(), None);
        assert_eq!(history.redo(&mut resume).unwrap(), None);
        assert_eq!(first_bullet(&resume), "B");
    }

    #[test]
    fn undo_and_redo_return_the_label_of_the_step() {
        let original = fixture();
        let mut resume = original.clone();
        let mut history = History::new();
        assert_eq!(history.undo(&mut resume).unwrap(), None);
        let (ops, _) = typing(&resume, "A");
        history
            .apply_group(&mut resume, "Edit bullet".into(), ops, None)
            .unwrap();
        let edited = resume.clone();
        assert_eq!(
            history.undo(&mut resume).unwrap().as_deref(),
            Some("Edit bullet")
        );
        assert_eq!(resume, original);
        assert_eq!(
            history.redo(&mut resume).unwrap().as_deref(),
            Some("Edit bullet")
        );
        assert_eq!(resume, edited);
    }

    #[test]
    fn a_multi_op_group_is_undone_in_one_step() {
        let original = fixture();
        let mut resume = original.clone();
        let mut history = History::new();
        let clinic = job(&resume, "Clinic Labs").id.clone();
        let bullet = |n: &str| {
            NodeData::Bullet(crate::section::Bullet {
                id: crate::id::NodeId::parse(&format!("{n}{n}{n}{n}{n}{n}{n}{n}{n}{n}")).unwrap(),
                text: crate::text::Text::new(),
            })
        };
        let ops = ["a", "b"]
            .map(|n| Op::Insert {
                parent: ParentRef::EntryBullets {
                    entry: clinic.clone(),
                },
                index: 0,
                node: bullet(n),
            })
            .to_vec();
        history
            .apply_group(&mut resume, "Add two".into(), ops, None)
            .unwrap();
        assert_eq!(job(&resume, "Clinic Labs").bullets.len(), 4);
        history.undo(&mut resume).unwrap();
        assert_eq!(resume, original);
    }
}

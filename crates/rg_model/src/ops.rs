//! Helpers that build groups of ops for product rules.

use crate::id::NodeId;
use crate::node::{NodeData, ParentRef};
use crate::op::Op;
use crate::resume::Resume;

/// The ops that add `node` while the version `active` is open: the insert, then hiding the node in
/// every other version, so the new content appears in the open version only. Content inside the
/// node is hidden with it. Nodes that versions cannot hide (skills, keywords, language items,
/// list items) are inserted as they are; they follow their parent.
pub fn insert_in_version(
    resume: &Resume,
    active: &NodeId,
    parent: ParentRef,
    index: usize,
    node: NodeData,
) -> Vec<Op> {
    let id = node.id().clone();
    let hide = node.kind().is_includable();
    let mut ops = vec![Op::Insert {
        parent,
        index,
        node,
    }];
    if hide {
        ops.extend(
            resume
                .versions
                .iter()
                .filter(|v| &v.id != active)
                .map(|v| Op::SetIncluded {
                    version: v.id.clone(),
                    node: id.clone(),
                    included: false,
                }),
        );
    }
    ops
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::history::History;
    use crate::op::apply_all;
    use crate::section::{SectionKind, Skill};
    use crate::testing::{fixture, job, new_bullet, version_id};
    use crate::text::Text;
    use crate::validate::validate;

    #[test]
    fn a_node_added_in_a_version_is_hidden_in_every_other_version() {
        let mut resume = fixture();
        let startup = version_id(&resume, "Startup");
        let clinic = job(&resume, "Clinic Labs").id.clone();
        let bullet = new_bullet("Added while Startup was open");
        let id = bullet.id.clone();
        let ops = insert_in_version(
            &resume,
            &startup,
            ParentRef::EntryBullets { entry: clinic },
            0,
            NodeData::Bullet(bullet),
        );
        assert_eq!(ops.len(), 1 + 2);
        let mut history = History::new();
        history
            .apply_group(&mut resume, "Add bullet".into(), ops, None)
            .unwrap();
        for version in &resume.versions {
            assert_eq!(
                version.excluded.contains(&id),
                version.id != startup,
                "{}",
                version.name
            );
        }
        assert_eq!(validate(&resume), vec![]);
    }

    #[test]
    fn the_whole_group_is_undone_by_one_undo() {
        let original = fixture();
        let mut resume = original.clone();
        let senior = version_id(&resume, "Senior");
        let clinic = job(&resume, "Clinic Labs").id.clone();
        let ops = insert_in_version(
            &resume,
            &senior,
            ParentRef::EntryBullets { entry: clinic },
            0,
            NodeData::Bullet(new_bullet("x")),
        );
        let mut history = History::new();
        history
            .apply_group(&mut resume, "Add".into(), ops, None)
            .unwrap();
        history.undo(&mut resume).unwrap();
        assert_eq!(resume, original);
    }

    #[test]
    fn nodes_versions_cannot_hide_are_inserted_without_exclusions() {
        let resume = fixture();
        let group = match &crate::testing::section(&resume, SectionKind::Skills).body {
            crate::section::SectionBody::SkillGroups(g) => g[0].id.clone(),
            _ => unreachable!(),
        };
        let skill = Skill {
            id: crate::testing::new_id(),
            name: Text::new(),
        };
        let ops = insert_in_version(
            &resume,
            &version_id(&resume, "Senior"),
            ParentRef::GroupSkills { group },
            0,
            NodeData::Skill(skill),
        );
        assert_eq!(ops.len(), 1);
        let mut resume = resume;
        apply_all(&mut resume, ops).unwrap();
    }
}

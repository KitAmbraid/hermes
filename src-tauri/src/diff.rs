use std::collections::HashMap;

use serde::Serialize;

use crate::pack::{Objective, ObjectiveKind, Pack};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRef {
    pub stage: String,
    pub group: Option<String>,
    pub step: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepChange {
    pub before: StepRef,
    pub after: StepRef,
    pub target_before: Option<u32>,
    pub target_after: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackDiff {
    pub steps_added: Vec<StepRef>,
    pub steps_changed: Vec<StepChange>,
    pub steps_removed: Vec<StepRef>,
    pub stages_added: Vec<String>,
    pub stages_removed: Vec<String>,
    pub variants_added: Vec<String>,
    pub variants_removed: Vec<String>,
    pub locking_changed: Vec<String>,
    pub cosmetic_changed: bool,
}

impl PackDiff {
    pub fn affects_progress(&self) -> bool {
        !(self.steps_added.is_empty()
            && self.steps_changed.is_empty()
            && self.steps_removed.is_empty()
            && self.stages_added.is_empty()
            && self.stages_removed.is_empty()
            && self.variants_added.is_empty()
            && self.variants_removed.is_empty()
            && self.locking_changed.is_empty())
    }

    pub fn is_empty(&self) -> bool {
        !self.affects_progress() && !self.cosmetic_changed
    }
}

/// A step flattened out of a pack, keyed by (stage id, group id or "", objective id).
struct Step<'a> {
    key: (&'a str, &'a str, &'a str),
    reference: StepRef,
    objective: &'a Objective,
}

impl Step<'_> {
    fn effective_max(&self) -> u32 {
        match self.objective.kind {
            ObjectiveKind::Check => 1,
            _ => self.objective.target.unwrap_or(0),
        }
    }
}

fn steps(pack: &Pack) -> Vec<Step<'_>> {
    let mut out = Vec::new();
    for stage in &pack.stages {
        let stage_objectives = stage.objectives.iter().map(|o| (None, o));
        let group_objectives = stage
            .groups
            .iter()
            .flat_map(|g| g.objectives.iter().map(move |o| (Some(g), o)));
        for (group, objective) in stage_objectives.chain(group_objectives) {
            out.push(Step {
                key: (
                    &stage.id,
                    group.map_or("", |g| g.id.as_str()),
                    &objective.id,
                ),
                reference: StepRef {
                    stage: stage.name.clone(),
                    group: group.map(|g| g.name.clone()),
                    step: objective.name.clone(),
                },
                objective,
            });
        }
    }
    out
}

/// Whether any variant in both packs started or stopped skipping `stage_id`.
fn skipping_changed(old: &Pack, new: &Pack, stage_id: &str) -> bool {
    new.variants.iter().any(|n| {
        old.variants
            .iter()
            .find(|o| o.id == n.id)
            .is_some_and(|o| o.skips(stage_id) != n.skips(stage_id))
    })
}

pub fn diff_packs(old: &Pack, new: &Pack) -> PackDiff {
    let old_steps = steps(old);
    let new_steps = steps(new);
    let old_by_key: HashMap<_, _> = old_steps.iter().map(|s| (s.key, s)).collect();
    let new_by_key: HashMap<_, _> = new_steps.iter().map(|s| (s.key, s)).collect();

    let mut steps_added = Vec::new();
    let mut steps_changed = Vec::new();
    for step in &new_steps {
        match old_by_key.get(&step.key) {
            None => steps_added.push(step.reference.clone()),
            Some(before) => {
                let changed = before.objective.name != step.objective.name
                    || before.objective.kind != step.objective.kind
                    || before.effective_max() != step.effective_max();
                if changed {
                    steps_changed.push(StepChange {
                        before: before.reference.clone(),
                        after: step.reference.clone(),
                        target_before: Some(before.effective_max()),
                        target_after: Some(step.effective_max()),
                    });
                }
            }
        }
    }
    let steps_removed = old_steps
        .iter()
        .filter(|s| !new_by_key.contains_key(&s.key))
        .map(|s| s.reference.clone())
        .collect();

    let stages_added = new
        .stages
        .iter()
        .filter(|n| !old.stages.iter().any(|o| o.id == n.id))
        .map(|s| s.name.clone())
        .collect();
    let stages_removed = old
        .stages
        .iter()
        .filter(|o| !new.stages.iter().any(|n| n.id == o.id))
        .map(|s| s.name.clone())
        .collect();
    let locking_changed = new
        .stages
        .iter()
        .filter(|n| {
            old.stages.iter().find(|o| o.id == n.id).is_some_and(|o| {
                sorted(&o.requires) != sorted(&n.requires)
                    || o.ordered != n.ordered
                    || skipping_changed(old, new, &n.id)
            })
        })
        .map(|s| s.name.clone())
        .collect();
    let variants_added = new
        .variants
        .iter()
        .filter(|n| !old.variants.iter().any(|o| o.id == n.id))
        .map(|v| v.id.clone())
        .collect();
    let variants_removed = old
        .variants
        .iter()
        .filter(|o| !new.variants.iter().any(|n| n.id == o.id))
        .map(|v| v.id.clone())
        .collect();

    let mut diff = PackDiff {
        steps_added,
        steps_changed,
        steps_removed,
        stages_added,
        stages_removed,
        variants_added,
        variants_removed,
        locking_changed,
        cosmetic_changed: false,
    };
    diff.cosmetic_changed = !diff.affects_progress() && old != new;
    diff
}

fn sorted(ids: &[String]) -> Vec<&str> {
    let mut v: Vec<&str> = ids.iter().map(String::as_str).collect();
    v.sort_unstable();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{Group, PackType, Stage, Variant};

    fn obj(id: &str, kind: ObjectiveKind, name: &str, target: Option<u32>) -> Objective {
        Objective {
            id: id.into(),
            kind,
            name: name.into(),
            target,
            source: None,
            note: None,
            costs: vec![],
        }
    }

    fn check(id: &str, name: &str) -> Objective {
        obj(id, ObjectiveKind::Check, name, None)
    }

    fn stage(id: &str, objectives: Vec<Objective>) -> Stage {
        Stage {
            id: id.into(),
            name: format!("Stage {id}"),
            objectives,
            groups: vec![],
            costs: vec![],
            requires: vec![],
            ordered: false,
        }
    }

    fn pack(stages: Vec<Stage>) -> Pack {
        Pack {
            pack: "p".into(),
            version: 1,
            name: "P".into(),
            game: "G".into(),
            source: None,
            pack_type: PackType::Variants,
            variants: vec![Variant {
                id: "v1".into(),
                skip_stages: vec![],
                attrs: HashMap::new(),
            }],
            stages,
        }
    }

    fn step_ref(stage: &str, group: Option<&str>, step: &str) -> StepRef {
        StepRef {
            stage: stage.into(),
            group: group.map(Into::into),
            step: step.into(),
        }
    }

    #[test]
    fn identical_packs_are_empty() {
        let p = pack(vec![stage("s1", vec![check("a", "A")])]);
        let d = diff_packs(&p, &p.clone());
        assert!(d.is_empty());
        assert!(!d.affects_progress());
        assert!(!d.cosmetic_changed);
    }

    #[test]
    fn added_removed_renamed_retargeted_steps() {
        let old = pack(vec![stage(
            "s1",
            vec![
                check("gone", "Gone"),
                check("rename", "Old name"),
                obj("count", ObjectiveKind::Counter, "Kill", Some(3)),
                check("same", "Same"),
            ],
        )]);
        let new = pack(vec![stage(
            "s1",
            vec![
                check("rename", "New name"),
                obj("count", ObjectiveKind::Counter, "Kill", Some(5)),
                check("same", "Same"),
                check("fresh", "Fresh"),
            ],
        )]);
        let d = diff_packs(&old, &new);
        assert_eq!(d.steps_added, vec![step_ref("Stage s1", None, "Fresh")]);
        assert_eq!(d.steps_removed, vec![step_ref("Stage s1", None, "Gone")]);
        assert_eq!(
            d.steps_changed,
            vec![
                StepChange {
                    before: step_ref("Stage s1", None, "Old name"),
                    after: step_ref("Stage s1", None, "New name"),
                    target_before: Some(1),
                    target_after: Some(1),
                },
                StepChange {
                    before: step_ref("Stage s1", None, "Kill"),
                    after: step_ref("Stage s1", None, "Kill"),
                    target_before: Some(3),
                    target_after: Some(5),
                },
            ]
        );
        assert!(d.affects_progress());
        assert!(!d.is_empty());
    }

    #[test]
    fn type_change_same_id_is_changed() {
        let old = pack(vec![stage("s1", vec![check("a", "A")])]);
        let new = pack(vec![stage(
            "s1",
            vec![obj("a", ObjectiveKind::Counter, "A", Some(3))],
        )]);
        let d = diff_packs(&old, &new);
        assert_eq!(d.steps_changed.len(), 1);
        assert_eq!(d.steps_changed[0].target_before, Some(1));
        assert_eq!(d.steps_changed[0].target_after, Some(3));
        assert!(d.steps_added.is_empty() && d.steps_removed.is_empty());
    }

    #[test]
    fn moving_a_step_into_a_group_is_removed_plus_added() {
        let old = pack(vec![stage("s1", vec![check("a", "A")])]);
        let mut grouped = stage("s1", vec![]);
        grouped.groups = vec![Group {
            id: "g1".into(),
            name: "Group g1".into(),
            objectives: vec![check("a", "A")],
            costs: vec![],
        }];
        let new = pack(vec![grouped]);
        let d = diff_packs(&old, &new);
        assert_eq!(d.steps_removed, vec![step_ref("Stage s1", None, "A")]);
        assert_eq!(
            d.steps_added,
            vec![step_ref("Stage s1", Some("Group g1"), "A")]
        );
        assert!(d.steps_changed.is_empty());
    }

    #[test]
    fn requires_order_change_is_not_a_locking_change() {
        let mut old = pack(vec![
            stage("a", vec![]),
            stage("b", vec![]),
            stage("c", vec![]),
        ]);
        old.stages[2].requires = vec!["a".into(), "b".into()];
        let mut new = old.clone();
        new.stages[2].requires = vec!["b".into(), "a".into()];
        assert!(diff_packs(&old, &new).locking_changed.is_empty());
    }

    #[test]
    fn requires_or_ordered_change_is_locking_change() {
        let old = pack(vec![
            stage("s1", vec![]),
            stage("s2", vec![]),
            stage("s3", vec![]),
        ]);
        let mut new = old.clone();
        new.stages[1].requires = vec!["s1".into()];
        new.stages[2].ordered = true;
        let d = diff_packs(&old, &new);
        assert_eq!(
            d.locking_changed,
            vec!["Stage s2".to_string(), "Stage s3".to_string()]
        );
        assert!(d.affects_progress());
    }

    #[test]
    fn note_or_cost_edit_is_cosmetic_only() {
        let old = pack(vec![stage("s1", vec![check("a", "A")])]);
        let mut new = old.clone();
        new.stages[0].objectives[0].note = Some("hint".into());
        new.stages[0].costs = vec![crate::pack::Cost {
            currency: "gil".into(),
            qty: 5,
        }];
        let d = diff_packs(&old, &new);
        assert!(!d.affects_progress());
        assert!(d.cosmetic_changed);
        assert!(!d.is_empty());
    }

    #[test]
    fn skip_change_is_locking_change() {
        let old = pack(vec![
            stage("s1", vec![check("a", "A")]),
            stage("s2", vec![check("b", "B")]),
        ]);
        let mut new = old.clone();
        new.variants[0].skip_stages = vec!["s1".into()];
        let d = diff_packs(&old, &new);
        assert_eq!(d.locking_changed, vec!["Stage s1".to_string()]);
        assert!(d.affects_progress());

        // A new variant is reported as added, not compared.
        new.variants.push(Variant {
            id: "v2".into(),
            skip_stages: vec!["s2".into()],
            attrs: HashMap::new(),
        });
        let d = diff_packs(&old, &new);
        assert_eq!(d.locking_changed, vec!["Stage s1".to_string()]);

        // A new stage is reported as added, even when a variant skips it.
        new.stages.push(stage("s3", vec![check("c", "C")]));
        new.variants[0].skip_stages.push("s3".into());
        let d = diff_packs(&old, &new);
        assert_eq!(d.locking_changed, vec!["Stage s1".to_string()]);
        assert_eq!(d.stages_added, vec!["Stage s3".to_string()]);
    }

    #[test]
    fn variant_removed_and_stage_added() {
        let old = pack(vec![stage("s1", vec![check("a", "A")])]);
        let mut new = pack(vec![
            stage("s1", vec![check("a", "A")]),
            stage("s2", vec![check("b", "B")]),
        ]);
        new.variants = vec![Variant {
            id: "v2".into(),
            skip_stages: vec![],
            attrs: HashMap::new(),
        }];
        let d = diff_packs(&old, &new);
        assert_eq!(d.variants_removed, vec!["v1".to_string()]);
        assert_eq!(d.variants_added, vec!["v2".to_string()]);
        assert_eq!(d.stages_added, vec!["Stage s2".to_string()]);
        assert_eq!(d.steps_added, vec![step_ref("Stage s2", None, "B")]);
        assert!(d.stages_removed.is_empty());
    }
}

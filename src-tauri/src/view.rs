use crate::pack::{
    Cost, Objective, ObjectiveKind, Pack, PackType, Stage, Variant, resolve_template,
};
use serde::Serialize;
use std::collections::HashMap;

pub type ProgressMap = HashMap<(String, String, String, String), i64>;

/// A tracker's free-text notes, by stage id.
pub type Notes = HashMap<String, String>;

/// The groups open in a tracker, as `(variant_id, stage_id, group_id)`.
pub type OpenGroups = std::collections::HashSet<(String, String, String)>;

#[derive(Debug, Serialize, Clone)]
pub struct Fraction {
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CostLine {
    pub label: String,
    pub qty: u32,
}

/// Costs paid once for a whole stage (no group) or for one group of a stage.
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MaterialGroup {
    pub group_id: Option<String>,
    pub group_label: Option<String>,
    pub costs: Vec<CostLine>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveView {
    pub id: String,
    pub label: String,
    pub kind: ObjectiveKind,
    pub value: u32,
    pub target: Option<u32>,
    pub source: Option<String>,
    pub note: Option<String>,
    pub costs: Vec<CostLine>,
    pub group_id: Option<String>,
    pub group_label: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VariantStageProgress {
    pub variant_id: String,
    /// Locked until this variant has completed every stage in `requires`.
    pub locked: bool,
    /// Names of the required stages this variant hasn't completed, in
    /// `requires` order. Empty when unlocked.
    pub missing: Vec<String>,
    /// Some objective has a value above zero.
    pub started: bool,
    /// The variant skips this stage: no objectives, `0/0`, never locked.
    pub skipped: bool,
    pub progress: Fraction,
    pub objectives: Vec<ObjectiveView>,
    /// Ids of the groups the user left open for this variant, sorted.
    pub open_groups: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StageView {
    pub id: String,
    pub label: String,
    /// True when the stage is locked for every variant that doesn't skip it.
    pub locked: bool,
    pub per_variant: Vec<VariantStageProgress>,
    pub materials: Vec<MaterialGroup>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VariantSummary {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TrackerView {
    pub id: String,
    pub pack_id: String,
    pub pack_type: PackType,
    pub variants: Vec<VariantSummary>,
    pub stages: Vec<StageView>,
    /// Notes for stages in the pack; notes for stages it no longer has are left out.
    pub notes: Notes,
}

/// What a step is worth toward its stage's progress: 1 for a check, the
/// target for a counter.
fn objective_max(objective: &ObjectiveView) -> u32 {
    objective.target.unwrap_or(1)
}

fn cost_lines(costs: &[Cost]) -> Vec<CostLine> {
    costs
        .iter()
        .map(|c| CostLine {
            label: c.currency.clone(),
            qty: c.qty,
        })
        .collect()
}

fn build_materials(stage: &Stage) -> Vec<MaterialGroup> {
    let mut out = Vec::new();
    if !stage.costs.is_empty() {
        out.push(MaterialGroup {
            group_id: None,
            group_label: None,
            costs: cost_lines(&stage.costs),
        });
    }
    let groups = stage
        .objectives
        .iter()
        .filter(|o| o.kind == ObjectiveKind::Group);
    for group in groups.filter(|g| !g.costs.is_empty()) {
        out.push(MaterialGroup {
            group_id: Some(group.id.clone()),
            group_label: Some(group.name.clone()),
            costs: cost_lines(&group.costs),
        });
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_objective_view(
    objective: &Objective,
    variant: &Variant,
    variant_id: &str,
    stage_id: &str,
    group_id: Option<&str>,
    group_label: Option<&str>,
    progress: &ProgressMap,
) -> ObjectiveView {
    let label = resolve_template(&objective.name, &variant.attrs);
    let key = (
        variant_id.to_string(),
        stage_id.to_string(),
        group_id.unwrap_or("").to_string(),
        objective.id.clone(),
    );
    let max = match objective.kind {
        ObjectiveKind::Check => 1,
        _ => objective.target.unwrap_or(0),
    };
    // Stored progress may exceed a target lowered by a pack update; cap on display only.
    let value = (progress.get(&key).copied().unwrap_or(0).max(0) as u32).min(max);
    let target = match objective.kind {
        ObjectiveKind::Check | ObjectiveKind::Group => None,
        ObjectiveKind::Counter => objective.target,
    };

    ObjectiveView {
        id: objective.id.clone(),
        label,
        kind: objective.kind,
        value,
        target,
        source: objective
            .source
            .as_deref()
            .map(|s| resolve_template(s, &variant.attrs)),
        note: objective
            .note
            .as_deref()
            .map(|s| resolve_template(s, &variant.attrs)),
        costs: cost_lines(&objective.costs),
        group_id: group_id.map(|g| g.to_string()),
        group_label: group_label.map(|g| g.to_string()),
    }
}

fn flatten_objectives(
    stage: &Stage,
    variant: &Variant,
    variant_id: &str,
    progress: &ProgressMap,
) -> Vec<ObjectiveView> {
    stage
        .steps()
        .map(|(group, o)| {
            build_objective_view(
                o,
                variant,
                variant_id,
                &stage.id,
                group.map(|g| g.id.as_str()),
                group.map(|g| g.name.as_str()),
                progress,
            )
        })
        .collect()
}

// Stage order in a pack is assumed to be dependency order (a stage's
// `requires` always names an earlier stage), so a single forward pass
// can track which stages each variant has already completed. Locking is
// per variant: finishing Relic on BLM unlocks Zenith for BLM only.
pub fn build_tracker_view(
    tracker_id: &str,
    pack: &Pack,
    variant_ids: &[String],
    progress: &ProgressMap,
    notes: &Notes,
) -> TrackerView {
    let stage_name: HashMap<&str, &str> = pack
        .stages
        .iter()
        .map(|s| (s.id.as_str(), s.name.as_str()))
        .collect();
    let variant_by_id: HashMap<&str, &Variant> =
        pack.variants.iter().map(|v| (v.id.as_str(), v)).collect();

    let variants = variant_ids
        .iter()
        .filter_map(|id| {
            variant_by_id.get(id.as_str()).map(|v| VariantSummary {
                id: v.id.clone(),
                label: v.id.clone(),
            })
        })
        .collect();

    let mut completed: HashMap<&str, Vec<&str>> = HashMap::new();

    let stages = pack
        .stages
        .iter()
        .filter_map(|stage| {
            let per_variant: Vec<VariantStageProgress> = variant_ids
                .iter()
                .filter_map(|variant_id| {
                    let variant = variant_by_id.get(variant_id.as_str())?;
                    let done_stages = completed.entry(variant.id.as_str()).or_default();
                    let missing: Vec<String> = stage
                        .requires
                        .iter()
                        .filter(|req| !done_stages.contains(&req.as_str()))
                        .map(|req| {
                            stage_name
                                .get(req.as_str())
                                .unwrap_or(&req.as_str())
                                .to_string()
                        })
                        .collect();
                    let locked = !missing.is_empty();
                    // A skipped stage counts as done once its own requirement
                    // is, so the chain behaves as if the stage weren't there.
                    if variant.skips(&stage.id) {
                        if !locked {
                            done_stages.push(stage.id.as_str());
                        }
                        return Some(VariantStageProgress {
                            variant_id: variant_id.clone(),
                            locked: false,
                            missing: vec![],
                            started: false,
                            skipped: true,
                            progress: Fraction { done: 0, total: 0 },
                            objectives: vec![],
                            open_groups: vec![],
                        });
                    }
                    let objectives = flatten_objectives(stage, variant, variant_id, progress);
                    let done = objectives.iter().map(|o| o.value).sum::<u32>();
                    let total = objectives.iter().map(objective_max).sum::<u32>();
                    if !locked && done == total {
                        done_stages.push(stage.id.as_str());
                    }
                    let started = objectives.iter().any(|o| o.value > 0);
                    Some(VariantStageProgress {
                        variant_id: variant_id.clone(),
                        locked,
                        missing,
                        started,
                        skipped: false,
                        progress: Fraction { done, total },
                        objectives,
                        open_groups: vec![],
                    })
                })
                .collect();

            // Hidden when every selected variant skips it.
            if !per_variant.is_empty() && per_variant.iter().all(|p| p.skipped) {
                return None;
            }
            let mut playing = per_variant.iter().filter(|p| !p.skipped).peekable();
            let locked = playing.peek().is_some() && playing.all(|p| p.locked);

            Some(StageView {
                id: stage.id.clone(),
                label: stage.name.clone(),
                locked,
                per_variant,
                materials: build_materials(stage),
            })
        })
        .collect();

    TrackerView {
        id: tracker_id.to_string(),
        pack_id: pack.pack.clone(),
        pack_type: pack.pack_type,
        variants,
        stages,
        notes: notes
            .iter()
            .filter(|(id, _)| stage_name.contains_key(id.as_str()))
            .map(|(id, text)| (id.clone(), text.clone()))
            .collect(),
    }
}

/// Fills each cell's `open_groups` from what the tracker has saved.
pub fn apply_open_groups(view: &mut TrackerView, open: &OpenGroups) {
    for stage in &mut view.stages {
        for cell in &mut stage.per_variant {
            let mut ids: Vec<String> = open
                .iter()
                .filter(|(v, s, _)| *v == cell.variant_id && *s == stage.id)
                .map(|(_, _, g)| g.clone())
                .collect();
            ids.sort();
            cell.open_groups = ids;
        }
    }
}

/// Sum of every variant-stage cell's progress, matching the header's overall bar.
pub fn overall_progress(view: &TrackerView) -> Fraction {
    view.stages.iter().flat_map(|s| s.per_variant.iter()).fold(
        Fraction { done: 0, total: 0 },
        |acc, p| Fraction {
            done: acc.done + p.progress.done,
            total: acc.total + p.progress.total,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{Cost, Objective, ObjectiveKind, Pack, PackType, Stage, Variant};
    use std::collections::HashMap;

    fn two_stage_pack() -> Pack {
        Pack {
            pack: "test-pack".into(),
            version: 1,
            name: "Test".into(),
            game: "Test".into(),
            source: None,
            pack_type: PackType::Variants,
            variants: vec![
                Variant {
                    id: "PLD".into(),
                    skip_stages: vec![],
                    attrs: HashMap::new(),
                },
                Variant {
                    id: "WAR".into(),
                    skip_stages: vec![],
                    attrs: HashMap::new(),
                },
            ],
            stages: vec![
                Stage {
                    id: "stage_a".into(),
                    name: "Stage A".into(),
                    objectives: vec![Objective {
                        id: "obj_a".into(),
                        kind: ObjectiveKind::Check,
                        name: "Do the thing".into(),
                        target: None,
                        source: None,
                        note: None,
                        costs: vec![],
                        objectives: vec![],
                    }],
                    costs: vec![],
                    requires: vec![],
                    ordered: false,
                },
                Stage {
                    id: "stage_b".into(),
                    name: "Stage B".into(),
                    objectives: vec![Objective {
                        id: "obj_b".into(),
                        kind: ObjectiveKind::Counter,
                        name: "Count to 2".into(),
                        target: Some(2),
                        source: None,
                        note: None,
                        costs: vec![Cost {
                            currency: "tomestones".into(),
                            qty: 3,
                        }],
                        objectives: vec![],
                    }],
                    costs: vec![
                        Cost {
                            currency: "gil".into(),
                            qty: 2,
                        },
                        Cost {
                            currency: "poetics".into(),
                            qty: 50,
                        },
                    ],
                    requires: vec!["stage_a".into()],
                    ordered: false,
                },
            ],
        }
    }

    #[test]
    fn open_groups_land_on_their_own_cell() {
        let pack = two_stage_pack();
        let variant_ids = both();
        let mut view =
            build_tracker_view("t1", &pack, &variant_ids, &HashMap::new(), &Notes::new());
        let open: OpenGroups = [
            ("PLD".to_string(), "stage_a".to_string(), "g2".to_string()),
            ("PLD".to_string(), "stage_a".to_string(), "g1".to_string()),
            ("WAR".to_string(), "stage_b".to_string(), "g1".to_string()),
        ]
        .into_iter()
        .collect();
        apply_open_groups(&mut view, &open);
        assert_eq!(cell(&view, "stage_a", "PLD").open_groups, ["g1", "g2"]);
        assert!(cell(&view, "stage_a", "WAR").open_groups.is_empty());
        assert_eq!(cell(&view, "stage_b", "WAR").open_groups, ["g1"]);
    }

    #[test]
    fn steps_and_groups_keep_pack_order() {
        let pack = two_stage_pack();
        let step = |id: &str| Objective {
            id: id.into(),
            ..pack.stages[0].objectives[0].clone()
        };
        let mut stage = pack.stages[0].clone();
        stage.objectives = vec![
            step("a"),
            Objective {
                kind: ObjectiveKind::Group,
                name: "Book".into(),
                objectives: vec![step("b")],
                ..step("g")
            },
            step("c"),
        ];
        let views = flatten_objectives(&stage, &pack.variants[0], "A", &ProgressMap::new());
        let got: Vec<_> = views
            .iter()
            .map(|o| {
                (
                    o.id.as_str(),
                    o.group_id.as_deref(),
                    o.group_label.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("a", None, None),
                ("b", Some("g"), Some("Book")),
                ("c", None, None)
            ]
        );
    }

    #[test]
    fn second_stage_is_locked_until_the_first_is_complete_for_every_variant() {
        let pack = two_stage_pack();
        let variant_ids = vec!["PLD".to_string(), "WAR".to_string()];
        let empty = HashMap::new();

        let view = build_tracker_view("t1", &pack, &variant_ids, &empty, &Notes::new());
        assert!(!view.stages[0].locked);
        assert!(view.stages[1].locked);

        let mut progress = HashMap::new();
        progress.insert(
            (
                "PLD".to_string(),
                "stage_a".to_string(),
                "".to_string(),
                "obj_a".to_string(),
            ),
            1,
        );
        progress.insert(
            (
                "WAR".to_string(),
                "stage_a".to_string(),
                "".to_string(),
                "obj_a".to_string(),
            ),
            1,
        );

        let view = build_tracker_view("t1", &pack, &variant_ids, &progress, &Notes::new());
        assert!(!view.stages[1].locked);
    }

    #[test]
    fn finishing_a_stage_unlocks_the_next_one_for_that_variant_only() {
        let pack = two_stage_pack();
        let variant_ids = vec!["PLD".to_string(), "WAR".to_string()];
        let mut progress = HashMap::new();
        progress.insert(
            (
                "PLD".to_string(),
                "stage_a".to_string(),
                "".to_string(),
                "obj_a".to_string(),
            ),
            1,
        );

        let view = build_tracker_view("t1", &pack, &variant_ids, &progress, &Notes::new());
        let stage_b = &view.stages[1];
        let pld = stage_b
            .per_variant
            .iter()
            .find(|p| p.variant_id == "PLD")
            .unwrap();
        let war = stage_b
            .per_variant
            .iter()
            .find(|p| p.variant_id == "WAR")
            .unwrap();
        assert!(!pld.locked);
        assert!(war.locked);
        assert!(
            !stage_b.locked,
            "stage row is only locked when every variant is"
        );
    }

    fn both() -> Vec<String> {
        vec!["PLD".to_string(), "WAR".to_string()]
    }

    fn done(variant: &str, stage: &str, obj: &str) -> ((String, String, String, String), i64) {
        ((variant.into(), stage.into(), "".into(), obj.into()), 1)
    }

    fn cell<'a>(view: &'a TrackerView, stage: &str, variant: &str) -> &'a VariantStageProgress {
        view.stages
            .iter()
            .find(|s| s.id == stage)
            .unwrap()
            .per_variant
            .iter()
            .find(|p| p.variant_id == variant)
            .unwrap()
    }

    /// `two_stage_pack` plus `stage_c`, which requires `stage_b`.
    fn three_stage_pack() -> Pack {
        let mut pack = two_stage_pack();
        let mut c = pack.stages[0].clone();
        c.id = "stage_c".into();
        c.name = "Stage C".into();
        c.objectives[0].id = "obj_c".into();
        c.requires = vec!["stage_b".into()];
        pack.stages.push(c);
        pack
    }

    #[test]
    fn skipped_cell_is_empty_and_unlocks_the_next() {
        let mut pack = two_stage_pack();
        pack.variants[1].skip_stages = vec!["stage_a".into()];
        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &Notes::new());

        let war_a = cell(&view, "stage_a", "WAR");
        assert!(war_a.skipped);
        assert!(!war_a.locked);
        assert_eq!((war_a.progress.done, war_a.progress.total), (0, 0));
        assert!(war_a.objectives.is_empty());
        assert!(!cell(&view, "stage_b", "WAR").locked);
        assert!(cell(&view, "stage_b", "PLD").locked);
        assert!(!cell(&view, "stage_a", "PLD").skipped);
    }

    #[test]
    fn skipped_cell_ignores_saved_progress() {
        let mut pack = two_stage_pack();
        pack.variants[1].skip_stages = vec!["stage_a".into()];
        let progress = HashMap::from([done("WAR", "stage_a", "obj_a")]);

        let view = build_tracker_view("t1", &pack, &both(), &progress, &Notes::new());
        let war_a = cell(&view, "stage_a", "WAR");
        assert!(war_a.skipped);
        assert_eq!((war_a.progress.done, war_a.progress.total), (0, 0));

        pack.variants[1].skip_stages.clear();
        let view = build_tracker_view("t1", &pack, &both(), &progress, &Notes::new());
        let war_a = cell(&view, "stage_a", "WAR");
        assert!(!war_a.skipped);
        assert_eq!((war_a.progress.done, war_a.progress.total), (1, 1));
    }

    #[test]
    fn chain_of_skipped_stages_unlocks_the_next() {
        let mut pack = three_stage_pack();
        pack.variants[1].skip_stages = vec!["stage_a".into(), "stage_b".into()];
        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &Notes::new());
        assert!(!cell(&view, "stage_c", "WAR").locked);
    }

    #[test]
    fn skipped_middle_stage_waits_for_the_one_before() {
        let mut pack = three_stage_pack();
        pack.variants[1].skip_stages = vec!["stage_b".into()];

        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &Notes::new());
        assert!(cell(&view, "stage_c", "WAR").locked);

        let progress = HashMap::from([done("WAR", "stage_a", "obj_a")]);
        let view = build_tracker_view("t1", &pack, &both(), &progress, &Notes::new());
        assert!(!cell(&view, "stage_c", "WAR").locked);
    }

    #[test]
    fn row_locked_ignores_skipped_variants() {
        let mut pack = two_stage_pack();
        pack.variants[1].skip_stages = vec!["stage_b".into()];
        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &Notes::new());
        assert!(cell(&view, "stage_b", "PLD").locked);
        assert!(cell(&view, "stage_b", "WAR").skipped);
        assert!(view.stages[1].locked);
    }

    #[test]
    fn stage_skipped_by_every_variant_is_hidden() {
        let mut pack = two_stage_pack();
        pack.variants[1].skip_stages = vec!["stage_a".into()];
        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &Notes::new());
        assert_eq!(view.stages.len(), 2);

        pack.variants[0].skip_stages = vec!["stage_a".into()];
        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &Notes::new());
        assert_eq!(view.stages.len(), 1);
        assert_eq!(view.stages[0].id, "stage_b");
        assert!(!view.stages[0].locked);
        assert!(!cell(&view, "stage_b", "PLD").locked);
        assert!(!cell(&view, "stage_b", "WAR").locked);
    }

    #[test]
    fn skipped_cells_add_nothing_to_overall_progress() {
        let mut pack = two_stage_pack();
        pack.variants[1].skip_stages = vec!["stage_a".into()];
        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &Notes::new());
        let overall = overall_progress(&view);
        assert_eq!((overall.done, overall.total), (0, 5));
    }

    #[test]
    fn each_variant_gets_independent_progress_and_cost_lines() {
        let pack = two_stage_pack();
        let variant_ids = vec!["PLD".to_string(), "WAR".to_string()];
        let mut progress = HashMap::new();
        progress.insert(
            (
                "PLD".to_string(),
                "stage_b".to_string(),
                "".to_string(),
                "obj_b".to_string(),
            ),
            1,
        );

        let view = build_tracker_view("t1", &pack, &variant_ids, &progress, &Notes::new());
        let stage_b = &view.stages[1];

        let pld = stage_b
            .per_variant
            .iter()
            .find(|p| p.variant_id == "PLD")
            .unwrap();
        assert_eq!(pld.progress.done, 1); // a counter at 1 of 2 counts 1
        assert_eq!(pld.objectives[0].value, 1);
        assert_eq!(pld.objectives[0].costs[0].qty, 3);

        let war = stage_b
            .per_variant
            .iter()
            .find(|p| p.variant_id == "WAR")
            .unwrap();
        assert_eq!(war.objectives[0].value, 0);
    }

    #[test]
    fn cost_lines_show_currency_and_qty() {
        let pack = two_stage_pack();
        let variant_ids = vec!["PLD".to_string()];
        let view = build_tracker_view("t1", &pack, &variant_ids, &HashMap::new(), &Notes::new());

        let objective_cost = &view.stages[1].per_variant[0].objectives[0].costs[0];
        assert_eq!(
            (objective_cost.label.as_str(), objective_cost.qty),
            ("tomestones", 3)
        );

        assert!(view.stages[0].materials.is_empty());
        let materials = &view.stages[1].materials;
        assert_eq!(materials.len(), 1);
        assert!(materials[0].group_id.is_none());
        let lines: Vec<_> = materials[0]
            .costs
            .iter()
            .map(|c| (c.label.as_str(), c.qty))
            .collect();
        assert_eq!(lines, [("gil", 2), ("poetics", 50)]);
    }

    #[test]
    fn source_and_note_resolve_per_variant() {
        let mut pack = two_stage_pack();
        pack.variants[0].attrs.insert(
            "quests".into(),
            serde_json::json!({"c1": {"source": "Ul'dah - Mylla", "note": "Mylla (9.4, 12.0)"}}),
        );
        pack.stages[0].objectives[0].source = Some("{quests.c1.source}".into());
        pack.stages[0].objectives[0].note = Some("{quests.c1.note}".into());
        let ids = vec!["PLD".to_string(), "WAR".to_string()];
        let view = build_tracker_view("t1", &pack, &ids, &HashMap::new(), &Notes::new());

        let pld = &view.stages[0].per_variant[0].objectives[0];
        assert_eq!(pld.source.as_deref(), Some("Ul'dah - Mylla"));
        assert_eq!(pld.note.as_deref(), Some("Mylla (9.4, 12.0)"));
        let war = &view.stages[0].per_variant[1].objectives[0];
        assert_eq!(war.source.as_deref(), Some("{quests.c1.source}"));
        assert_eq!(war.note.as_deref(), Some("{quests.c1.note}"));
        let none = &view.stages[1].per_variant[0].objectives[0];
        assert_eq!(none.source, None);
        assert_eq!(none.note, None);
    }

    #[test]
    fn stored_value_above_target_is_capped() {
        let pack = two_stage_pack();
        let ids = vec!["PLD".to_string()];
        let mut progress = HashMap::new();
        progress.insert(
            (
                "PLD".to_string(),
                "stage_b".to_string(),
                "".to_string(),
                "obj_b".to_string(),
            ),
            5,
        );
        let view = build_tracker_view("t1", &pack, &ids, &progress, &Notes::new());
        let cell = &view.stages[1].per_variant[0];
        assert_eq!(cell.objectives[0].value, 2);
        assert_eq!(cell.progress.done, 2);
        assert_eq!(cell.progress.total, 2);
    }

    #[test]
    fn check_value_is_capped_at_one() {
        let pack = two_stage_pack();
        let ids = vec!["PLD".to_string()];
        let mut progress = HashMap::new();
        progress.insert(
            (
                "PLD".to_string(),
                "stage_a".to_string(),
                "".to_string(),
                "obj_a".to_string(),
            ),
            3,
        );
        let view = build_tracker_view("t1", &pack, &ids, &progress, &Notes::new());
        assert_eq!(view.stages[0].per_variant[0].objectives[0].value, 1);
    }

    #[test]
    fn overall_progress_sums_all_cells() {
        let pack = two_stage_pack();
        let ids = vec!["PLD".to_string(), "WAR".to_string()];
        let mut progress = HashMap::new();
        progress.insert(
            (
                "PLD".to_string(),
                "stage_a".to_string(),
                "".to_string(),
                "obj_a".to_string(),
            ),
            1,
        );
        let view = build_tracker_view("t1", &pack, &ids, &progress, &Notes::new());
        let overall = overall_progress(&view);
        assert_eq!(overall.done, 1);
        assert_eq!(overall.total, 6);
    }

    #[test]
    fn counter_counts_its_value_and_target() {
        let mut pack = two_stage_pack();
        pack.stages[1].requires = vec![];
        pack.stages[1].objectives[0].target = Some(3);
        let mut check = pack.stages[0].objectives[0].clone();
        check.id = "obj_check".into();
        pack.stages[1].objectives.insert(0, check);
        pack.stages.push(Stage {
            id: "stage_c".into(),
            name: "Stage C".into(),
            objectives: vec![pack.stages[0].objectives[0].clone()],
            costs: vec![],
            requires: vec!["stage_b".into()],
            ordered: false,
        });
        let ids = vec!["PLD".to_string()];
        let progress = HashMap::from([
            done("PLD", "stage_b", "obj_check"),
            (
                ("PLD".into(), "stage_b".into(), "".into(), "obj_b".into()),
                2,
            ),
        ]);

        let view = build_tracker_view("t1", &pack, &ids, &progress, &Notes::new());
        let b = cell(&view, "stage_b", "PLD");
        assert_eq!((b.progress.done, b.progress.total), (3, 4));
        assert!(
            cell(&view, "stage_c", "PLD").locked,
            "2/3 counter is not complete"
        );
    }

    /// `two_stage_pack` plus `stage_c`, which requires both `stage_a` and `stage_b`.
    fn joined_pack() -> Pack {
        let mut pack = three_stage_pack();
        pack.stages[2].requires = vec!["stage_a".into(), "stage_b".into()];
        pack
    }

    #[test]
    fn stage_with_two_requirements_waits_for_both() {
        let mut pack = joined_pack();
        // stage_b needs nothing, so only the join is tested.
        pack.stages[1].requires = vec![];
        let ids = vec!["PLD".to_string()];
        let only_a = HashMap::from([done("PLD", "stage_a", "obj_a")]);
        let view = build_tracker_view("t1", &pack, &ids, &only_a, &Notes::new());
        let c = cell(&view, "stage_c", "PLD");
        assert!(c.locked);
        assert_eq!(c.missing, vec!["Stage B".to_string()]);

        let both_done = HashMap::from([
            done("PLD", "stage_a", "obj_a"),
            (
                ("PLD".into(), "stage_b".into(), "".into(), "obj_b".into()),
                2,
            ),
        ]);
        let view = build_tracker_view("t1", &pack, &ids, &both_done, &Notes::new());
        let c = cell(&view, "stage_c", "PLD");
        assert!(!c.locked);
        assert!(c.missing.is_empty());
    }

    #[test]
    fn locks_cascade_through_finished_stages() {
        let pack = three_stage_pack();
        let ids = vec!["PLD".to_string()];
        // stage_b's counter is full, but stage_a isn't done, so b is locked.
        let progress = HashMap::from([(
            ("PLD".into(), "stage_b".into(), "".into(), "obj_b".into()),
            2,
        )]);
        let view = build_tracker_view("t1", &pack, &ids, &progress, &Notes::new());
        assert!(cell(&view, "stage_b", "PLD").locked);
        let c = cell(&view, "stage_c", "PLD");
        assert!(c.locked);
        assert_eq!(c.missing, vec!["Stage B".to_string()]);
    }

    #[test]
    fn started_is_true_for_any_value_above_zero() {
        let mut pack = two_stage_pack();
        pack.stages[1].requires = vec![];
        let ids = vec!["PLD".to_string()];
        let view = build_tracker_view("t1", &pack, &ids, &HashMap::new(), &Notes::new());
        assert!(!cell(&view, "stage_a", "PLD").started);
        assert!(!cell(&view, "stage_b", "PLD").started);

        let progress = HashMap::from([
            done("PLD", "stage_a", "obj_a"),
            (
                ("PLD".into(), "stage_b".into(), "".into(), "obj_b".into()),
                1,
            ),
        ]);
        let view = build_tracker_view("t1", &pack, &ids, &progress, &Notes::new());
        assert!(cell(&view, "stage_a", "PLD").started);
        let b = cell(&view, "stage_b", "PLD");
        assert!(b.started);
        assert_eq!(b.progress.done, 1);
    }

    #[test]
    fn view_carries_pack_type_and_known_notes() {
        let pack = two_stage_pack();
        let notes = Notes::from([
            ("stage_a".to_string(), "chest 2".to_string()),
            ("gone".to_string(), "x".to_string()),
        ]);
        let view = build_tracker_view("t1", &pack, &both(), &HashMap::new(), &notes);
        assert_eq!(view.pack_type, PackType::Variants);
        assert_eq!(
            view.notes,
            Notes::from([("stage_a".to_string(), "chest 2".to_string())])
        );
    }
}

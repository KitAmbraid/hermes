use crate::pack::{Objective, ObjectiveKind, Pack, PackType, Stage, Variant};
use marked_yaml::{LoadError, LoaderOptions, Marker, Node, parse_yaml, parse_yaml_with_options};
use serde::Serialize;
use std::collections::HashSet;

/// One thing wrong with a pack file, with where to find it.
/// `line` and `column` are 1-based; `line == 0` means "no location".
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub message: String,
    pub hint: Option<String>,
    pub line: usize,
    pub column: usize,
    pub path: String,
}

impl Problem {
    fn at(
        message: impl Into<String>,
        hint: Option<String>,
        mark: Option<Marker>,
        path: &str,
    ) -> Self {
        let (line, column) = mark.map(|m| (m.line(), m.column())).unwrap_or((0, 0));
        Problem {
            message: message.into(),
            hint,
            line,
            column,
            path: path.to_string(),
        }
    }
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Parses a pack file. A file reports either one shape problem (the first
/// serde hits) or a syntax problem; never a mix.
pub fn parse_pack(text: &str) -> Result<Pack, Vec<Problem>> {
    let text = strip_bom(text);
    if text.trim().is_empty() {
        return Err(vec![Problem {
            message: "The file is empty".into(),
            hint: None,
            line: 1,
            column: 1,
            path: String::new(),
        }]);
    }
    let node = parse_node(text).map_err(|p| vec![p])?;
    let pack = marked_yaml::from_node::<Pack>(&node).map_err(|e| vec![shape_problem(&e)])?;
    let mut pack = pack;
    let problems = check_rules(&pack, &node);
    if problems.is_empty() {
        if pack.pack_type == PackType::Kanban {
            pack.variants = vec![Variant::kanban()];
        }
        Ok(pack)
    } else {
        Err(problems)
    }
}

fn parse_node(text: &str) -> Result<Node, Problem> {
    let options = LoaderOptions::default().error_on_duplicate_keys(true);
    parse_yaml_with_options(0, text, options).map_err(|e| load_problem(&e))
}

/// Line and column of `path` (like `a.b[3].c`) in a parsed file. A missing
/// segment stops the walk, so the deepest node that does exist is used.
fn locate(node: &Node, path: &str) -> (usize, usize) {
    let mut current = node;
    for segment in path.split('.').filter(|s| !s.is_empty()) {
        let (key, indexes) = match segment.find('[') {
            Some(at) => (&segment[..at], &segment[at..]),
            None => (segment, ""),
        };
        if !key.is_empty() {
            match current.as_mapping().and_then(|m| m.get(key)) {
                Some(next) => current = next,
                None => break,
            }
        }
        for index in indexes.split('[').filter_map(|part| part.strip_suffix(']')) {
            match index
                .parse::<usize>()
                .ok()
                .and_then(|i| current.as_sequence()?.get(i))
            {
                Some(next) => current = next,
                None => return start_of(current),
            }
        }
    }
    start_of(current)
}

fn start_of(node: &Node) -> (usize, usize) {
    node.span()
        .start()
        .map(|m| (m.line(), m.column()))
        .unwrap_or((1, 1))
}

/// Where `path` sits in raw file text; (1, 1) when the text can't be parsed.
pub fn locate_in_text(text: &str, path: &str) -> (usize, usize) {
    parse_node(strip_bom(text))
        .map(|node| locate(&node, path))
        .unwrap_or((1, 1))
}

struct Rules<'a> {
    node: &'a Node,
    problems: Vec<Problem>,
}

impl Rules<'_> {
    fn report(&mut self, message: String, hint: Option<&str>, path: String) {
        let (line, column) = locate(self.node, &path);
        self.problems.push(Problem {
            message,
            hint: hint.map(String::from),
            line,
            column,
            path,
        });
    }
}

/// Every rule problem in a file that already deserialized, in file order.
fn check_rules(pack: &Pack, node: &Node) -> Vec<Problem> {
    let mut rules = Rules {
        node,
        problems: Vec::new(),
    };
    if !usable_as_file_name(&pack.pack) {
        rules.report(
            format!("Pack id \"{}\" can't be used as a file name", pack.pack),
            Some(
                "Use letters, digits, \"-\", \"_\" or \".\" and start with a letter or digit, e.g. my-pack.",
            ),
            "pack".into(),
        );
    }
    match pack.pack_type {
        PackType::Variants if pack.variants.is_empty() => rules.report(
            "A pack needs at least one variant".into(),
            None,
            "variants".into(),
        ),
        PackType::Kanban if !pack.variants.is_empty() => rules.report(
            "A kanban pack has no variants".into(),
            Some("Remove the variants list, or use type: variants."),
            "variants".into(),
        ),
        _ => {}
    }
    if pack.stages.is_empty() {
        rules.report(
            "A pack needs at least one stage".into(),
            None,
            "stages".into(),
        );
    }
    check_unique(
        &mut rules,
        pack.variants.iter().map(|v| v.id.as_str()),
        "variants",
        |id| format!("Two variants have the id \"{id}\""),
    );
    for (vi, variant) in pack.variants.iter().enumerate() {
        check_skip_stages(&mut rules, pack, vi, variant);
    }
    check_unique(
        &mut rules,
        pack.stages.iter().map(|s| s.id.as_str()),
        "stages",
        |id| format!("Two stages have the id \"{id}\""),
    );
    for (si, stage) in pack.stages.iter().enumerate() {
        check_stage(&mut rules, pack, si, stage);
    }
    // Stable, so problems on one line keep their check order.
    rules.problems.sort_by_key(|p| (p.line, p.column));
    rules.problems
}

/// A pack id is installed as `<id>.yaml`, so it must be a plain file name:
/// `^[A-Za-z0-9][A-Za-z0-9_.-]*$` with no `..`.
fn usable_as_file_name(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && !id.contains("..")
}

/// Reports the second and later uses of an id in `ids`, at `{list}[n].id`.
fn check_unique<'a>(
    rules: &mut Rules,
    ids: impl Iterator<Item = &'a str>,
    list: &str,
    message: impl Fn(&str) -> String,
) {
    let mut seen = HashSet::new();
    for (i, id) in ids.enumerate() {
        if !seen.insert(id) {
            rules.report(message(id), None, format!("{list}[{i}].id"));
        }
    }
}

fn check_skip_stages(rules: &mut Rules, pack: &Pack, vi: usize, variant: &Variant) {
    let mut seen = HashSet::new();
    for (j, id) in variant.skip_stages.iter().enumerate() {
        let path = format!("variants[{vi}].skip_stages[{j}]");
        if !pack.stages.iter().any(|s| &s.id == id) {
            rules.report(
                format!(
                    "Variant \"{}\" skips \"{id}\", which isn't a stage",
                    variant.id
                ),
                Some("Use the id of a stage listed under stages."),
                path,
            );
        } else if !seen.insert(id.as_str()) {
            rules.report(
                format!("Variant \"{}\" skips \"{id}\" twice", variant.id),
                None,
                path,
            );
        }
    }
}

fn check_stage(rules: &mut Rules, pack: &Pack, si: usize, stage: &Stage) {
    let at = format!("stages[{si}]");
    let mut seen = HashSet::new();
    for (j, required) in stage.requires.iter().enumerate() {
        let path = format!("{at}.requires[{j}]");
        match pack.stages.iter().position(|s| &s.id == required) {
            None => rules.report(
                format!(
                    "Stage \"{}\" requires \"{required}\", which doesn't exist",
                    stage.id
                ),
                None,
                path,
            ),
            Some(pos) if pos >= si => rules.report(
                format!(
                    "Stage \"{}\" requires \"{required}\", which comes after it",
                    stage.id
                ),
                Some("A stage can only require a stage listed before it."),
                path,
            ),
            Some(_) if !seen.insert(required.as_str()) => rules.report(
                format!("Stage \"{}\" requires \"{required}\" twice", stage.id),
                None,
                path,
            ),
            Some(_) => {}
        }
    }
    check_unique(
        rules,
        stage.objectives.iter().map(|o| o.id.as_str()),
        &format!("{at}.objectives"),
        |id| format!("Two steps in stage \"{}\" have the id \"{id}\"", stage.id),
    );
    check_objectives(rules, &stage.id, &stage.objectives, &at, None);
}

/// Checks the steps and groups in `objectives`, listed at `{parent}.objectives`.
/// `group` is the group they sit in, if any.
fn check_objectives(
    rules: &mut Rules,
    stage_id: &str,
    objectives: &[Objective],
    parent: &str,
    group: Option<&Objective>,
) {
    for (oi, objective) in objectives.iter().enumerate() {
        let at = format!("{parent}.objectives[{oi}]");
        match objective.kind {
            ObjectiveKind::Group => check_group(rules, stage_id, objective, &at, group),
            kind => {
                if kind == ObjectiveKind::Counter && objective.target.is_none() {
                    rules.report(
                        format!("Step \"{}\" needs a target", objective.id),
                        Some("Counter steps need a target: how many to reach."),
                        at.clone(),
                    );
                }
                if !objective.objectives.is_empty() {
                    rules.report(
                        format!("Step \"{}\" can't have steps of its own", objective.id),
                        Some("Use type: group to group steps."),
                        format!("{at}.objectives"),
                    );
                }
            }
        }
    }
}

fn check_group(
    rules: &mut Rules,
    stage_id: &str,
    group: &Objective,
    at: &str,
    parent: Option<&Objective>,
) {
    if let Some(parent) = parent {
        rules.report(
            format!("Group \"{}\" is inside group \"{}\"", group.id, parent.id),
            Some("Groups can't be nested."),
            at.to_string(),
        );
        return;
    }
    for (field, present) in [
        ("target", group.target.is_some()),
        ("source", group.source.is_some()),
        ("note", group.note.is_some()),
    ] {
        if present {
            rules.report(
                format!("Group \"{}\" can't have a {field}", group.id),
                None,
                format!("{at}.{field}"),
            );
        }
    }
    if group.objectives.is_empty() {
        rules.report(
            format!("Group \"{}\" needs at least one step", group.id),
            None,
            at.to_string(),
        );
        return;
    }
    check_unique(
        rules,
        group.objectives.iter().map(|o| o.id.as_str()),
        &format!("{at}.objectives"),
        |id| {
            format!(
                "Two steps in group \"{}\" of stage \"{stage_id}\" have the id \"{id}\"",
                group.id
            )
        },
    );
    check_objectives(rules, stage_id, &group.objectives, at, Some(group));
}

fn load_problem(err: &LoadError) -> Problem {
    match err {
        LoadError::ScanError(mark, _) => {
            // Display is "L:C: description"; keep just the description.
            let shown = err.to_string();
            let prefix = format!("{mark}: ");
            let hint = shown.strip_prefix(&prefix).unwrap_or(&shown).to_string();
            Problem::at("The file isn't valid YAML", Some(hint), Some(*mark), "")
        }
        LoadError::DuplicateKey(inner) => Problem::at(
            format!("\"{}\" appears twice", inner.key.as_str()),
            None,
            inner.key.span().start().copied(),
            "",
        ),
        LoadError::TopLevelMustBeMapping(mark) => Problem::at(
            r#"A pack file must start with fields like "pack:" and "version:""#,
            None,
            Some(*mark),
            "",
        ),
        other => Problem::at(
            "The file isn't valid YAML",
            Some(other.to_string()),
            None,
            "",
        ),
    }
}

fn shape_problem(err: &marked_yaml::FromNodeError) -> Problem {
    use marked_yaml::Error;
    let path = err.path().unwrap_or("");
    let mark = err.start_mark();
    match &**err {
        Error::UnknownFieldError(name, expected, _) => {
            let hint = if path == "slot_rule" {
                "Rename slot_rule: to type:.".to_string()
            } else if name == "groups" && path.starts_with("stages[") {
                "Move each group into objectives: with type: group.".to_string()
            } else {
                format!("Expected one of: {}.", expected.join(", "))
            };
            Problem::at(format!("Unknown field \"{name}\""), Some(hint), mark, path)
        }
        Error::Other(msg, _) => {
            if let Some(value) = quoted_after(msg, "unknown variant `") {
                if path == "type" {
                    return Problem::at(
                        format!("Unknown pack type \"{value}\""),
                        Some(format!(
                            "This version of Hermes only knows {}. The pack may need a newer Hermes.",
                            PACK_TYPES.join(", ")
                        )),
                        mark,
                        path,
                    );
                }
                if path.ends_with(".type") {
                    return Problem::at(
                        format!("Unknown step type \"{value}\""),
                        Some(format!("Known types: {}.", STEP_TYPES.join(", "))),
                        mark,
                        path,
                    );
                }
                return Problem::at(format!("Unknown value \"{value}\""), None, mark, path);
            }
            if let Some(field) = quoted_after(msg, "missing field `") {
                // Older packs had neither; say why they're needed now.
                let hint = (path.is_empty() && matches!(field, "name" | "game"))
                    .then(|| NAME_GAME_HINT.to_string());
                return Problem::at(format!("Missing field \"{field}\""), hint, mark, path);
            }
            Problem::at(msg.clone(), None, mark, path)
        }
        other => Problem::at(other.to_string(), None, mark, path),
    }
}

const NAME_GAME_HINT: &str = "Packs now need a display name and the game it's for, e.g. name: Zodiac Weapons and game: Final Fantasy XIV.";
const PACK_TYPES: &[&str] = &["variants", "kanban"];
const STEP_TYPES: &[&str] = &["check", "counter", "group"];

/// The text between `prefix` and the next backtick, e.g. the name in "missing field `x`".
fn quoted_after<'a>(msg: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = msg.strip_prefix(prefix)?;
    rest.split('`').next()
}

/// Best-effort: the top-level `pack:` value, even when the rest of the file is broken.
pub fn declared_pack_id(text: &str) -> Option<String> {
    let node = parse_yaml(0, strip_bom(text)).ok()?;
    node.as_mapping()?
        .get_scalar("pack")
        .map(|s| s.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{KANBAN_VARIANT, ObjectiveKind, PackType};
    use std::path::PathBuf;

    fn zodiac_text() -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../packs/test-variants.yaml");
        std::fs::read_to_string(path).unwrap()
    }

    fn minimal() -> String {
        "pack: mini\nversion: 1\nname: Mini\ngame: Test Game\ntype: variants\nvariants:\n- id: A\nstages:\n- id: s1\n  name: Stage one\n  objectives:\n  - id: o1\n    type: check\n    name: Do it\n".to_string()
    }

    fn line_of(text: &str, needle: &str) -> usize {
        text.lines().position(|l| l.contains(needle)).unwrap() + 1
    }

    #[test]
    fn parses_the_zodiac_pack() {
        let pack = parse_pack(&zodiac_text()).expect("zodiac parses");
        assert_eq!(pack.name, "Zodiac Weapons");
        assert_eq!(pack.game, "Final Fantasy XIV");
        assert_eq!(pack.variants.len(), 10);
        assert_eq!(pack.stages.len(), 8);
    }

    #[test]
    fn zodiac_details_survive_parsing() {
        let pack = parse_pack(&zodiac_text()).unwrap();
        assert_eq!(pack.pack, "test-variants");
        assert_eq!(pack.pack_type, PackType::Variants);
        assert_eq!(pack.stages[0].id, "relic");
        assert!(pack.stages[0].requires.is_empty());

        let zenith = pack.stages.iter().find(|s| s.id == "zenith").unwrap();
        assert_eq!(zenith.requires, vec!["relic".to_string()]);
        assert_eq!(zenith.objectives[0].kind, ObjectiveKind::Counter);
        assert_eq!(zenith.objectives[0].target, Some(3));
        assert_eq!(zenith.objectives[0].costs[0].qty, 60);

        let atma = pack.stages.iter().find(|s| s.id == "atma").unwrap();
        assert_eq!(atma.objectives.len(), 12);
        let novus = pack.stages.iter().find(|s| s.id == "novus").unwrap();
        let ink = novus
            .objectives
            .iter()
            .find(|o| o.id == "superior_enchanted_ink")
            .unwrap();
        assert_eq!(ink.target, Some(3));
        assert_eq!(ink.costs[0].qty, 75);
        let animus = pack.stages.iter().find(|s| s.id == "animus").unwrap();
        let groups = animus
            .objectives
            .iter()
            .filter(|o| o.kind == ObjectiveKind::Group)
            .count();
        assert_eq!(groups, 9);
    }

    #[test]
    fn unknown_field_names_line_path_and_known_fields() {
        let text = zodiac_text().replacen("  requires: relic", "  requirs: relic", 1);
        let problems = parse_pack(&text).unwrap_err();
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].message, r#"Unknown field "requirs""#);
        assert_eq!(problems[0].path, "stages[1].requirs");
        assert_eq!(problems[0].line, line_of(&text, "  requirs: relic"));
        assert!(problems[0].hint.as_deref().unwrap().contains("requires"));
    }

    #[test]
    fn old_slot_rule_says_rename_to_type() {
        let p = only(&minimal().replace("type: variants", "slot_rule: variants"));
        assert_eq!(p.message, r#"Unknown field "slot_rule""#);
        assert_eq!(p.hint.as_deref(), Some("Rename slot_rule: to type:."));
        assert_eq!(p.path, "slot_rule");
    }

    #[test]
    fn unknown_pack_type_is_not_a_step_type() {
        let p = only(&minimal().replace("type: variants", "type: nope"));
        assert_eq!(p.message, r#"Unknown pack type "nope""#);
        assert_eq!(
            p.hint.as_deref(),
            Some(
                "This version of Hermes only knows variants, kanban. The pack may need a newer Hermes."
            )
        );
        assert_eq!((p.line, p.path.as_str()), (5, "type"));
    }

    fn minimal_kanban() -> String {
        "pack: kb\nversion: 1\nname: Kb\ngame: Test Game\ntype: kanban\nstages:\n- id: s1\n  name: Stage one\n  objectives:\n  - id: o1\n    type: check\n    name: Do it\n- id: s2\n  name: Stage two\n  requires: [s1]\n  objectives:\n  - id: p1\n    type: check\n    name: Other\n".to_string()
    }

    #[test]
    fn parses_kanban_pack_with_internal_variant() {
        let pack = parse_pack(&minimal_kanban()).unwrap();
        assert_eq!(pack.pack_type, PackType::Kanban);
        assert_eq!(pack.variants.len(), 1);
        assert_eq!(pack.variants[0].id, KANBAN_VARIANT);
        assert!(pack.variants[0].skip_stages.is_empty());
        assert!(pack.variants[0].attrs.is_empty());
        assert_eq!(pack.stages[1].requires, vec!["s1".to_string()]);
    }

    #[test]
    fn single_string_requires_still_parses() {
        let pack = parse_pack(&zodiac_text()).unwrap();
        let zenith = pack.stages.iter().find(|s| s.id == "zenith").unwrap();
        assert_eq!(zenith.requires, vec!["relic".to_string()]);
    }

    #[test]
    fn kanban_pack_rejects_variants() {
        let text = minimal_kanban().replace("stages:\n", "variants:\n- id: A\nstages:\n");
        assert_problem(&only(&text), "A kanban pack has no variants", "variants", 7);
    }

    #[test]
    fn requires_list_entry_unknown() {
        let text = minimal_kanban().replace("requires: [s1]", "requires: [s1, s9]");
        assert_problem(
            &only(&text),
            r#"Stage "s2" requires "s9", which doesn't exist"#,
            "stages[1].requires[1]",
            line_of(&text, "requires:"),
        );
    }

    #[test]
    fn requires_list_entry_later() {
        let text = minimal_kanban()
            .replace(
                "  name: Stage one\n",
                "  name: Stage one\n  requires: [s2]\n",
            )
            .replace("requires: [s1]", "requires: []");
        assert_problem(
            &only(&text),
            r#"Stage "s1" requires "s2", which comes after it"#,
            "stages[0].requires[0]",
            line_of(&text, "requires: [s2]"),
        );
    }

    #[test]
    fn requires_list_duplicate() {
        let text = minimal_kanban().replace("requires: [s1]", "requires: [s1, s1]");
        assert_problem(
            &only(&text),
            r#"Stage "s2" requires "s1" twice"#,
            "stages[1].requires[1]",
            line_of(&text, "requires:"),
        );
    }

    #[test]
    fn empty_requires_list_requires_nothing() {
        let pack = parse_pack(&minimal_kanban().replace("requires: [s1]", "requires: []")).unwrap();
        assert!(pack.stages[1].requires.is_empty());
    }

    #[test]
    fn unknown_step_type_lists_known_types() {
        let p = &parse_pack(&minimal().replace("type: check", "type: timer")).unwrap_err()[0];
        assert_eq!(p.message, r#"Unknown step type "timer""#);
        assert_eq!(
            p.hint.as_deref(),
            Some("Known types: check, counter, group.")
        );
    }

    #[test]
    fn gauge_step_type_is_rejected() {
        let p = &parse_pack(&minimal().replace("type: check", "type: gauge")).unwrap_err()[0];
        assert_eq!(p.message, r#"Unknown step type "gauge""#);
        assert_eq!(
            p.hint.as_deref(),
            Some("Known types: check, counter, group.")
        );
    }

    #[test]
    fn missing_name_is_reported() {
        let p = &parse_pack(&minimal().replace("name: Mini\n", "")).unwrap_err()[0];
        assert_eq!(p.message, r#"Missing field "name""#);
    }

    #[test]
    fn missing_name_or_game_explains_the_new_fields() {
        const HINT: &str = "Packs now need a display name and the game it's for, e.g. name: Zodiac Weapons and game: Final Fantasy XIV.";
        let p = &parse_pack(&minimal().replace("name: Mini\n", "")).unwrap_err()[0];
        assert_eq!(p.hint.as_deref(), Some(HINT));
        let p = &parse_pack(&minimal().replace("game: Test Game\n", "")).unwrap_err()[0];
        assert_eq!(p.message, r#"Missing field "game""#);
        assert_eq!(p.hint.as_deref(), Some(HINT));
    }

    #[test]
    fn missing_stage_name_has_no_pack_hint() {
        let p = &parse_pack(&minimal().replace("  name: Stage one\n", "")).unwrap_err()[0];
        assert_eq!(p.message, r#"Missing field "name""#);
        assert_eq!(p.hint, None);
    }

    #[test]
    fn pack_id_must_be_usable_as_a_file_name() {
        for id in [
            "../x",
            "/abs/path",
            "\"\"",
            "a/b",
            "a\\b",
            "-x",
            ".hidden",
            "a..b",
        ] {
            let text = minimal().replace("pack: mini", &format!("pack: {id}"));
            let p = only(&text);
            let shown = id.trim_matches('"');
            assert_problem(
                &p,
                &format!("Pack id \"{shown}\" can't be used as a file name"),
                "pack",
                1,
            );
            assert_eq!(
                p.hint.as_deref(),
                Some(
                    "Use letters, digits, \"-\", \"_\" or \".\" and start with a letter or digit, e.g. my-pack."
                )
            );
        }
        for id in ["my-pack", "Zodiac_2.0", "a"] {
            let text = minimal().replace("pack: mini", &format!("pack: {id}"));
            assert!(parse_pack(&text).is_ok(), "{id}");
        }
    }

    #[test]
    fn yaml_syntax_error_has_line_and_column() {
        let p = &parse_pack("pack: x\nnot: [a pack\n").unwrap_err()[0];
        assert_eq!(p.message, "The file isn't valid YAML");
        assert!(p.line >= 2);
        assert!(p.hint.is_some());
    }

    #[test]
    fn duplicate_key_points_at_second_key() {
        let p = &parse_pack(&format!("{}name: Again\n", minimal())).unwrap_err()[0];
        assert_eq!(p.message, r#""name" appears twice"#);
        assert_eq!(p.line, minimal().lines().count() + 1);
    }

    #[test]
    fn empty_file_is_one_clear_problem() {
        for text in ["", "  \n\n"] {
            let problems = parse_pack(text).unwrap_err();
            assert_eq!(problems.len(), 1);
            assert_eq!(problems[0].message, "The file is empty");
            assert_eq!((problems[0].line, problems[0].column), (1, 1));
        }
    }

    #[test]
    fn bom_and_crlf_keep_line_numbers() {
        let text = format!(
            "\u{feff}{}",
            minimal()
                .replace('\n', "\r\n")
                .replace("type: variants", "type: nope")
        );
        let p = &parse_pack(&text).unwrap_err()[0];
        assert_eq!(p.line, 5);
        assert!(parse_pack(&format!("\u{feff}{}", minimal().replace('\n', "\r\n"))).is_ok());
    }

    #[test]
    fn declared_id_survives_rule_breakage() {
        assert_eq!(
            declared_pack_id(&minimal().replace("version: 1", "version: one")),
            Some("mini".into())
        );
        assert_eq!(declared_pack_id("not: [yaml"), None);
    }

    fn only(text: &str) -> Problem {
        let mut problems = parse_pack(text).unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
        problems.remove(0)
    }

    fn assert_problem(p: &Problem, message: &str, path: &str, line: usize) {
        assert_eq!(
            (p.message.as_str(), p.path.as_str(), p.line),
            (message, path, line),
            "{p:?}"
        );
    }

    const STAGE2: &str = "- id: s2\n  name: Stage two\n  objectives:\n  - id: p1\n    type: check\n    name: Other\n";

    #[test]
    fn requires_unknown_stage() {
        let text = minimal().replace("  name: Stage one\n", "  name: Stage one\n  requires: s9\n");
        let p = only(&text);
        assert_problem(
            &p,
            r#"Stage "s1" requires "s9", which doesn't exist"#,
            "stages[0].requires[0]",
            line_of(&text, "requires: s9"),
        );
    }

    #[test]
    fn requires_later_stage() {
        let text = format!("{}{STAGE2}", minimal())
            .replace("  name: Stage one\n", "  name: Stage one\n  requires: s2\n");
        let p = only(&text);
        assert_problem(
            &p,
            r#"Stage "s1" requires "s2", which comes after it"#,
            "stages[0].requires[0]",
            line_of(&text, "requires: s2"),
        );
        assert_eq!(
            p.hint.as_deref(),
            Some("A stage can only require a stage listed before it.")
        );
    }

    #[test]
    fn requires_itself() {
        let text = minimal().replace("  name: Stage one\n", "  name: Stage one\n  requires: s1\n");
        assert_eq!(
            only(&text).message,
            r#"Stage "s1" requires "s1", which comes after it"#
        );
    }

    #[test]
    fn duplicate_stage_id() {
        let text = format!("{}{}", minimal(), STAGE2.replace("s2", "s1"));
        assert_problem(
            &only(&text),
            r#"Two stages have the id "s1""#,
            "stages[1].id",
            15,
        );
    }

    #[test]
    fn parses_skip_stages() {
        let text =
            format!("{}{STAGE2}", minimal()).replace("- id: A\n", "- id: A\n  skip_stages: [s1]\n");
        let pack = parse_pack(&text).unwrap();
        assert_eq!(pack.variants[0].skip_stages, vec!["s1".to_string()]);
        assert!(pack.variants[0].skips("s1"));
        assert!(!pack.variants[0].skips("s2"));
    }

    #[test]
    fn skip_stages_is_not_an_attr() {
        let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: [s1]\n  colour: red\n");
        let pack = parse_pack(&text).unwrap();
        assert!(!pack.variants[0].attrs.contains_key("skip_stages"));
        assert!(pack.variants[0].attrs.contains_key("colour"));
    }

    #[test]
    fn skip_stages_unknown_stage() {
        let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: [s9]\n");
        let p = only(&text);
        assert_problem(
            &p,
            r#"Variant "A" skips "s9", which isn't a stage"#,
            "variants[0].skip_stages[0]",
            line_of(&text, "skip_stages"),
        );
        assert_eq!(
            p.hint.as_deref(),
            Some("Use the id of a stage listed under stages.")
        );
    }

    #[test]
    fn skip_stages_duplicate() {
        let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: [s1, s1]\n");
        assert_problem(
            &only(&text),
            r#"Variant "A" skips "s1" twice"#,
            "variants[0].skip_stages[1]",
            line_of(&text, "skip_stages"),
        );
    }

    #[test]
    fn empty_skip_stages_skips_nothing() {
        for empty in ["  skip_stages:\n", "  skip_stages: []\n"] {
            let text = minimal().replace("- id: A\n", &format!("- id: A\n{empty}"));
            let pack = parse_pack(&text).unwrap_or_else(|p| panic!("{empty:?}: {p:?}"));
            assert!(pack.variants[0].skip_stages.is_empty());
        }
    }

    #[test]
    fn skip_stages_must_be_a_list() {
        let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: s1\n");
        assert!(parse_pack(&text).is_err());
    }

    #[test]
    fn duplicate_variant_id() {
        let text = minimal().replace("- id: A\n", "- id: A\n- id: A\n");
        assert_problem(
            &only(&text),
            r#"Two variants have the id "A""#,
            "variants[1].id",
            8,
        );
    }

    #[test]
    fn duplicate_step_id_in_stage() {
        let text = format!(
            "{}  - id: o1\n    type: check\n    name: Again\n",
            minimal()
        );
        assert_problem(
            &only(&text),
            r#"Two steps in stage "s1" have the id "o1""#,
            "stages[0].objectives[1].id",
            15,
        );
    }

    /// `minimal()` plus a group `g` after `o1`, holding `body` (indented for a group's steps).
    fn with_group(group_fields: &str, steps: &str) -> String {
        format!(
            "{}  - id: g\n    type: group\n    name: G\n{group_fields}    objectives:\n{steps}",
            minimal()
        )
    }

    const STEP_O2: &str = "    - id: o2\n      type: check\n      name: A\n";

    #[test]
    fn groups_sit_among_steps_in_order() {
        let text = format!(
            "{}  - id: o3\n    type: check\n    name: After\n",
            with_group("", STEP_O2)
        );
        let pack = parse_pack(&text).expect("parses");
        let items = &pack.stages[0].objectives;
        let ids: Vec<_> = items.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["o1", "g", "o3"]);
        assert_eq!(items[1].kind, ObjectiveKind::Group);
        assert_eq!(items[1].objectives[0].id, "o2");
    }

    #[test]
    fn old_groups_list_says_move_into_objectives() {
        let text = format!("{}  groups:\n  - id: g\n    name: G\n", minimal());
        let p = only(&text);
        assert_eq!(p.message, r#"Unknown field "groups""#);
        assert_eq!(
            p.hint.as_deref(),
            Some("Move each group into objectives: with type: group.")
        );
    }

    #[test]
    fn duplicate_step_id_in_group() {
        let text = with_group(
            "",
            "    - id: o2\n      type: check\n      name: A\n    - id: o2\n      type: check\n      name: B\n",
        );
        assert_problem(
            &only(&text),
            r#"Two steps in group "g" of stage "s1" have the id "o2""#,
            "stages[0].objectives[1].objectives[1].id",
            22,
        );
    }

    #[test]
    fn group_and_step_share_an_id() {
        let text = with_group("", STEP_O2).replace("- id: g", "- id: o1");
        assert_problem(
            &only(&text),
            r#"Two steps in stage "s1" have the id "o1""#,
            "stages[0].objectives[1].id",
            15,
        );
    }

    #[test]
    fn group_without_steps() {
        let text = format!("{}  - id: g\n    type: group\n    name: G\n", minimal());
        assert_problem(
            &only(&text),
            r#"Group "g" needs at least one step"#,
            "stages[0].objectives[1]",
            15,
        );
    }

    #[test]
    fn group_with_target_source_or_note() {
        for field in ["target: 3", "source: A - B - C", "note: hi"] {
            let text = with_group(&format!("    {field}\n"), STEP_O2);
            let name = field.split(':').next().unwrap();
            let p = only(&text);
            assert_eq!(p.message, format!(r#"Group "g" can't have a {name}"#));
            assert_eq!(p.path, format!("stages[0].objectives[1].{name}"));
        }
    }

    #[test]
    fn step_with_steps_of_its_own() {
        let text = format!("{}    objectives:\n{}", minimal(), STEP_O2);
        let p = only(&text);
        assert_eq!(p.message, r#"Step "o1" can't have steps of its own"#);
        assert_eq!(p.hint.as_deref(), Some("Use type: group to group steps."));
        assert_eq!(p.path, "stages[0].objectives[0].objectives");
    }

    #[test]
    fn group_inside_a_group() {
        let inner = "    - id: h\n      type: group\n      name: H\n      objectives:\n      - id: o9\n        type: check\n        name: Z\n";
        let p = only(&with_group("", inner));
        assert_eq!(p.message, r#"Group "h" is inside group "g""#);
        assert_eq!(p.hint.as_deref(), Some("Groups can't be nested."));
        assert_eq!(p.path, "stages[0].objectives[1].objectives[0]");
    }

    #[test]
    fn counter_without_target() {
        let text = minimal().replace("type: check", "type: counter");
        let p = only(&text);
        assert_problem(
            &p,
            r#"Step "o1" needs a target"#,
            "stages[0].objectives[0]",
            12,
        );
        assert_eq!(
            p.hint.as_deref(),
            Some("Counter steps need a target: how many to reach.")
        );
    }

    #[test]
    fn cost_item_is_rejected() {
        let text = format!("{}    costs:\n    - item: nope\n      qty: 1\n", minimal());
        assert_problem(
            &only(&text),
            r#"Unknown field "item""#,
            "stages[0].objectives[0].costs[0].item",
            16,
        );
    }

    #[test]
    fn cost_without_currency_is_rejected() {
        let text = format!("{}  costs:\n  - qty: 3\n", minimal());
        let p = only(&text);
        assert_eq!(p.message, r#"Missing field "currency""#);
        assert_eq!(p.path, "stages[0].costs[0]");
    }

    #[test]
    fn items_key_is_rejected() {
        let text = minimal().replace("stages:\n", "items:\n- id: i\n  name: I\nstages:\n");
        assert_problem(&only(&text), r#"Unknown field "items""#, "items", 8);
    }

    #[test]
    fn duty_on_objective_is_rejected() {
        let text = minimal().replace("    name: Do it\n", "    name: Do it\n    duty: d9\n");
        assert_problem(
            &only(&text),
            r#"Unknown field "duty""#,
            "stages[0].objectives[0].duty",
            15,
        );
    }

    #[test]
    fn duties_key_is_rejected() {
        let text = minimal().replace("stages:\n", "duties:\n  d: D\nstages:\n");
        assert_problem(&only(&text), r#"Unknown field "duties""#, "duties", 8);
    }

    #[test]
    fn no_variants_or_stages() {
        let text = "pack: mini\nversion: 1\nname: Mini\ngame: G\ntype: variants\nvariants: []\nstages: []\n";
        let problems = parse_pack(text).unwrap_err();
        assert_eq!(problems.len(), 2);
        assert_problem(
            &problems[0],
            "A pack needs at least one variant",
            "variants",
            6,
        );
        assert_problem(&problems[1], "A pack needs at least one stage", "stages", 7);
    }

    #[test]
    fn reports_every_rule_problem() {
        let text = minimal()
            .replace("type: check", "type: counter")
            .replace(
                "  name: Stage one\n",
                "  name: Stage one\n  requires: ghost\n",
            )
            .replace("- id: A\n", "- id: A\n- id: A\n");
        let problems = parse_pack(&text).unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        let lines: Vec<_> = problems.iter().map(|p| p.line).collect();
        assert!(lines.windows(2).all(|w| w[0] <= w[1]), "{lines:?}");
        assert_eq!(problems[0].path, "variants[1].id");
    }

    #[test]
    fn zodiac_has_no_rule_problems() {
        assert!(parse_pack(&zodiac_text()).is_ok());
    }

    #[test]
    fn locate_in_text_finds_a_path_or_falls_back() {
        let text = format!("\u{feff}{}", minimal());
        assert_eq!(locate_in_text(&text, "pack"), (1, 7));
        assert_eq!(locate_in_text(&text, "stages[0].name"), (10, 9));
        assert_eq!(locate_in_text("not: [yaml", "pack"), (1, 1));
    }
}

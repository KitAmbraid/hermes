use crate::pack::Pack;
use marked_yaml::{LoadError, LoaderOptions, Marker, Node, parse_yaml, parse_yaml_with_options};
use serde::Serialize;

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
    fn at(message: impl Into<String>, hint: Option<String>, mark: Option<Marker>, path: &str) -> Self {
        let (line, column) = mark.map(|m| (m.line(), m.column())).unwrap_or((0, 0));
        Problem { message: message.into(), hint, line, column, path: path.to_string() }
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
        return Err(vec![Problem { message: "The file is empty".into(), hint: None, line: 1, column: 1, path: String::new() }]);
    }
    let node = parse_node(text).map_err(|p| vec![p])?;
    marked_yaml::from_node::<Pack>(&node).map_err(|e| vec![shape_problem(&e)])
}

fn parse_node(text: &str) -> Result<Node, Problem> {
    let options = LoaderOptions::default().error_on_duplicate_keys(true);
    parse_yaml_with_options(0, text, options).map_err(|e| load_problem(&e))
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
        other => Problem::at("The file isn't valid YAML", Some(other.to_string()), None, ""),
    }
}

fn shape_problem(err: &marked_yaml::FromNodeError) -> Problem {
    use marked_yaml::Error;
    let path = err.path().unwrap_or("");
    let mark = err.start_mark();
    match &**err {
        Error::UnknownFieldError(name, expected, _) => Problem::at(
            format!("Unknown field \"{name}\""),
            Some(format!("Expected one of: {}.", expected.join(", "))),
            mark,
            path,
        ),
        Error::Other(msg, _) => {
            if let Some(value) = quoted_after(msg, "unknown variant `") {
                if path.ends_with("slot_rule") {
                    return Problem::at(
                        format!("Unknown slot rule \"{value}\""),
                        Some(format!(
                            "This version of Hermes only knows {}. The pack may need a newer Hermes.",
                            SLOT_RULES.join(", ")
                        )),
                        mark,
                        path,
                    );
                }
                if path.ends_with(".type") || path == "type" {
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
                return Problem::at(format!("Missing field \"{field}\""), None, mark, path);
            }
            Problem::at(msg.clone(), None, mark, path)
        }
        other => Problem::at(other.to_string(), None, mark, path),
    }
}

const SLOT_RULES: &[&str] = &["one_variant_per_stage"];
const STEP_TYPES: &[&str] = &["check", "counter", "gauge"];

/// The text between `prefix` and the next backtick, e.g. the name in "missing field `x`".
fn quoted_after<'a>(msg: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = msg.strip_prefix(prefix)?;
    rest.split('`').next()
}

/// Best-effort: the top-level `pack:` value, even when the rest of the file is broken.
#[allow(dead_code)] // used by the pack library in a later task
pub fn declared_pack_id(text: &str) -> Option<String> {
    let node = parse_yaml(0, strip_bom(text)).ok()?;
    node.as_mapping()?.get_scalar("pack").map(|s| s.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{ObjectiveKind, SlotRule};
    use std::path::PathBuf;

    fn zodiac_text() -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../packs/ffxiv-zodiac.yaml");
        std::fs::read_to_string(path).unwrap()
    }

    fn minimal() -> String {
        "pack: mini\nversion: 1\nname: Mini\ngame: Test Game\nslot_rule: one_variant_per_stage\nvariants:\n- id: A\nstages:\n- id: s1\n  name: Stage one\n  objectives:\n  - id: o1\n    type: check\n    name: Do it\n".to_string()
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
        assert_eq!(pack.pack, "ffxiv-zodiac");
        assert_eq!(pack.slot_rule, SlotRule::OneVariantPerStage);
        assert_eq!(pack.stages[0].id, "relic");
        assert!(pack.stages[0].requires.is_none());

        let zenith = pack.stages.iter().find(|s| s.id == "zenith").unwrap();
        assert_eq!(zenith.requires.as_deref(), Some("relic"));
        assert_eq!(zenith.objectives[0].kind, ObjectiveKind::Counter);
        assert_eq!(zenith.objectives[0].target, Some(3));
        assert_eq!(zenith.objectives[0].costs[0].qty, 60);

        let atma = pack.stages.iter().find(|s| s.id == "atma").unwrap();
        assert_eq!(atma.objectives.len(), 12);
        let novus = pack.stages.iter().find(|s| s.id == "novus").unwrap();
        let ink = novus.objectives.iter().find(|o| o.id == "superior_enchanted_ink").unwrap();
        assert_eq!(ink.target, Some(3));
        assert_eq!(ink.costs[0].qty, 75);
        let animus = pack.stages.iter().find(|s| s.id == "animus").unwrap();
        assert_eq!(animus.groups.len(), 9);
    }

    #[test]
    fn parses_item_source_note_and_cost() {
        let pack = parse_pack(&zodiac_text()).unwrap();
        let resin = pack.items.iter().find(|i| i.id == "allagan_resin").unwrap();
        assert_eq!(resin.source.as_deref(), Some("Thanalan - Southern Thanalan - Forgotten Springs"));
        let cost = resin.cost.as_ref().expect("resin has a cost");
        assert_eq!(cost.amount, 100000);
        assert_eq!(cost.currency, "gil");
        let lion = pack.items.iter().find(|i| i.id == "atma_of_the_lion").unwrap();
        assert!(lion.note.is_some());
        assert!(lion.cost.is_none());
        let firewood = pack.items.iter().find(|i| i.id == "perfect_firewood").unwrap();
        assert!(firewood.source.is_none());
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
    fn unknown_slot_rule_explains_itself() {
        let p = &parse_pack(&minimal().replace("one_variant_per_stage", "per_character")).unwrap_err()[0];
        assert_eq!(p.message, r#"Unknown slot rule "per_character""#);
        assert_eq!(p.hint.as_deref(), Some("This version of Hermes only knows one_variant_per_stage. The pack may need a newer Hermes."));
        assert_eq!((p.line, p.path.as_str()), (5, "slot_rule"));
    }

    #[test]
    fn unknown_step_type_lists_known_types() {
        let p = &parse_pack(&minimal().replace("type: check", "type: timer")).unwrap_err()[0];
        assert_eq!(p.message, r#"Unknown step type "timer""#);
        assert_eq!(p.hint.as_deref(), Some("Known types: check, counter, gauge."));
    }

    #[test]
    fn missing_name_is_reported() {
        let p = &parse_pack(&minimal().replace("name: Mini\n", "")).unwrap_err()[0];
        assert_eq!(p.message, r#"Missing field "name""#);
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
        let text = format!("\u{feff}{}", minimal().replace('\n', "\r\n").replace("one_variant_per_stage", "nope"));
        let p = &parse_pack(&text).unwrap_err()[0];
        assert_eq!(p.line, 5);
        assert!(parse_pack(&format!("\u{feff}{}", minimal().replace('\n', "\r\n"))).is_ok());
    }

    #[test]
    fn declared_id_survives_rule_breakage() {
        assert_eq!(declared_pack_id(&minimal().replace("version: 1", "version: one")), Some("mini".into()));
        assert_eq!(declared_pack_id("not: [yaml"), None);
    }
}

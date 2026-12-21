use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    pub pack: String,
    pub version: u32,
    pub name: String,
    pub game: String,
    pub source: Option<String>,
    #[serde(rename = "type")]
    pub pack_type: PackType,
    #[serde(default)]
    pub variants: Vec<Variant>,
    pub stages: Vec<Stage>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PackType {
    Variants,
    Kanban,
}

impl PackType {
    pub fn as_str(self) -> &'static str {
        match self {
            PackType::Variants => "variants",
            PackType::Kanban => "kanban",
        }
    }
}

/// The one variant a kanban pack's trackers use. Kanban packs list no
/// variants; this is added after parsing so the engine can treat them alike.
pub const KANBAN_VARIANT: &str = "_";

impl Variant {
    pub fn kanban() -> Self {
        Variant {
            id: KANBAN_VARIANT.to_string(),
            skip_stages: Vec::new(),
            attrs: HashMap::new(),
        }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct Variant {
    pub id: String,
    /// Stages this variant doesn't go through. Read before `attrs`, so it is a
    /// reserved key that templates can't use.
    #[serde(default)]
    pub skip_stages: Vec<String>,
    #[serde(flatten)]
    pub attrs: HashMap<String, Value>,
}

impl Variant {
    pub fn skips(&self, stage_id: &str) -> bool {
        self.skip_stages.iter().any(|s| s == stage_id)
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub id: String,
    pub name: String,
    /// Steps and groups, in the order they are shown.
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub costs: Vec<Cost>,
    #[serde(default, deserialize_with = "one_or_many")]
    pub requires: Vec<String>,
    #[serde(default)]
    pub ordered: bool,
}

impl Stage {
    /// Every step of the stage in order, with the group it sits in (if any).
    /// Groups themselves aren't yielded; their steps are.
    pub fn steps(&self) -> impl Iterator<Item = (Option<&Objective>, &Objective)> {
        self.objectives.iter().flat_map(|o| {
            let items: Box<dyn Iterator<Item = (Option<&Objective>, &Objective)>> =
                if o.kind == ObjectiveKind::Group {
                    Box::new(o.objectives.iter().map(move |step| (Some(o), step)))
                } else {
                    Box::new(std::iter::once((None, o)))
                };
            items
        })
    }

    /// The group with this id, if the stage has one.
    pub fn group(&self, group_id: &str) -> Option<&Objective> {
        self.objectives
            .iter()
            .find(|o| o.kind == ObjectiveKind::Group && o.id == group_id)
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: ObjectiveKind,
    pub name: String,
    pub target: Option<u32>,
    /// Where to go, as "Region - Zone - Aetheryte".
    pub source: Option<String>,
    pub note: Option<String>,
    #[serde(default)]
    pub costs: Vec<Cost>,
    /// A group's steps. Only groups have them.
    #[serde(default)]
    pub objectives: Vec<Objective>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectiveKind {
    Check,
    Counter,
    Group,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Cost {
    pub currency: String,
    pub qty: u32,
}

/// A string or a list of strings, read as a list.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Option::<OneOrMany>::deserialize(d)? {
        None => Vec::new(),
        Some(OneOrMany::One(s)) => vec![s],
        Some(OneOrMany::Many(v)) => v,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_indexed_and_named_template_paths() {
        let mut attrs = HashMap::new();
        attrs.insert(
            "relic".to_string(),
            serde_json::json!({
                "base_weapon": "Aeolian Scimitar",
                "beastmen": ["Zahar'ak Lancer", "Zahar'ak Pugilist", "Zahar'ak Thaumaturge"]
            }),
        );

        assert_eq!(
            resolve_template("{relic.beastmen[0]}", &attrs),
            "Zahar'ak Lancer"
        );
        assert_eq!(
            resolve_template("Hand in {relic.base_weapon} with materia", &attrs),
            "Hand in Aeolian Scimitar with materia"
        );
        assert_eq!(resolve_template("Chimera trial", &attrs), "Chimera trial");
    }

    #[test]
    fn leaves_unresolvable_paths_untouched() {
        let attrs = HashMap::new();
        assert_eq!(
            resolve_template("{relic.beastmen[0]}", &attrs),
            "{relic.beastmen[0]}"
        );
    }
}

pub fn resolve_template(template: &str, attrs: &HashMap<String, Value>) -> String {
    let mut result = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        result.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        match rest.find('}') {
            Some(end) => {
                let path = &rest[..end];
                match lookup_path(attrs, path) {
                    Some(resolved) => result.push_str(&resolved),
                    None => {
                        result.push('{');
                        result.push_str(path);
                        result.push('}');
                    }
                }
                rest = &rest[end + 1..];
            }
            None => {
                result.push('{');
                break;
            }
        }
    }
    result.push_str(rest);
    result
}

fn lookup_path(attrs: &HashMap<String, Value>, path: &str) -> Option<String> {
    let mut tokens: Vec<String> = Vec::new();
    for segment in path.split('.') {
        match segment.find('[') {
            Some(bracket_pos) => {
                let (name, rest) = segment.split_at(bracket_pos);
                tokens.push(name.to_string());
                tokens.push(
                    rest.trim_start_matches('[')
                        .trim_end_matches(']')
                        .to_string(),
                );
            }
            None => tokens.push(segment.to_string()),
        }
    }

    let mut current: Option<&Value> = None;
    for (i, token) in tokens.iter().enumerate() {
        current = if i == 0 {
            attrs.get(token.as_str())
        } else if let Ok(idx) = token.parse::<usize>() {
            current.and_then(|v| v.as_array()).and_then(|a| a.get(idx))
        } else {
            current
                .and_then(|v| v.as_object())
                .and_then(|o| o.get(token))
        };
        current?;
    }

    current.map(|v| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}

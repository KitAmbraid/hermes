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
    pub slot_rule: SlotRule,
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub duties: HashMap<String, String>,
    #[serde(default)]
    pub items: Vec<Item>,
    pub stages: Vec<Stage>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SlotRule {
    OneVariantPerStage,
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
pub struct Item {
    pub id: String,
    pub name: String,
    /// Where to go, as "Region - Zone - Aetheryte" (optionally "- NPC").
    pub source: Option<String>,
    /// Extra instructions, e.g. how the item is obtained there.
    pub note: Option<String>,
    pub cost: Option<ItemCost>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ItemCost {
    pub amount: u32,
    pub currency: String,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub costs: Vec<Cost>,
    pub requires: Option<String>,
    #[serde(default)]
    pub ordered: bool,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub costs: Vec<Cost>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: ObjectiveKind,
    pub name: String,
    pub target: Option<u32>,
    pub duty: Option<String>,
    /// Where to go, as "Region - Zone - Aetheryte" (or "Dungeon - Name" for duties).
    pub source: Option<String>,
    pub note: Option<String>,
    #[serde(default)]
    pub costs: Vec<Cost>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectiveKind {
    Check,
    Counter,
    Gauge,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Cost {
    pub item: Option<String>,
    pub currency: Option<String>,
    pub qty: u32,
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

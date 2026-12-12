use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Clone)]
pub struct Pack {
    pub pack: String,
    pub version: u32,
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

#[derive(Debug, Deserialize, Clone)]
pub struct Variant {
    pub id: String,
    #[serde(flatten)]
    pub attrs: HashMap<String, Value>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// Where to go, as "Region - Zone - Aetheryte" (optionally "- NPC").
    pub source: Option<String>,
    /// Extra instructions, e.g. how the item is obtained there.
    pub note: Option<String>,
    pub cost: Option<ItemCost>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ItemCost {
    pub amount: u32,
    pub currency: String,
}

#[derive(Debug, Deserialize, Clone)]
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

#[derive(Debug, Deserialize, Clone)]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub costs: Vec<Cost>,
}

#[derive(Debug, Deserialize, Clone)]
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

#[derive(Debug, Deserialize, Clone)]
pub struct Cost {
    pub item: Option<String>,
    pub currency: Option<String>,
    pub qty: u32,
}

/// Loads every pack in `dir`, once, at startup. Files that fail to parse
/// are skipped with a warning, as are packs whose id was already loaded.
/// A missing or unreadable directory yields no packs.
pub fn load_packs(dir: &Path) -> Vec<Pack> {
    let mut files = list_pack_files(dir);
    files.sort();
    let mut packs: Vec<Pack> = Vec::new();
    for path in files {
        match load_pack_from_file(&path) {
            Ok(p) if packs.iter().any(|q| q.pack == p.pack) => {
                eprintln!("skipping pack {path:?}: duplicate pack id {:?}", p.pack);
            }
            Ok(p) => packs.push(p),
            Err(e) => eprintln!("skipping pack {path:?}: {e}"),
        }
    }
    packs
}

pub fn list_pack_files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    matches!(p.extension().and_then(|e| e.to_str()), Some("yaml") | Some("yml"))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_pack_from_file(path: &Path) -> Result<Pack, String> {
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_yaml::from_str(&content).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_packs_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("packs")
    }

    #[test]
    fn load_packs_skips_invalid_and_duplicate_files() {
        let dir = std::env::temp_dir().join(format!("hermes-packs-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let zodiac = repo_packs_dir().join("ffxiv-zodiac.yaml");
        fs::copy(&zodiac, dir.join("a.yaml")).unwrap();
        fs::copy(&zodiac, dir.join("b.yml")).unwrap();
        fs::write(dir.join("broken.yaml"), "not: [a pack").unwrap();
        fs::write(dir.join("readme.txt"), "ignored").unwrap();

        let packs = load_packs(&dir);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].pack, "ffxiv-zodiac");
    }

    #[test]
    fn load_packs_from_missing_dir_is_empty() {
        let dir = std::env::temp_dir().join(format!("hermes-missing-{}", uuid::Uuid::new_v4()));
        assert!(load_packs(&dir).is_empty());
    }

    #[test]
    fn parses_the_zodiac_pack_fixture() {
        let path = repo_packs_dir().join("ffxiv-zodiac.yaml");
        let pack = load_pack_from_file(&path).expect("pack should parse");

        assert_eq!(pack.pack, "ffxiv-zodiac");
        assert_eq!(pack.slot_rule, SlotRule::OneVariantPerStage);
        assert_eq!(pack.variants.len(), 10);
        assert_eq!(pack.stages[0].id, "relic");
        assert!(pack.stages[0].requires.is_none());

        let zenith = pack.stages.iter().find(|s| s.id == "zenith").unwrap();
        assert_eq!(zenith.requires.as_deref(), Some("relic"));
        assert_eq!(zenith.objectives.len(), 1);
        assert_eq!(zenith.objectives[0].kind, ObjectiveKind::Counter);
        assert_eq!(zenith.objectives[0].target, Some(3));
        assert_eq!(zenith.objectives[0].costs[0].qty, 60);

        // Item costs are now steps of their own, with the total price as cost.
        let atma = pack.stages.iter().find(|s| s.id == "atma").unwrap();
        assert_eq!(atma.objectives.len(), 12);
        assert!(atma.costs.is_empty());
        let novus = pack.stages.iter().find(|s| s.id == "novus").unwrap();
        let ink = novus.objectives.iter().find(|o| o.id == "superior_enchanted_ink").unwrap();
        assert_eq!(ink.target, Some(3));
        assert_eq!(ink.costs[0].qty, 75);

        let animus = pack.stages.iter().find(|s| s.id == "animus").unwrap();
        assert_eq!(animus.groups.len(), 9);
    }

    #[test]
    fn parses_item_source_note_and_cost() {
        let path = repo_packs_dir().join("ffxiv-zodiac.yaml");
        let pack = load_pack_from_file(&path).expect("pack should parse");

        let resin = pack.items.iter().find(|i| i.id == "allagan_resin").unwrap();
        assert_eq!(
            resin.source.as_deref(),
            Some("Thanalan - Southern Thanalan - Forgotten Springs")
        );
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
    fn unknown_slot_rule_fails_to_parse() {
        let yaml = "pack: bad\nversion: 1\nslot_rule: something_else\nvariants: []\nstages: []\n";
        assert!(serde_yaml::from_str::<Pack>(yaml).is_err());
    }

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
        assert_eq!(resolve_template("{relic.beastmen[0]}", &attrs), "{relic.beastmen[0]}");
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
                tokens.push(rest.trim_start_matches('[').trim_end_matches(']').to_string());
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
            current.and_then(|v| v.as_object()).and_then(|o| o.get(token))
        };
        current?;
    }

    current.map(|v| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}

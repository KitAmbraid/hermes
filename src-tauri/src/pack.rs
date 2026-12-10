use serde::Deserialize;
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
    pub source: String,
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
    #[serde(default)]
    pub default_order: Vec<String>,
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
    #[serde(default)]
    pub costs: Vec<Cost>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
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

pub fn packs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("packs")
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

    #[test]
    fn parses_the_zodiac_pack_fixture() {
        let path = packs_dir().join("ffxiv-zodiac.yaml");
        let pack = load_pack_from_file(&path).expect("pack should parse");

        assert_eq!(pack.pack, "ffxiv-zodiac");
        assert_eq!(pack.slot_rule, SlotRule::OneVariantPerStage);
        assert_eq!(pack.variants.len(), 10);
        assert_eq!(pack.stages[0].id, "relic");
        assert!(pack.stages[0].requires.is_none());

        let zenith = pack.stages.iter().find(|s| s.id == "zenith").unwrap();
        assert_eq!(zenith.requires.as_deref(), Some("relic"));
        assert!(zenith.objectives.is_empty());

        let animus = pack.stages.iter().find(|s| s.id == "animus").unwrap();
        assert_eq!(animus.groups.len(), 9);
    }

    #[test]
    fn unknown_slot_rule_fails_to_parse() {
        let yaml = "pack: bad\nversion: 1\nslot_rule: something_else\nvariants: []\nstages: []\n";
        assert!(serde_yaml::from_str::<Pack>(yaml).is_err());
    }
}

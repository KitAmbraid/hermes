use crate::pack::{Pack, PackType};
use crate::validate::{Problem, declared_pack_id, locate_in_text, parse_pack};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashSet};
use std::hash::Hasher;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct LoadedPack {
    pub file_name: String,
    pub size: u64,
    pub pack: Arc<Pack>,
}

#[derive(Debug, Clone)]
pub struct FailedFile {
    pub file_name: String,
    pub problems: Vec<Problem>,
    pub declared_id: Option<String>,
}

#[derive(Debug, Clone)]
pub enum PackEntry {
    Loaded(LoadedPack),
    Failed(FailedFile),
}

impl PackEntry {
    pub fn file_name(&self) -> &str {
        match self {
            PackEntry::Loaded(l) => &l.file_name,
            PackEntry::Failed(f) => &f.file_name,
        }
    }
}

/// Every pack file in the packs folder, loaded or failed, sorted by file name.
#[derive(Debug, Clone, Default)]
pub struct PackRegistry {
    pub entries: Vec<PackEntry>,
}

/// Whether `path` ends in `.yaml` or `.yml`, in any letter case.
pub fn is_pack_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"))
}

/// The `.yaml`/`.yml` files in `dir` (any letter case), sorted by file name.
fn pack_files(dir: &Path) -> Vec<(String, std::path::PathBuf)> {
    let mut files: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| is_pack_file(p))
                .filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), p)))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn unreadable(file_name: String, reason: String) -> PackEntry {
    PackEntry::Failed(FailedFile {
        file_name,
        problems: vec![Problem {
            message: "Hermes couldn't read this file".to_string(),
            hint: Some(reason),
            line: 1,
            column: 1,
            path: String::new(),
        }],
        declared_id: None,
    })
}

impl PackRegistry {
    pub fn scan(dir: &Path) -> PackRegistry {
        let mut entries: Vec<PackEntry> = Vec::new();
        for (file_name, path) in pack_files(dir) {
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    entries.push(unreadable(file_name, e.to_string()));
                    continue;
                }
            };
            let size = bytes.len() as u64;
            let text = match String::from_utf8(bytes) {
                Ok(t) => t,
                Err(e) => {
                    entries.push(unreadable(file_name, e.to_string()));
                    continue;
                }
            };
            match parse_pack(&text) {
                Ok(pack) => {
                    let first = entries.iter().find_map(|e| match e {
                        PackEntry::Loaded(l) if l.pack.pack == pack.pack => {
                            Some(l.file_name.clone())
                        }
                        _ => None,
                    });
                    match first {
                        Some(first) => {
                            let (line, column) = locate_in_text(&text, "pack");
                            entries.push(PackEntry::Failed(FailedFile {
                                file_name,
                                problems: vec![Problem {
                                    message: format!(
                                        "Another file, {first}, already provides the pack \"{}\"",
                                        pack.pack
                                    ),
                                    hint: None,
                                    line,
                                    column,
                                    path: "pack".to_string(),
                                }],
                                declared_id: Some(pack.pack),
                            }));
                        }
                        None => entries.push(PackEntry::Loaded(LoadedPack {
                            file_name,
                            size,
                            pack: Arc::new(pack),
                        })),
                    }
                }
                Err(problems) => entries.push(PackEntry::Failed(FailedFile {
                    file_name,
                    problems,
                    declared_id: declared_pack_id(&text),
                })),
            }
        }
        PackRegistry { entries }
    }

    pub fn pack(&self, id: &str) -> Option<Arc<Pack>> {
        self.loaded()
            .find(|l| l.pack.pack == id)
            .map(|l| l.pack.clone())
    }

    pub fn loaded(&self) -> impl Iterator<Item = &LoadedPack> {
        self.entries.iter().filter_map(|e| match e {
            PackEntry::Loaded(l) => Some(l),
            _ => None,
        })
    }

    pub fn failed(&self) -> impl Iterator<Item = &FailedFile> {
        self.entries.iter().filter_map(|e| match e {
            PackEntry::Failed(f) => Some(f),
            _ => None,
        })
    }

    pub fn remove_file(&mut self, file_name: &str) {
        self.entries.retain(|e| e.file_name() != file_name);
    }

    /// Fails every loaded pack whose type differs from the same pack in
    /// `current`: trackers store progress under variant ids that wouldn't match.
    /// `dir` is where this registry's files are, to locate the `type` line.
    pub fn reject_type_changes(&mut self, current: &PackRegistry, dir: &Path) {
        for entry in &mut self.entries {
            let PackEntry::Loaded(l) = entry else {
                continue;
            };
            let Some(old) = current.pack(&l.pack.pack) else {
                continue;
            };
            if old.pack_type == l.pack.pack_type {
                continue;
            }
            let text = std::fs::read_to_string(dir.join(&l.file_name)).unwrap_or_default();
            *entry = PackEntry::Failed(FailedFile {
                file_name: l.file_name.clone(),
                problems: vec![type_change_problem(old.pack_type, l.pack.pack_type, &text)],
                declared_id: Some(l.pack.pack.clone()),
            });
        }
    }
}

/// The problem for a pack update that switches between variants and kanban.
pub fn type_change_problem(old: PackType, new: PackType, text: &str) -> Problem {
    let (line, column) = locate_in_text(text, "type");
    Problem {
        message: format!(
            "A pack can't change type (was {}, now {})",
            old.as_str(),
            new.as_str()
        ),
        hint: Some("Give it a new pack id instead.".to_string()),
        line,
        column,
        path: "type".to_string(),
    }
}

/// File name → content hash, for `.yaml`/`.yml` files only.
pub type Fingerprint = BTreeMap<String, u64>;

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    h.write(bytes);
    h.finish()
}

pub fn fingerprint(dir: &Path) -> Fingerprint {
    pack_files(dir)
        .into_iter()
        .map(|(name, path)| {
            let hash = std::fs::read(&path).map(|b| hash_bytes(&b)).unwrap_or(0);
            (name, hash)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstallTarget {
    pub file_name: String,
    pub replaces: Option<String>,
}

/// Where adding `pack_id` writes its file. `replaces` is the registry's Loaded
/// file for that id. The name never collides (ignoring letter case) with a
/// registry entry or a file `on_disk`, except that it may reuse `replaces`.
pub fn install_target<'a>(
    reg: &PackRegistry,
    pack_id: &str,
    on_disk: impl IntoIterator<Item = &'a str>,
) -> InstallTarget {
    let replaces = reg
        .loaded()
        .find(|l| l.pack.pack == pack_id)
        .map(|l| l.file_name.clone());
    let taken: HashSet<String> = reg
        .entries
        .iter()
        .map(|e| e.file_name().to_lowercase())
        .chain(on_disk.into_iter().map(str::to_lowercase))
        .collect();
    let plain = format!("{pack_id}.yaml");
    if let Some(old) = replaces.as_ref().filter(|r| r.eq_ignore_ascii_case(&plain)) {
        // Keep the existing spelling, so a case-insensitive disk sees one file.
        return InstallTarget {
            file_name: old.clone(),
            replaces,
        };
    }
    let file_name = std::iter::once(plain)
        .chain((2..).map(|n| format!("{pack_id}-{n}.yaml")))
        .find(|name| !taken.contains(&name.to_lowercase()))
        .expect("unbounded range");
    InstallTarget {
        file_name,
        replaces,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hermes-registry-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn zodiac() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../packs/test-variants.yaml"
        ))
        .unwrap()
    }

    #[test]
    fn scan_loads_valid_and_lists_failures_with_problems() {
        let dir = temp_dir();
        std::fs::write(dir.join("zodiac.yaml"), zodiac()).unwrap();
        std::fs::write(dir.join("broken.yaml"), "pack: x\nversion: nope\n").unwrap();
        std::fs::write(dir.join("readme.txt"), "hi").unwrap();
        let reg = PackRegistry::scan(&dir);
        assert_eq!(reg.entries.len(), 2);
        assert_eq!(reg.loaded().count(), 1);
        let failed: Vec<_> = reg.failed().collect();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].file_name, "broken.yaml");
        assert!(failed[0].problems[0].line >= 1);
        assert!(reg.pack("test-variants").is_some());
    }

    #[test]
    fn duplicate_id_second_file_fails_and_names_first() {
        let dir = temp_dir();
        std::fs::write(dir.join("a.yaml"), zodiac()).unwrap();
        std::fs::write(dir.join("b.yaml"), zodiac()).unwrap();
        let reg = PackRegistry::scan(&dir);
        assert_eq!(
            reg.loaded()
                .map(|l| l.file_name.as_str())
                .collect::<Vec<_>>(),
            ["a.yaml"]
        );
        let failed: Vec<_> = reg.failed().collect();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].file_name, "b.yaml");
        let p = &failed[0].problems[0];
        assert_eq!(
            p.message,
            "Another file, a.yaml, already provides the pack \"test-variants\""
        );
        assert_eq!(p.path, "pack");
        assert!(p.line >= 1);
    }

    #[test]
    fn unreadable_or_non_utf8_file_is_a_failed_entry() {
        let dir = temp_dir();
        std::fs::write(dir.join("a.yaml"), zodiac()).unwrap();
        std::fs::write(dir.join("bad.yaml"), [0xff, 0xfe, 0x00]).unwrap();
        let reg = PackRegistry::scan(&dir);
        assert_eq!(reg.loaded().count(), 1);
        let failed: Vec<_> = reg.failed().collect();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].file_name, "bad.yaml");
        let p = &failed[0].problems[0];
        assert_eq!(p.message, "Hermes couldn't read this file");
        assert!(p.hint.is_some());
        assert_eq!((p.line, p.column), (1, 1));
    }

    #[test]
    fn failed_file_does_not_shadow_valid_pack() {
        let dir = temp_dir();
        std::fs::write(dir.join("a.yaml"), "pack: test-variants\nversion: nope\n").unwrap();
        std::fs::write(dir.join("b.yaml"), zodiac()).unwrap();
        let reg = PackRegistry::scan(&dir);
        assert_eq!(
            reg.loaded()
                .map(|l| l.file_name.as_str())
                .collect::<Vec<_>>(),
            ["b.yaml"]
        );
        let failed: Vec<_> = reg.failed().collect();
        assert_eq!(failed[0].declared_id.as_deref(), Some("test-variants"));
    }

    #[test]
    fn fingerprint_changes_when_a_file_changes_or_appears() {
        let dir = temp_dir();
        std::fs::write(dir.join("a.yaml"), "one").unwrap();
        std::fs::write(dir.join("notes.txt"), "ignored").unwrap();
        let first = fingerprint(&dir);
        assert_eq!(first.keys().collect::<Vec<_>>(), ["a.yaml"]);
        assert_eq!(first, fingerprint(&dir));
        std::fs::write(dir.join("a.yaml"), "two").unwrap();
        let changed = fingerprint(&dir);
        assert_ne!(first, changed);
        std::fs::write(dir.join("b.yml"), "new").unwrap();
        assert_ne!(changed, fingerprint(&dir));
    }

    fn registry_with(files: &[(&str, &str)]) -> PackRegistry {
        let dir = temp_dir();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        PackRegistry::scan(&dir)
    }

    #[test]
    fn install_target_cases() {
        let z = zodiac();
        let target = |file: &str, replaces: Option<&str>| InstallTarget {
            file_name: file.to_string(),
            replaces: replaces.map(String::from),
        };
        let none: [&str; 0] = [];
        // New id.
        let reg = registry_with(&[]);
        assert_eq!(
            install_target(&reg, "test-variants", none),
            target("test-variants.yaml", None)
        );
        // Loaded as the canonical name.
        let reg = registry_with(&[("test-variants.yaml", &z)]);
        assert_eq!(
            install_target(&reg, "test-variants", none),
            target("test-variants.yaml", Some("test-variants.yaml"))
        );
        // Loaded under another name.
        let reg = registry_with(&[("wip.yaml", &z)]);
        assert_eq!(
            install_target(&reg, "test-variants", none),
            target("test-variants.yaml", Some("wip.yaml"))
        );
        // Canonical name taken by a Failed file.
        let reg = registry_with(&[("x.yaml", "nonsense: [")]);
        assert_eq!(install_target(&reg, "x", none), target("x-2.yaml", None));
        // Both taken.
        let reg = registry_with(&[("x.yaml", "nonsense: ["), ("x-2.yaml", "nonsense: [")]);
        assert_eq!(install_target(&reg, "x", none), target("x-3.yaml", None));
        // Canonical name taken by a file on disk the registry doesn't know yet.
        let reg = registry_with(&[]);
        assert_eq!(
            install_target(&reg, "x", ["x.yaml"]),
            target("x-2.yaml", None)
        );
    }

    #[test]
    fn install_target_ignores_letter_case() {
        let none: [&str; 0] = [];
        let target = |file: &str, replaces: Option<&str>| InstallTarget {
            file_name: file.to_string(),
            replaces: replaces.map(String::from),
        };
        // A Failed zodiac.yaml takes the name for id Zodiac.
        let reg = registry_with(&[("zodiac.yaml", "nonsense: [")]);
        assert_eq!(
            install_target(&reg, "Zodiac", none),
            target("Zodiac-2.yaml", None)
        );
        // So does an unknown X-2.YAML on disk.
        assert_eq!(
            install_target(&reg, "zodiac", ["ZODIAC-2.YAML"]),
            target("zodiac-3.yaml", None)
        );
        // A Loaded file differing only in case is reused under its own spelling.
        let z = zodiac();
        let reg = registry_with(&[("Test-Variants.yaml", &z)]);
        assert_eq!(
            install_target(&reg, "test-variants", ["Test-Variants.yaml"]),
            target("Test-Variants.yaml", Some("Test-Variants.yaml"))
        );
    }

    #[test]
    fn upper_case_extensions_are_scanned_and_fingerprinted() {
        let dir = temp_dir();
        std::fs::write(dir.join("Zodiac.YAML"), zodiac()).unwrap();
        std::fs::write(dir.join("other.Yml"), "nonsense: [").unwrap();
        let reg = PackRegistry::scan(&dir);
        assert_eq!(reg.loaded().count(), 1);
        assert_eq!(reg.failed().count(), 1);
        assert_eq!(
            fingerprint(&dir).keys().collect::<Vec<_>>(),
            ["Zodiac.YAML", "other.Yml"]
        );
    }
}

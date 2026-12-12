use crate::diff::{PackDiff, diff_packs};
use crate::registry::{Fingerprint, InstallTarget, PackRegistry, fingerprint};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind {
    New,
    Back,
    Changed,
    Gone,
    Broken,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackChange {
    pub pack_id: Option<String>,
    /// Pack name, or the file name for `Failed`.
    pub name: String,
    pub file_name: String,
    pub kind: ChangeKind,
    pub tracker_count: usize,
    pub diff: Option<PackDiff>,
    pub needs_confirm: bool,
}

/// What a reload would change, going from `current` to `next`.
pub fn compare_registries(
    current: &PackRegistry,
    next: &PackRegistry,
    tracker_counts: &HashMap<String, usize>,
) -> Vec<PackChange> {
    let trackers = |id: &str| tracker_counts.get(id).copied().unwrap_or(0);
    let mut changes = Vec::new();
    let mut broken_files: HashSet<&str> = HashSet::new();

    for old in current.loaded() {
        let id = old.pack.pack.as_str();
        let count = trackers(id);
        if let Some(new) = next.loaded().find(|n| n.pack.pack == id) {
            let diff = diff_packs(&old.pack, &new.pack);
            if diff.is_empty() {
                continue;
            }
            let needs_confirm = count > 0 && diff.affects_progress();
            changes.push(PackChange {
                pack_id: Some(id.to_string()),
                name: new.pack.name.clone(),
                file_name: new.file_name.clone(),
                kind: ChangeKind::Changed,
                tracker_count: count,
                diff: Some(diff),
                needs_confirm,
            });
        } else {
            let failed = next
                .failed()
                .find(|f| f.file_name == old.file_name || f.declared_id.as_deref() == Some(id));
            let (kind, file_name) = match failed {
                Some(f) => {
                    broken_files.insert(f.file_name.as_str());
                    (ChangeKind::Broken, f.file_name.clone())
                }
                None => (ChangeKind::Gone, old.file_name.clone()),
            };
            changes.push(PackChange {
                pack_id: Some(id.to_string()),
                name: old.pack.name.clone(),
                file_name,
                kind,
                tracker_count: count,
                diff: None,
                needs_confirm: count > 0,
            });
        }
    }

    for new in next.loaded() {
        let id = new.pack.pack.as_str();
        if current.loaded().any(|o| o.pack.pack == id) {
            continue;
        }
        let count = trackers(id);
        changes.push(PackChange {
            pack_id: Some(id.to_string()),
            name: new.pack.name.clone(),
            file_name: new.file_name.clone(),
            kind: if count > 0 {
                ChangeKind::Back
            } else {
                ChangeKind::New
            },
            tracker_count: count,
            diff: None,
            needs_confirm: false,
        });
    }

    for f in next.failed() {
        let unchanged = current
            .failed()
            .any(|c| c.file_name == f.file_name && c.problems == f.problems);
        if unchanged || broken_files.contains(f.file_name.as_str()) {
            continue;
        }
        changes.push(PackChange {
            pack_id: f.declared_id.clone(),
            name: f.file_name.clone(),
            file_name: f.file_name.clone(),
            kind: ChangeKind::Failed,
            tracker_count: 0,
            diff: None,
            needs_confirm: false,
        });
    }
    changes
}

pub struct Pending {
    pub token: String,
    pub folder: Fingerprint,
    pub action: PendingAction,
}

pub enum PendingAction {
    Reload {
        next: PackRegistry,
    },
    /// Built and applied by the add-pack flow.
    Install {
        source: PathBuf,
        source_hash: u64,
        target: InstallTarget,
    },
}

#[derive(Debug, PartialEq)]
pub enum ApplyError {
    Stale,
    Io(String),
}

/// Applies a confirmed preview, returning the registry that replaces the current one.
pub fn apply_pending(pending: Pending, dir: &Path) -> Result<PackRegistry, ApplyError> {
    if fingerprint(dir) != pending.folder {
        return Err(ApplyError::Stale);
    }
    match pending.action {
        PendingAction::Reload { next } => Ok(next),
        PendingAction::Install { .. } => Err(ApplyError::Io("install not supported yet".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::PackRegistry;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hermes-ops-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn zodiac() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../packs/ffxiv-zodiac.yaml"
        ))
        .unwrap()
    }

    fn scan(files: &[(&str, &str)]) -> PackRegistry {
        let dir = temp_dir();
        for (n, t) in files {
            std::fs::write(dir.join(n), t).unwrap();
        }
        PackRegistry::scan(&dir)
    }

    fn counts(n: usize) -> HashMap<String, usize> {
        HashMap::from([("ffxiv-zodiac".to_string(), n)])
    }

    /// The zodiac text with `from` replaced by `to` (asserting it was present).
    fn edited(from: &str, to: &str) -> String {
        let z = zodiac();
        assert!(z.contains(from), "fixture lacks {from:?}");
        z.replacen(from, to, 1)
    }

    /// The zodiac text without its "broken_weapon" objective.
    fn without_a_step() -> String {
        edited(
            "  - id: broken_weapon\n    type: check\n    name: Recover the broken weapon\n",
            "",
        )
    }

    #[test]
    fn cosmetic_edit_on_tracked_pack_needs_no_confirm() {
        let cur = scan(&[("z.yaml", &zodiac())]);
        let next = scan(&[(
            "z.yaml",
            &edited("name: Zodiac Weapons", "name: Zodiac Arms"),
        )]);
        let changes = compare_registries(&cur, &next, &counts(3));
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, ChangeKind::Changed);
        assert!(!changes[0].needs_confirm);
        assert_eq!(changes[0].tracker_count, 3);
    }

    #[test]
    fn removing_a_step_on_tracked_pack_needs_confirm() {
        let cur = scan(&[("z.yaml", &zodiac())]);
        let next = scan(&[("z.yaml", &without_a_step())]);
        assert_eq!(next.loaded().count(), 1, "edited pack must still load");
        let changes = compare_registries(&cur, &next, &counts(2));
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, ChangeKind::Changed);
        assert!(changes[0].needs_confirm);
        assert!(!changes[0].diff.as_ref().unwrap().steps_removed.is_empty());
    }

    #[test]
    fn same_edit_on_untracked_pack_needs_no_confirm() {
        let cur = scan(&[("z.yaml", &zodiac())]);
        let next = scan(&[("z.yaml", &without_a_step())]);
        let changes = compare_registries(&cur, &next, &HashMap::new());
        assert_eq!(changes.len(), 1);
        assert!(!changes[0].needs_confirm);
    }

    #[test]
    fn pack_becoming_broken_is_broken_and_needs_confirm_when_tracked() {
        let cur = scan(&[("z.yaml", &zodiac())]);
        let next = scan(&[("z.yaml", &edited("version:", "versionn:"))]);
        assert_eq!(next.failed().count(), 1);
        let changes = compare_registries(&cur, &next, &counts(1));
        assert_eq!(
            changes.len(),
            1,
            "failed file must not also be reported as Failed"
        );
        assert_eq!(changes[0].kind, ChangeKind::Broken);
        assert!(changes[0].needs_confirm);
        assert_eq!(changes[0].pack_id.as_deref(), Some("ffxiv-zodiac"));
        let untracked = compare_registries(&cur, &next, &HashMap::new());
        assert!(!untracked[0].needs_confirm);
    }

    #[test]
    fn deleted_file_is_gone() {
        let cur = scan(&[("z.yaml", &zodiac())]);
        let next = scan(&[]);
        let changes = compare_registries(&cur, &next, &counts(4));
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, ChangeKind::Gone);
        assert!(changes[0].needs_confirm);
        assert_eq!(changes[0].file_name, "z.yaml");
        assert!(!compare_registries(&cur, &next, &HashMap::new())[0].needs_confirm);
    }

    #[test]
    fn returning_id_with_trackers_is_back() {
        let cur = scan(&[]);
        let next = scan(&[("z.yaml", &zodiac())]);
        let back = compare_registries(&cur, &next, &counts(2));
        assert_eq!(back[0].kind, ChangeKind::Back);
        assert!(!back[0].needs_confirm);
        let new = compare_registries(&cur, &next, &HashMap::new());
        assert_eq!(new[0].kind, ChangeKind::New);
        assert!(!new[0].needs_confirm);
    }

    #[test]
    fn unchanged_failed_file_is_not_reported() {
        let cur = scan(&[("bad.yaml", "pack: x\nversion: nope\n")]);
        let next = scan(&[("bad.yaml", "pack: x\nversion: nope\n")]);
        assert!(compare_registries(&cur, &next, &HashMap::new()).is_empty());
        let newly = scan(&[
            ("bad.yaml", "pack: x\nversion: nope\n"),
            ("worse.yaml", "{"),
        ]);
        let changes = compare_registries(&cur, &newly, &HashMap::new());
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, ChangeKind::Failed);
        assert_eq!(changes[0].name, "worse.yaml");
        assert!(!changes[0].needs_confirm);
    }

    fn pending_for(dir: &Path) -> Pending {
        let folder = fingerprint(dir);
        Pending {
            token: "t".into(),
            folder,
            action: PendingAction::Reload {
                next: PackRegistry::scan(dir),
            },
        }
    }

    #[test]
    fn apply_reload_is_stale_after_folder_edit() {
        let dir = temp_dir();
        std::fs::write(dir.join("z.yaml"), zodiac()).unwrap();
        let pending = pending_for(&dir);
        std::fs::write(dir.join("z.yaml"), "edited").unwrap();
        assert!(matches!(
            apply_pending(pending, &dir),
            Err(ApplyError::Stale)
        ));
    }

    #[test]
    fn apply_reload_returns_next_registry_when_unchanged() {
        let dir = temp_dir();
        std::fs::write(dir.join("z.yaml"), zodiac()).unwrap();
        let pending = pending_for(&dir);
        let reg = apply_pending(pending, &dir).unwrap();
        assert!(reg.pack("ffxiv-zodiac").is_some());
    }
}

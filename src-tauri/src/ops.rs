use crate::diff::{PackDiff, diff_packs};
use crate::pack::Pack;
use crate::registry::{
    Fingerprint, InstallTarget, PackRegistry, fingerprint, hash_bytes, install_target,
};
use crate::validate::{Problem, parse_pack};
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
    /// Why the file fails to load: set for `Broken` and `Failed`, empty otherwise.
    pub problems: Vec<Problem>,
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
                problems: Vec::new(),
                needs_confirm,
            });
        } else {
            let failed = next
                .failed()
                .find(|f| f.file_name == old.file_name || f.declared_id.as_deref() == Some(id));
            let (kind, file_name, problems) = match failed {
                Some(f) => {
                    broken_files.insert(f.file_name.as_str());
                    (ChangeKind::Broken, f.file_name.clone(), f.problems.clone())
                }
                None => (ChangeKind::Gone, old.file_name.clone(), Vec::new()),
            };
            changes.push(PackChange {
                pack_id: Some(id.to_string()),
                name: old.pack.name.clone(),
                file_name,
                kind,
                tracker_count: count,
                diff: None,
                problems,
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
            problems: Vec::new(),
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
            problems: f.problems.clone(),
            needs_confirm: false,
        });
    }
    changes
}

#[derive(Debug)]
pub struct Pending {
    pub token: String,
    pub folder: Fingerprint,
    pub action: PendingAction,
}

#[derive(Debug)]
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
        PendingAction::Install {
            source,
            source_hash,
            target,
        } => install(dir, &source, source_hash, &target),
    }
}

fn install(
    dir: &Path,
    source: &Path,
    source_hash: u64,
    target: &InstallTarget,
) -> Result<PackRegistry, ApplyError> {
    let bytes = std::fs::read(source).map_err(|e| ApplyError::Io(e.to_string()))?;
    if hash_bytes(&bytes) != source_hash {
        return Err(ApplyError::Stale);
    }
    let tmp = dir.join(format!("{}.tmp", target.file_name));
    if let Err(e) = std::fs::write(&tmp, &bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(ApplyError::Io(e.to_string()));
    }
    if let Err(e) = std::fs::rename(&tmp, dir.join(&target.file_name)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(ApplyError::Io(e.to_string()));
    }
    if let Some(old) = target.replaces.as_ref().filter(|f| **f != target.file_name) {
        match std::fs::remove_file(dir.join(old)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                // Don't leave two files declaring one id.
                let _ = std::fs::remove_file(dir.join(&target.file_name));
                return Err(ApplyError::Io(e.to_string()));
            }
        }
    }
    Ok(PackRegistry::scan(dir))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackDetails {
    pub id: String,
    pub name: String,
    pub game: String,
    pub version: u32,
    pub stage_names: Vec<String>,
    pub variant_ids: Vec<String>,
}

impl PackDetails {
    fn of(pack: &Pack) -> Self {
        PackDetails {
            id: pack.pack.clone(),
            name: pack.name.clone(),
            game: pack.game.clone(),
            version: pack.version,
            stage_names: pack.stages.iter().map(|s| s.name.clone()).collect(),
            variant_ids: pack.variants.iter().map(|v| v.id.clone()).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub file_name: String,
    pub size_bytes: u64,
    /// The source's parent folder, with `$HOME` shown as `~`.
    pub folder: String,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AddPreview {
    Invalid {
        file_name: String,
        problems: Vec<Problem>,
    },
    New {
        token: String,
        file: FileInfo,
        pack: PackDetails,
        trackers_waiting: usize,
        lookalike: Option<String>,
    },
    Update {
        token: String,
        file: FileInfo,
        installed: PackDetails,
        incoming: PackDetails,
        diff: PackDiff,
        tracker_count: usize,
        version_not_newer: bool,
        lookalike: Option<String>,
    },
    InFolder,
}

fn invalid(file_name: String, message: &str, hint: Option<String>, line: usize) -> AddPreview {
    AddPreview::Invalid {
        file_name,
        problems: vec![Problem {
            message: message.to_string(),
            hint,
            line,
            column: if line == 0 { 0 } else { 1 },
            path: String::new(),
        }],
    }
}

fn display_folder(folder: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty())
        && let Ok(rest) = folder.strip_prefix(&home)
    {
        return if rest.as_os_str().is_empty() {
            "~".to_string()
        } else {
            format!("~/{}", rest.display())
        };
    }
    folder.display().to_string()
}

/// Previews adding `source` to the packs folder `dir`. The returned `Pending`
/// (present for `New` and `Update`) installs it when applied.
pub fn preview_add(
    reg: &PackRegistry,
    dir: &Path,
    source: &Path,
    tracker_counts: &HashMap<String, usize>,
) -> (AddPreview, Option<Pending>) {
    let file_name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !matches!(
        source.extension().and_then(|e| e.to_str()),
        Some("yaml" | "yml")
    ) {
        return (
            invalid(file_name, "Only .yaml or .yml files can be added", None, 0),
            None,
        );
    }
    let parent = source.parent().unwrap_or(Path::new("."));
    if let (Ok(a), Ok(b)) = (parent.canonicalize(), dir.canonicalize())
        && a == b
    {
        return (AddPreview::InFolder, None);
    }
    // Fingerprint before reading the source: a later edit makes apply stale.
    let folder = fingerprint(dir);
    // Target and lookalike come from the folder as it is now, not the in-memory registry.
    let fresh = PackRegistry::scan(dir);
    let bytes = match std::fs::read(source) {
        Ok(b) => b,
        Err(e) => {
            let hint = Some(e.to_string());
            return (
                invalid(file_name, "Hermes couldn't read this file", hint, 1),
                None,
            );
        }
    };
    let source_hash = hash_bytes(&bytes);
    let size_bytes = bytes.len() as u64;
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => {
            let hint = Some(e.to_string());
            return (
                invalid(file_name, "Hermes couldn't read this file", hint, 1),
                None,
            );
        }
    };
    let incoming = match parse_pack(&text) {
        Ok(p) => p,
        Err(problems) => {
            return (
                AddPreview::Invalid {
                    file_name,
                    problems,
                },
                None,
            );
        }
    };
    let id = incoming.pack.clone();
    let count = tracker_counts.get(&id).copied().unwrap_or(0);
    let lookalike = fresh
        .failed()
        .find(|f| f.declared_id.as_deref() == Some(id.as_str()))
        .map(|f| f.file_name.clone());
    let file = FileInfo {
        file_name,
        size_bytes,
        folder: display_folder(parent),
    };
    let token = uuid::Uuid::new_v4().to_string();
    let preview = match reg.pack(&id) {
        Some(installed) => AddPreview::Update {
            token: token.clone(),
            file,
            installed: PackDetails::of(&installed),
            incoming: PackDetails::of(&incoming),
            diff: diff_packs(&installed, &incoming),
            tracker_count: count,
            version_not_newer: incoming.version <= installed.version,
            lookalike,
        },
        None => AddPreview::New {
            token: token.clone(),
            file,
            pack: PackDetails::of(&incoming),
            trackers_waiting: count,
            lookalike,
        },
    };
    let pending = Pending {
        token,
        folder,
        action: PendingAction::Install {
            source: source.to_path_buf(),
            source_hash,
            target: install_target(&fresh, &id),
        },
    };
    (preview, Some(pending))
}

/// Why a pack file could not be removed.
#[derive(Debug, PartialEq)]
pub enum RemoveFileError {
    /// The system trash refused the file; the caller may ask to delete permanently.
    TrashUnavailable,
    Io(String),
}

/// Sends `path` to the system trash, or deletes it for good when `permanent`.
pub fn remove_file(path: &Path, permanent: bool) -> Result<(), RemoveFileError> {
    if permanent {
        std::fs::remove_file(path).map_err(|e| RemoveFileError::Io(e.to_string()))
    } else {
        trash::delete(path).map_err(|_| RemoveFileError::TrashUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::PackRegistry;

    #[test]
    fn remove_file_permanent_deletes() {
        let dir = temp_dir();
        let file = dir.join("a.yaml");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(remove_file(&file, true), Ok(()));
        assert!(!file.exists());
        assert!(matches!(
            remove_file(&file, true),
            Err(RemoveFileError::Io(_))
        ));
    }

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
        assert!(!changes[0].problems.is_empty());
        assert!(changes[0].problems.iter().all(|p| p.line >= 1));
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
        assert!(!changes[0].problems.is_empty());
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

    fn add(dir: &Path, source: &Path, n: usize) -> (AddPreview, Option<Pending>) {
        preview_add(&PackRegistry::scan(dir), dir, source, &counts(n))
    }

    fn source_file(name: &str, text: &str) -> PathBuf {
        let d = temp_dir();
        let p = d.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn invalid_file_returns_every_problem_and_no_pending() {
        let dir = temp_dir();
        let text = edited("  requires: relic", "  requires: ghost").replacen(
            "  requires: zenith",
            "  requires: phantom",
            1,
        );
        let src = source_file("bad.yaml", &text);
        let (preview, pending) = add(&dir, &src, 0);
        assert!(pending.is_none());
        match preview {
            AddPreview::Invalid {
                file_name,
                problems,
            } => {
                assert_eq!(file_name, "bad.yaml");
                assert!(problems.len() >= 2, "{problems:?}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn wrong_extension_is_invalid_line_zero() {
        let dir = temp_dir();
        let src = source_file("pack.txt", &zodiac());
        match add(&dir, &src, 0) {
            (AddPreview::Invalid { problems, .. }, None) => {
                assert_eq!(problems.len(), 1);
                assert_eq!(problems[0].message, "Only .yaml or .yml files can be added");
                assert_eq!(problems[0].line, 0);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn non_utf8_source_is_invalid() {
        let dir = temp_dir();
        let d = temp_dir();
        std::fs::write(d.join("x.yaml"), [0xff, 0xfe]).unwrap();
        match add(&dir, &d.join("x.yaml"), 0) {
            (AddPreview::Invalid { problems, .. }, None) => {
                assert_eq!(problems[0].message, "Hermes couldn't read this file");
                assert_eq!(problems[0].line, 1);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn new_id_is_new_with_details() {
        let dir = temp_dir();
        let src = source_file("z.yaml", &zodiac());
        match add(&dir, &src, 5) {
            (
                AddPreview::New {
                    pack,
                    trackers_waiting,
                    lookalike,
                    file,
                    ..
                },
                Some(_),
            ) => {
                assert_eq!(pack.id, "ffxiv-zodiac");
                assert_eq!(pack.stage_names.len(), 8);
                assert_eq!(pack.variant_ids.len(), 10);
                assert_eq!(trackers_waiting, 5);
                assert_eq!(lookalike, None);
                assert_eq!(file.file_name, "z.yaml");
                assert_eq!(file.size_bytes, zodiac().len() as u64);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn same_id_is_update_with_diff_and_version_not_newer() {
        let dir = temp_dir();
        std::fs::write(dir.join("ffxiv-zodiac.yaml"), zodiac()).unwrap();
        let src = source_file("z.yaml", &without_a_step());
        match add(&dir, &src, 2) {
            (
                AddPreview::Update {
                    diff,
                    tracker_count,
                    version_not_newer,
                    ..
                },
                Some(p),
            ) => {
                assert!(!diff.steps_removed.is_empty());
                assert_eq!(tracker_count, 2);
                assert!(version_not_newer);
                assert!(matches!(
                    p.action,
                    PendingAction::Install { ref target, .. }
                        if target.replaces.as_deref() == Some("ffxiv-zodiac.yaml")
                ));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn lookalike_failed_file_is_named() {
        let dir = temp_dir();
        std::fs::write(dir.join("mine.yaml"), "pack: ffxiv-zodiac\nversion: nope\n").unwrap();
        let src = source_file("z.yaml", &zodiac());
        match add(&dir, &src, 0) {
            (AddPreview::New { lookalike, .. }, Some(_)) => {
                assert_eq!(lookalike.as_deref(), Some("mine.yaml"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn file_inside_packs_dir_is_in_folder() {
        let dir = temp_dir();
        std::fs::write(dir.join("z.yaml"), zodiac()).unwrap();
        assert!(matches!(
            add(&dir, &dir.join("z.yaml"), 0),
            (AddPreview::InFolder, None)
        ));
    }

    #[test]
    fn install_copies_and_never_touches_source_or_failed_files() {
        let dir = temp_dir();
        std::fs::write(
            dir.join("ffxiv-zodiac.yaml"),
            "pack: ffxiv-zodiac\nversion: nope\n",
        )
        .unwrap();
        let src = source_file("z.yaml", &zodiac());
        let (_, pending) = add(&dir, &src, 0);
        let reg = apply_pending(pending.unwrap(), &dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("ffxiv-zodiac.yaml")).unwrap(),
            "pack: ffxiv-zodiac\nversion: nope\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("ffxiv-zodiac-2.yaml")).unwrap(),
            zodiac()
        );
        assert_eq!(std::fs::read_to_string(&src).unwrap(), zodiac());
        assert!(!dir.join("ffxiv-zodiac-2.yaml.tmp").exists());
        assert_eq!(reg.loaded().count(), 1);
        assert_eq!(reg.failed().count(), 1);
    }

    #[test]
    fn update_from_differently_named_file_removes_old_loaded_file() {
        let dir = temp_dir();
        std::fs::write(dir.join("wip.yaml"), zodiac()).unwrap();
        let src = source_file("new.yaml", &without_a_step());
        let (_, pending) = add(&dir, &src, 0);
        let reg = apply_pending(pending.unwrap(), &dir).unwrap();
        assert!(!dir.join("wip.yaml").exists());
        assert!(dir.join("ffxiv-zodiac.yaml").exists());
        assert_eq!(reg.loaded().count(), 1);
        assert_eq!(reg.loaded().next().unwrap().file_name, "ffxiv-zodiac.yaml");
    }

    #[test]
    fn same_named_failed_file_added_after_scan_is_not_overwritten() {
        let dir = temp_dir();
        let reg = PackRegistry::scan(&dir);
        let broken = "pack: ffxiv-zodiac\nversion: nope\n";
        std::fs::write(dir.join("ffxiv-zodiac.yaml"), broken).unwrap();
        let src = source_file("z.yaml", &zodiac());
        let (preview, pending) = preview_add(&reg, &dir, &src, &HashMap::new());
        match preview {
            AddPreview::New { lookalike, .. } => {
                assert_eq!(lookalike.as_deref(), Some("ffxiv-zodiac.yaml"));
            }
            other => panic!("{other:?}"),
        }
        let pending = pending.unwrap();
        match &pending.action {
            PendingAction::Install { target, .. } => {
                assert_eq!(target.file_name, "ffxiv-zodiac-2.yaml");
                assert_eq!(target.replaces, None);
            }
            _ => panic!("expected install"),
        }
        apply_pending(pending, &dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("ffxiv-zodiac.yaml")).unwrap(),
            broken
        );
    }

    #[test]
    fn failed_removal_of_old_file_rolls_back_the_new_one() {
        let dir = temp_dir();
        // A directory can't be removed with remove_file.
        std::fs::create_dir(dir.join("old.yaml")).unwrap();
        let src = source_file("z.yaml", &zodiac());
        let pending = Pending {
            token: "t".into(),
            folder: fingerprint(&dir),
            action: PendingAction::Install {
                source: src.clone(),
                source_hash: hash_bytes(zodiac().as_bytes()),
                target: InstallTarget {
                    file_name: "ffxiv-zodiac.yaml".into(),
                    replaces: Some("old.yaml".into()),
                },
            },
        };
        assert!(matches!(
            apply_pending(pending, &dir),
            Err(ApplyError::Io(_))
        ));
        assert!(!dir.join("ffxiv-zodiac.yaml").exists());
        assert!(!dir.join("ffxiv-zodiac.yaml.tmp").exists());
        assert!(dir.join("old.yaml").is_dir());
    }

    #[test]
    fn install_is_stale_if_source_changed() {
        let dir = temp_dir();
        let src = source_file("z.yaml", &zodiac());
        let (_, pending) = add(&dir, &src, 0);
        std::fs::write(&src, "changed").unwrap();
        assert_eq!(
            apply_pending(pending.unwrap(), &dir).unwrap_err(),
            ApplyError::Stale
        );
        assert!(!dir.join("ffxiv-zodiac.yaml").exists());
    }

    #[test]
    fn install_is_stale_if_folder_changed_after_preview() {
        let dir = temp_dir();
        let src = source_file("z.yaml", &zodiac());
        let (_, pending) = add(&dir, &src, 0);
        std::fs::write(dir.join("other.yaml"), "x").unwrap();
        assert_eq!(
            apply_pending(pending.unwrap(), &dir).unwrap_err(),
            ApplyError::Stale
        );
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

use crate::diff::{PackDiff, diff_packs};
use crate::pack::{Pack, PackType};
use crate::registry::{
    Fingerprint, InstallTarget, LoadedPack, PackEntry, PackRegistry, fingerprint, hash_bytes,
    install_target, is_pack_file, type_change_problem,
};
use crate::validate::{Problem, parse_pack};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

/// Applies a confirmed preview, returning the registry that replaces `current`.
/// An install builds on `current` rather than rescanning, so folder edits not yet
/// reviewed by a reload stay unapplied.
pub fn apply_pending(
    pending: Pending,
    dir: &Path,
    current: &PackRegistry,
) -> Result<PackRegistry, ApplyError> {
    if fingerprint(dir) != pending.folder {
        return Err(ApplyError::Stale);
    }
    match pending.action {
        PendingAction::Reload { next } => Ok(next),
        PendingAction::Install {
            source,
            source_hash,
            target,
        } => install(dir, current, &source, source_hash, &target, trash_or_delete),
    }
}

/// Removes a file the user agreed to replace: to the trash, or for good when
/// the trash is unavailable.
fn trash_or_delete(path: &Path) -> Result<(), RemoveFileError> {
    match remove_file(path, false) {
        Err(RemoveFileError::TrashUnavailable) => remove_file(path, true),
        other => other,
    }
}

fn install(
    dir: &Path,
    current: &PackRegistry,
    source: &Path,
    source_hash: u64,
    target: &InstallTarget,
    remove_old: fn(&Path) -> Result<(), RemoveFileError>,
) -> Result<PackRegistry, ApplyError> {
    let dest = dir.join(&target.file_name);
    if dest.parent() != Some(dir) {
        return Err(ApplyError::Io(format!(
            "\"{}\" isn't a file name inside the packs folder",
            target.file_name
        )));
    }
    let bytes = std::fs::read(source).map_err(|e| ApplyError::Io(e.to_string()))?;
    if hash_bytes(&bytes) != source_hash {
        return Err(ApplyError::Stale);
    }
    // Same bytes as the preview, so this parses unless the hash collided.
    let pack = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|t| parse_pack(t).ok())
        .ok_or(ApplyError::Stale)?;
    let tmp = dir.join(format!("{}.tmp", target.file_name));
    if let Err(e) = std::fs::write(&tmp, &bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(ApplyError::Io(e.to_string()));
    }
    if let Err(e) = std::fs::rename(&tmp, &dest) {
        let _ = std::fs::remove_file(&tmp);
        return Err(ApplyError::Io(e.to_string()));
    }
    if let Some(old) = target.replaces.as_ref().filter(|f| **f != target.file_name)
        && let Err(e) = remove_old(&dir.join(old))
    {
        // Don't leave two files declaring one id.
        let _ = std::fs::remove_file(&dest);
        return Err(ApplyError::Io(match e {
            RemoveFileError::TrashUnavailable => "the old pack file couldn't be removed".into(),
            RemoveFileError::Io(m) => m,
        }));
    }
    let mut next = current.clone();
    next.entries.retain(|e| {
        let name = e.file_name();
        name != target.file_name && Some(name) != target.replaces.as_deref()
    });
    next.entries.push(PackEntry::Loaded(LoadedPack {
        file_name: target.file_name.clone(),
        size: bytes.len() as u64,
        pack: Arc::new(pack),
    }));
    next.entries
        .sort_by(|a, b| a.file_name().cmp(b.file_name()));
    Ok(next)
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
            // A kanban pack's internal variant isn't one the user sees.
            variant_ids: match pack.pack_type {
                PackType::Variants => pack.variants.iter().map(|v| v.id.clone()).collect(),
                PackType::Kanban => Vec::new(),
            },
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
    if !is_pack_file(source) {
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
    // Only the lookalike warning looks at the folder as it is now; everything
    // else is judged against the loaded, reviewed registry.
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
    if let Some(installed) = reg.pack(&id)
        && installed.pack_type != incoming.pack_type
    {
        let problem = type_change_problem(installed.pack_type, incoming.pack_type, &text);
        return (
            AddPreview::Invalid {
                file_name: file.file_name,
                problems: vec![problem],
            },
            None,
        );
    }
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
    let target = install_target(reg, &id, folder.keys().map(String::as_str));
    let pending = Pending {
        token,
        folder,
        action: PendingAction::Install {
            source: source.to_path_buf(),
            source_hash,
            target,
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
/// A file that is already gone counts as removed.
pub fn remove_file(path: &Path, permanent: bool) -> Result<(), RemoveFileError> {
    let gone = |p: &Path| matches!(p.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound);
    if permanent {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(RemoveFileError::Io(e.to_string())),
            _ => Ok(()),
        }
    } else if gone(path) {
        Ok(())
    } else {
        trash::delete(path).or_else(|_| {
            if gone(path) {
                Ok(())
            } else {
                Err(RemoveFileError::TrashUnavailable)
            }
        })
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
    }

    #[test]
    fn removing_a_file_that_is_already_gone_succeeds() {
        let file = temp_dir().join("gone.yaml");
        assert_eq!(remove_file(&file, true), Ok(()));
        assert_eq!(remove_file(&file, false), Ok(()));
    }

    #[test]
    fn a_real_permanent_delete_failure_is_an_error() {
        let dir = temp_dir();
        // A directory can't be removed with remove_file.
        std::fs::create_dir(dir.join("d.yaml")).unwrap();
        assert!(matches!(
            remove_file(&dir.join("d.yaml"), true),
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
            "/../packs/test-variants.yaml"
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
        HashMap::from([("test-variants".to_string(), n)])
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
        assert_eq!(changes[0].pack_id.as_deref(), Some("test-variants"));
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
            apply_pending(pending, &dir, &PackRegistry::default()),
            Err(ApplyError::Stale)
        ));
    }

    /// Never the real trash in tests.
    fn delete(path: &Path) -> Result<(), RemoveFileError> {
        remove_file(path, true)
    }

    /// Applies an install the way `apply_pending` does, deleting instead of trashing.
    fn apply_install(
        pending: Pending,
        dir: &Path,
        current: &PackRegistry,
    ) -> Result<PackRegistry, ApplyError> {
        assert_eq!(fingerprint(dir), pending.folder, "stale");
        match pending.action {
            PendingAction::Install {
                source,
                source_hash,
                target,
            } => install(dir, current, &source, source_hash, &target, delete),
            _ => panic!("expected install"),
        }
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
                assert_eq!(pack.id, "test-variants");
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
        std::fs::write(dir.join("test-variants.yaml"), zodiac()).unwrap();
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
                        if target.replaces.as_deref() == Some("test-variants.yaml")
                ));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn lookalike_failed_file_is_named() {
        let dir = temp_dir();
        std::fs::write(
            dir.join("mine.yaml"),
            "pack: test-variants\nversion: nope\n",
        )
        .unwrap();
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
            dir.join("test-variants.yaml"),
            "pack: test-variants\nversion: nope\n",
        )
        .unwrap();
        let src = source_file("z.yaml", &zodiac());
        let current = PackRegistry::scan(&dir);
        let (_, pending) = preview_add(&current, &dir, &src, &HashMap::new());
        let reg = apply_pending(pending.unwrap(), &dir, &current).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("test-variants.yaml")).unwrap(),
            "pack: test-variants\nversion: nope\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("test-variants-2.yaml")).unwrap(),
            zodiac()
        );
        assert_eq!(std::fs::read_to_string(&src).unwrap(), zodiac());
        assert!(!dir.join("test-variants-2.yaml.tmp").exists());
        assert_eq!(reg.loaded().count(), 1);
        assert_eq!(reg.failed().count(), 1);
    }

    #[test]
    fn update_from_differently_named_file_removes_old_loaded_file() {
        let dir = temp_dir();
        std::fs::write(dir.join("wip.yaml"), zodiac()).unwrap();
        let src = source_file("new.yaml", &without_a_step());
        let current = PackRegistry::scan(&dir);
        let (_, pending) = preview_add(&current, &dir, &src, &HashMap::new());
        let reg = apply_install(pending.unwrap(), &dir, &current).unwrap();
        assert!(!dir.join("wip.yaml").exists());
        assert!(dir.join("test-variants.yaml").exists());
        assert_eq!(reg.entries.len(), 1);
        let loaded = reg.loaded().next().unwrap();
        assert_eq!(loaded.file_name, "test-variants.yaml");
        assert_eq!(loaded.size, without_a_step().len() as u64);
        let installed = reg.pack("test-variants").unwrap();
        assert!(diff_packs(&installed, &parse_pack(&without_a_step()).unwrap()).is_empty());
    }

    const MINI: &str = "pack: mini\nversion: 1\nname: Mini\ngame: Test Game\ntype: variants\nvariants:\n- id: A\nstages:\n- id: s1\n  name: Stage one\n  objectives:\n  - id: o1\n    type: check\n    name: Do it\n";

    #[test]
    fn add_does_not_apply_unreloaded_edits_to_other_packs() {
        let dir = temp_dir();
        std::fs::write(dir.join("z.yaml"), zodiac()).unwrap();
        let current = PackRegistry::scan(&dir);
        // Edited on disk, not reloaded yet.
        std::fs::write(dir.join("z.yaml"), without_a_step()).unwrap();
        let src = source_file("mini.yaml", MINI);
        let (preview, pending) = preview_add(&current, &dir, &src, &counts(3));
        assert!(matches!(preview, AddPreview::New { .. }), "{preview:?}");
        let reg = apply_pending(pending.unwrap(), &dir, &current).unwrap();
        let zodiac_now = reg.pack("test-variants").unwrap();
        assert!(Arc::ptr_eq(
            &zodiac_now,
            &current.pack("test-variants").unwrap()
        ));
        assert!(reg.pack("mini").is_some());
        assert_eq!(
            std::fs::read_to_string(dir.join("z.yaml")).unwrap(),
            without_a_step()
        );
        assert_eq!(
            reg.entries
                .iter()
                .map(|e| e.file_name())
                .collect::<Vec<_>>(),
            ["mini.yaml", "z.yaml"]
        );
    }

    #[test]
    fn unreloaded_draft_with_same_id_is_left_alone() {
        let dir = temp_dir();
        let current = PackRegistry::scan(&dir);
        std::fs::write(dir.join("draft.yaml"), zodiac()).unwrap();
        let src = source_file("z.yaml", &zodiac());
        let (preview, pending) = preview_add(&current, &dir, &src, &HashMap::new());
        assert!(matches!(preview, AddPreview::New { .. }), "{preview:?}");
        let reg = apply_pending(pending.unwrap(), &dir, &current).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("draft.yaml")).unwrap(),
            zodiac()
        );
        assert!(dir.join("test-variants.yaml").exists());
        assert_eq!(
            reg.entries
                .iter()
                .map(|e| e.file_name())
                .collect::<Vec<_>>(),
            ["test-variants.yaml"]
        );
    }

    #[test]
    fn unreloaded_file_on_the_canonical_name_is_not_overwritten() {
        let dir = temp_dir();
        let current = PackRegistry::scan(&dir);
        std::fs::write(dir.join("Test-Variants.YAML"), MINI).unwrap();
        let src = source_file("z.YAML", &zodiac());
        let (preview, pending) = preview_add(&current, &dir, &src, &HashMap::new());
        assert!(matches!(preview, AddPreview::New { .. }), "{preview:?}");
        apply_pending(pending.unwrap(), &dir, &current).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("Test-Variants.YAML")).unwrap(),
            MINI
        );
        assert!(dir.join("test-variants-2.yaml").exists());
    }

    #[test]
    fn install_refuses_a_target_outside_the_packs_folder() {
        let dir = temp_dir();
        let src = source_file("z.yaml", &zodiac());
        for name in ["../escaped.yaml", "/tmp/abs.yaml", "a/b.yaml", ""] {
            let target = InstallTarget {
                file_name: name.into(),
                replaces: None,
            };
            let result = install(
                &dir,
                &PackRegistry::default(),
                &src,
                hash_bytes(zodiac().as_bytes()),
                &target,
                delete,
            );
            assert!(matches!(result, Err(ApplyError::Io(_))), "{name}");
        }
        assert!(!dir.parent().unwrap().join("escaped.yaml").exists());
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
    }

    #[test]
    fn same_named_failed_file_added_after_scan_is_not_overwritten() {
        let dir = temp_dir();
        let reg = PackRegistry::scan(&dir);
        let broken = "pack: test-variants\nversion: nope\n";
        std::fs::write(dir.join("test-variants.yaml"), broken).unwrap();
        let src = source_file("z.yaml", &zodiac());
        let (preview, pending) = preview_add(&reg, &dir, &src, &HashMap::new());
        match preview {
            AddPreview::New { lookalike, .. } => {
                assert_eq!(lookalike.as_deref(), Some("test-variants.yaml"));
            }
            other => panic!("{other:?}"),
        }
        let pending = pending.unwrap();
        match &pending.action {
            PendingAction::Install { target, .. } => {
                assert_eq!(target.file_name, "test-variants-2.yaml");
                assert_eq!(target.replaces, None);
            }
            _ => panic!("expected install"),
        }
        apply_pending(pending, &dir, &reg).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("test-variants.yaml")).unwrap(),
            broken
        );
    }

    #[test]
    fn failed_removal_of_old_file_rolls_back_the_new_one() {
        let dir = temp_dir();
        std::fs::write(dir.join("old.yaml"), zodiac()).unwrap();
        let current = PackRegistry::scan(&dir);
        let src = source_file("z.yaml", &zodiac());
        let target = InstallTarget {
            file_name: "test-variants.yaml".into(),
            replaces: Some("old.yaml".into()),
        };
        let result = install(
            &dir,
            &current,
            &src,
            hash_bytes(zodiac().as_bytes()),
            &target,
            |_| Err(RemoveFileError::Io("locked".into())),
        );
        assert_eq!(result.unwrap_err(), ApplyError::Io("locked".into()));
        assert!(!dir.join("test-variants.yaml").exists());
        assert!(!dir.join("test-variants.yaml.tmp").exists());
        assert!(dir.join("old.yaml").exists());
    }

    #[test]
    fn install_is_stale_if_source_changed() {
        let dir = temp_dir();
        let src = source_file("z.yaml", &zodiac());
        let (_, pending) = add(&dir, &src, 0);
        std::fs::write(&src, "changed").unwrap();
        assert_eq!(
            apply_pending(pending.unwrap(), &dir, &PackRegistry::default()).unwrap_err(),
            ApplyError::Stale
        );
        assert!(!dir.join("test-variants.yaml").exists());
    }

    #[test]
    fn install_is_stale_if_folder_changed_after_preview() {
        let dir = temp_dir();
        let src = source_file("z.yaml", &zodiac());
        let (_, pending) = add(&dir, &src, 0);
        std::fs::write(dir.join("other.yaml"), "x").unwrap();
        assert_eq!(
            apply_pending(pending.unwrap(), &dir, &PackRegistry::default()).unwrap_err(),
            ApplyError::Stale
        );
    }

    #[test]
    fn apply_reload_returns_next_registry_when_unchanged() {
        let dir = temp_dir();
        std::fs::write(dir.join("z.yaml"), zodiac()).unwrap();
        let pending = pending_for(&dir);
        let reg = apply_pending(pending, &dir, &PackRegistry::default()).unwrap();
        assert!(reg.pack("test-variants").is_some());
    }

    const MINI_KANBAN: &str = "pack: mini\nversion: 2\nname: Mini\ngame: Test Game\ntype: kanban\nstages:\n- id: s1\n  name: Stage one\n  objectives:\n  - id: o1\n    type: check\n    name: Do it\n";

    fn mini_counts(n: usize) -> HashMap<String, usize> {
        HashMap::from([("mini".to_string(), n)])
    }

    #[test]
    fn type_change_on_reload_is_refused() {
        let dir = temp_dir();
        std::fs::write(dir.join("mini.yaml"), MINI).unwrap();
        let current = PackRegistry::scan(&dir);
        std::fs::write(dir.join("mini.yaml"), MINI_KANBAN).unwrap();
        let mut next = PackRegistry::scan(&dir);
        next.reject_type_changes(&current, &dir);

        assert!(next.pack("mini").is_none());
        let failed = next.failed().next().unwrap();
        assert_eq!(failed.declared_id.as_deref(), Some("mini"));

        let changes = compare_registries(&current, &next, &mini_counts(1));
        assert_eq!(changes.len(), 1, "{changes:?}");
        assert_eq!(changes[0].kind, ChangeKind::Broken);
        assert!(changes[0].needs_confirm);
        let p = &changes[0].problems[0];
        assert_eq!(
            p.message,
            "A pack can't change type (was variants, now kanban)"
        );
        assert_eq!(p.hint.as_deref(), Some("Give it a new pack id instead."));
        assert_eq!((p.path.as_str(), p.line), ("type", 5));
    }

    #[test]
    fn same_type_reload_is_untouched() {
        let dir = temp_dir();
        std::fs::write(dir.join("mini.yaml"), MINI).unwrap();
        let current = PackRegistry::scan(&dir);
        let mut next = PackRegistry::scan(&dir);
        next.reject_type_changes(&current, &dir);
        assert!(next.pack("mini").is_some());
    }

    #[test]
    fn type_change_on_add_is_invalid() {
        let dir = temp_dir();
        std::fs::write(dir.join("mini.yaml"), MINI).unwrap();
        let src = source_file("mini.yaml", MINI_KANBAN);
        let (preview, pending) =
            preview_add(&PackRegistry::scan(&dir), &dir, &src, &mini_counts(0));
        assert!(pending.is_none());
        match preview {
            AddPreview::Invalid { problems, .. } => {
                assert_eq!(problems.len(), 1);
                assert_eq!(
                    problems[0].message,
                    "A pack can't change type (was variants, now kanban)"
                );
                assert_eq!((problems[0].path.as_str(), problems[0].line), ("type", 5));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn kanban_details_list_no_variants() {
        let dir = temp_dir();
        let src = source_file("mini.yaml", MINI_KANBAN);
        match preview_add(&PackRegistry::scan(&dir), &dir, &src, &mini_counts(0)).0 {
            AddPreview::New { pack, .. } => assert!(pack.variant_ids.is_empty()),
            other => panic!("{other:?}"),
        }
    }
}

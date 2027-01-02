//! Backup record (BKUP), `.done` commit marker, remove-present cleanup,
//! rollback and launch recovery, all over a small filesystem trait so the
//! transaction rules are host-testable.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::hash::{fnv1a, fnv1a_update};

use crate::manifest::ROOTS;

pub const MAGIC: &[u8; 4] = b"BKUP";
pub const VERSION: u8 = 1;
pub const MAX_RECORD_BYTES: usize = 4096;
pub const MAX_BACKUPS_PER_RECORD: usize = 32;
pub const MAX_BACKUP_FILE_BYTES: usize = 384 * 1024;
pub const MAX_RECOVERY_RECORDS: usize = 8;
pub const MAX_TARGET_DIR: usize = 200;
pub const MAX_TARGET_APP: usize = 64;
pub const MAX_RELEASE_VERSION: usize = 32;
pub const MAX_FILE_NAME: usize = 64;

pub trait BackupIo {
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32;
    fn write(&mut self, path: &str, data: &[u8]) -> bool;
    fn delete(&mut self, path: &str) -> bool;
    fn list(&mut self, dir: &str) -> Option<Vec<String>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordFile {
    pub name: String,
    pub existed: bool,
    pub backup_index: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub target_dir: String,
    pub target_app: String,
    pub release_version: String,
    pub files: Vec<RecordFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoneState {
    Absent,
    Invalid,
    Valid,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitState {
    Clean,
    Pending,
    MarkerFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RollbackState {
    pub restored: bool,
    pub pending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryIssueKind {
    /// Uncommitted restore/marker retry failed: plugin stays quarantined.
    Quarantined,
    /// Committed update leftovers could not be cleaned yet.
    CleanupPending,
    /// Committed update marker removal failed; retry next launch.
    MarkerRetry,
    /// A record/`.done` was corrupt or could not be read safely.
    CorruptRecord,
    /// `.done` presence/content could not be checked safely (IO error).
    UncertainCommit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryIssue {
    pub kind: RecoveryIssueKind,
    pub label: String,
    pub folder: String,
}

#[derive(Clone, Debug, Default)]
pub struct RecoveryResult {
    pub restored: Vec<String>,
    pub issues: Vec<RecoveryIssue>,
    pub cleanup_pending: bool,
}

impl RecoveryResult {
    pub fn add_issue(&mut self, kind: RecoveryIssueKind, label: String, folder: String) {
        if let Ok(()) = self.issues.try_reserve(1) {
            self.issues.push(RecoveryIssue {
                kind,
                label,
                folder,
            });
        }
    }
}

pub fn join(dir: &str, name: &str) -> String {
    let mut out = String::new();
    if dir.is_empty() || dir == "/" {
        out.push('/');
        out.push_str(name);
    } else {
        out.push_str(dir.trim_end_matches('/'));
        out.push('/');
        out.push_str(name);
    }
    out
}

pub fn probe(io: &mut impl BackupIo, path: &str) -> bool {
    let mut byte = [0u8; 1];
    io.read_at(path, 0, &mut byte) >= 0
}

/// Deletes `path` if present; absent counts as success. Retries once on a
/// failed delete (R1).
pub fn remove_present(io: &mut impl BackupIo, path: &str) -> bool {
    if !probe(io, path) {
        return true;
    }
    for _ in 0..2 {
        if io.delete(path) || !probe(io, path) {
            return true;
        }
    }
    false
}

pub fn rune_hex(hash: u64) -> String {
    let mut out = String::new();
    for shift in (0..8).rev() {
        let nibble = ((hash >> (shift * 4)) & 0xf) as u8;
        out.push(char::from(if nibble < 10 {
            b'0' + nibble
        } else {
            b'a' + (nibble - 10)
        }));
    }
    out
}

pub fn make_id(target_dir: &str, app: &str, version: &str, nonce: u32) -> String {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for part in [target_dir, app, version] {
        hash = fnv1a_update(hash, part.as_bytes());
        hash = fnv1a_update(hash, &[0]);
    }
    hash = fnv1a_update(hash, &nonce.to_le_bytes());
    rune_hex(hash)
}

pub fn rec_name(id: &str) -> String {
    let mut out = String::from("bak-");
    out.push_str(id);
    out.push_str(".rec");
    out
}
pub fn done_name(id: &str) -> String {
    let mut out = String::from("bak-");
    out.push_str(id);
    out.push_str(".done");
    out
}
pub fn backup_name(id: &str, index: u8) -> String {
    let mut out = String::from("bak-");
    out.push_str(id);
    out.push('-');
    let mut digits = [0u8; 3];
    let mut len = 0usize;
    let mut value = index;
    loop {
        digits[len] = b'0' + (value % 10);
        len += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for i in (0..len).rev() {
        out.push(char::from(digits[i]));
    }
    out
}

fn valid_id8(id: &str) -> bool {
    id.len() == 8 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn parse_rec_name(name: &str) -> Option<String> {
    let id = name.strip_prefix("bak-")?.strip_suffix(".rec")?;
    valid_id8(id).then(|| String::from(id))
}
pub fn parse_done_name(name: &str) -> Option<String> {
    let id = name.strip_prefix("bak-")?.strip_suffix(".done")?;
    valid_id8(id).then(|| String::from(id))
}
/// Parses `bak-<8hex>-<index-decimal>`.
pub fn parse_backup_name(name: &str) -> Option<(String, u8)> {
    let rest = name.strip_prefix("bak-")?;
    let (id, index) = rest.split_once('-')?;
    if !valid_id8(id) || index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: u8 = index.parse().ok()?;
    Some((String::from(id), value))
}

/// Safe single-component allowlisted package file name for backup records.
/// Fixed package files plus validated icon names only; rejects traversal,
/// separators, dots, leading dots, controls/spaces and overlong names.
pub fn valid_record_file_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_FILE_NAME {
        return false;
    }
    if name == "." || name == ".." || name.starts_with('.') {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if name == "meta.tmp"
        || name.starts_with("_update")
        || lower.starts_with("rawicon.")
        || lower.starts_with("bak-")
        || lower.starts_with("ic-")
        || lower.starts_with("apps-cache.")
        || lower.ends_with(".tmp")
        || lower.ends_with(".part")
    {
        return false;
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return false;
    }
    if matches!(
        name,
        "manifest.json" | "app.bin" | "README.md" | "device.json" | "plugin.js" | "config.json"
    ) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg")
}

fn target_label(rec: &Record, fallback: &str) -> String {
    if rec.target_app.starts_with("bento-") {
        let title = crate::manifest::title_for_app(&rec.target_app);
        if title != "Bento plugin" {
            return String::from(title);
        }
    }
    if !rec.target_app.is_empty() {
        return rec.target_app.clone();
    }
    rec.target_dir
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| String::from(fallback))
}

fn folder_label(rec: &Record) -> String {
    rec.target_dir
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_default()
}

fn done_state_in_dir(
    io: &mut impl BackupIo,
    app_dir: &str,
    id: &str,
    names: Option<&[String]>,
) -> DoneState {
    let done = done_name(id);
    let exists = match names {
        Some(list) => list.iter().any(|n| n == &done),
        None => match io.list(app_dir) {
            Some(list) => list.iter().any(|n| n == &done),
            None => return DoneState::Error,
        },
    };
    if !exists {
        return DoneState::Absent;
    }
    read_done(io, &join(app_dir, &done))
}

fn push_str8(out: &mut Vec<u8>, s: &str, cap: usize) -> Option<()> {
    if s.len() > cap || s.len() > u8::MAX as usize {
        return None;
    }
    out.push(s.len() as u8);
    out.extend_from_slice(s.as_bytes());
    Some(())
}

pub fn encode_record(rec: &Record) -> Option<Vec<u8>> {
    if rec.files.len() > MAX_BACKUPS_PER_RECORD
        || rec.target_dir.is_empty()
        || rec.target_app.is_empty()
        || rec.release_version.is_empty()
        || rec.files.iter().any(|f| !valid_record_file_name(&f.name))
    {
        return None;
    }
    let mut out = Vec::new();
    if out.try_reserve_exact(256).is_err() {
        return None;
    }
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    push_str8(&mut out, &rec.target_dir, MAX_TARGET_DIR)?;
    push_str8(&mut out, &rec.target_app, MAX_TARGET_APP)?;
    push_str8(&mut out, &rec.release_version, MAX_RELEASE_VERSION)?;
    out.push(rec.files.len() as u8);
    for file in &rec.files {
        push_str8(&mut out, &file.name, MAX_FILE_NAME)?;
        out.push(u8::from(file.existed));
        out.push(file.backup_index);
    }
    if out.len() + 8 > MAX_RECORD_BYTES {
        return None;
    }
    let sum = fnv1a(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    Some(out)
}

pub fn decode_record(bytes: &[u8]) -> Option<Record> {
    if bytes.len() < 8 + 4 + 1 + 3 + 1 + 8 || bytes.len() > MAX_RECORD_BYTES {
        return None;
    }
    if &bytes[0..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let body_end = bytes.len() - 8;
    let expected = u64::from_le_bytes([
        bytes[body_end],
        bytes[body_end + 1],
        bytes[body_end + 2],
        bytes[body_end + 3],
        bytes[body_end + 4],
        bytes[body_end + 5],
        bytes[body_end + 6],
        bytes[body_end + 7],
    ]);
    if fnv1a(&bytes[..body_end]) != expected {
        return None;
    }
    let body = &bytes[..body_end];
    let mut at = 5usize;
    let target_dir = take_str8(body, &mut at, MAX_TARGET_DIR)?;
    let target_app = take_str8(body, &mut at, MAX_TARGET_APP)?;
    let release_version = take_str8(body, &mut at, MAX_RELEASE_VERSION)?;
    let count = *body.get(at)? as usize;
    at += 1;
    if count > MAX_BACKUPS_PER_RECORD
        || target_dir.is_empty()
        || target_app.is_empty()
        || release_version.is_empty()
    {
        return None;
    }
    let mut files = Vec::new();
    if files.try_reserve_exact(count).is_err() {
        return None;
    }
    for _ in 0..count {
        let name = take_str8(body, &mut at, MAX_FILE_NAME)?;
        let existed = *body.get(at)?;
        at += 1;
        let backup_index = *body.get(at)?;
        at += 1;
        if existed > 1 || !valid_record_file_name(&name) {
            return None;
        }
        files.push(RecordFile {
            name,
            existed: existed == 1,
            backup_index,
        });
    }
    if at != body.len() {
        return None;
    }
    Some(Record {
        target_dir,
        target_app,
        release_version,
        files,
    })
}

fn take_str8(bytes: &[u8], at: &mut usize, cap: usize) -> Option<String> {
    let len = *bytes.get(*at)? as usize;
    *at += 1;
    if len > cap {
        return None;
    }
    let slice = bytes.get(*at..*at + len)?;
    *at += len;
    let text = core::str::from_utf8(slice).ok()?;
    let mut out = String::new();
    out.try_reserve_exact(text.len()).ok()?;
    out.push_str(text);
    Some(out)
}

pub fn read_done(io: &mut impl BackupIo, path: &str) -> DoneState {
    let mut buf = [0u8; 2];
    let n = io.read_at(path, 0, &mut buf);
    if n < 0 {
        DoneState::Error
    } else if n == 1 && buf[0] == b'1' {
        DoneState::Valid
    } else {
        DoneState::Invalid
    }
}

/// Writes the exact `b"1"` commit marker and verifies its content; a partial
/// or failed write is removed.
pub fn write_done(io: &mut impl BackupIo, path: &str) -> bool {
    if !io.write(path, b"1") {
        let _ = remove_present(io, path);
        return false;
    }
    if read_done(io, path) == DoneState::Valid {
        true
    } else {
        let _ = remove_present(io, path);
        false
    }
}

fn read_bounded(io: &mut impl BackupIo, path: &str, max: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(max.min(1024)).is_err() {
        return None;
    }
    let mut offset = 0u32;
    let mut buf = [0u8; 4096];
    loop {
        let n = io.read_at(path, offset, &mut buf);
        if n < 0 {
            return None;
        }
        if n == 0 {
            return Some(out);
        }
        let n = n as usize;
        if out.len() + n > max {
            return None;
        }
        if out.capacity() < out.len() + n && out.try_reserve(n).is_err() {
            return None;
        }
        out.extend_from_slice(&buf[..n.min(buf.len())]);
        offset = offset.checked_add(n as u32)?;
    }
}

pub fn valid_target_dir(target_dir: &str, own_dir: Option<&str>) -> bool {
    if own_dir == Some(target_dir) {
        return true;
    }
    if target_dir.len() > MAX_TARGET_DIR || !target_dir.starts_with('/') {
        return false;
    }
    for root in ROOTS {
        let Some(rest) = target_dir.strip_prefix(root) else {
            continue;
        };
        let Some(child) = rest.strip_prefix('/') else {
            continue;
        };
        if child.is_empty()
            || child.contains('/')
            || child == "."
            || child == ".."
            || child.len() > MAX_TARGET_APP
            || child.bytes().any(|b| b < 0x20 || b == 0x7f)
        {
            continue;
        }
        return true;
    }
    false
}

/// Committed cleanup in the fixed R1 order:
/// `_update.zip` -> backups -> record confirmed absent -> `.done` last.
/// Never removes `.done` while a record remains.
pub fn cleanup_committed(io: &mut impl BackupIo, app_dir: &str, id: &str, rec: &Record) -> bool {
    let mut pending = false;
    let zip = join(app_dir, "_update.zip");
    if !remove_present(io, &zip) {
        pending = true;
    }
    for file in &rec.files {
        if !file.existed {
            continue;
        }
        let path = join(app_dir, &backup_name(id, file.backup_index));
        if !remove_present(io, &path) {
            return false;
        }
    }
    let record_path = join(app_dir, &rec_name(id));
    if !remove_present(io, &record_path) || probe(io, &record_path) {
        return false;
    }
    let done_path = join(app_dir, &done_name(id));
    if !remove_present(io, &done_path) {
        pending = true;
    }
    !pending
}

/// Commit-finalization after a valid `.done` has been written: remove the
/// non-self `.installing` marker, then run committed cleanup in R1 order.
pub fn finish_commit(
    io: &mut impl BackupIo,
    app_dir: &str,
    id: &str,
    rec: &Record,
    marker_path: Option<&str>,
) -> CommitState {
    if let Some(marker) = marker_path {
        if !remove_present(io, marker) {
            return CommitState::MarkerFailed;
        }
    }
    if cleanup_committed(io, app_dir, id, rec) {
        CommitState::Clean
    } else {
        CommitState::Pending
    }
}

/// Uncommitted cleanup after restore/marker removal: record first so a later
/// backup-delete failure can never leave a record without its backups
/// (remaining backups are orphans cleaned on the next launch).
fn remove_cleanup(io: &mut impl BackupIo, app_dir: &str, id: &str, rec: &Record) -> bool {
    let record_path = join(app_dir, &rec_name(id));
    if !remove_present(io, &record_path) || probe(io, &record_path) {
        return false;
    }
    let mut ok = true;
    for file in &rec.files {
        if file.existed && !remove_present(io, &join(app_dir, &backup_name(id, file.backup_index)))
        {
            ok = false;
        }
    }
    if !remove_present(io, &join(app_dir, "_update.zip")) {
        ok = false;
    }
    ok
}

/// Restores uncommitted backups, deletes new files, removes the marker after
/// restore, then cleans up. Never writes a valid `.done`.
pub fn rollback(
    io: &mut impl BackupIo,
    app_dir: &str,
    id: &str,
    rec: &Record,
    marker_path: Option<&str>,
) -> RollbackState {
    let done_state = done_state_in_dir(io, app_dir, id, None);
    let mut pending = false;
    match done_state {
        DoneState::Valid | DoneState::Error => {
            // Never roll back over a valid marker, and do not risk it on an
            // unreadable `.done`; keep records for next-launch retry.
            return RollbackState {
                restored: false,
                pending: true,
            };
        }
        DoneState::Invalid => {
            if !remove_present(io, &join(app_dir, &done_name(id))) {
                pending = true;
            }
        }
        DoneState::Absent => {}
    }
    for file in &rec.files {
        let target = join(&rec.target_dir, &file.name);
        if file.existed {
            let backup = join(app_dir, &backup_name(id, file.backup_index));
            let Some(bytes) = read_bounded(io, &backup, MAX_BACKUP_FILE_BYTES) else {
                return RollbackState {
                    restored: false,
                    pending: true,
                };
            };
            if !io.write(&target, &bytes) {
                return RollbackState {
                    restored: false,
                    pending: true,
                };
            }
        } else if !remove_present(io, &target) {
            return RollbackState {
                restored: false,
                pending: true,
            };
        }
    }
    if let Some(marker) = marker_path {
        if !remove_present(io, marker) {
            return RollbackState {
                restored: true,
                pending: true,
            };
        }
    }
    if !remove_cleanup(io, app_dir, id, rec) {
        pending = true;
    }
    RollbackState {
        restored: true,
        pending,
    }
}

fn restorable(io: &mut impl BackupIo, app_dir: &str, id: &str, rec: &Record) -> bool {
    for file in &rec.files {
        let target = join(&rec.target_dir, &file.name);
        if file.existed {
            let backup = join(app_dir, &backup_name(id, file.backup_index));
            let Some(bytes) = read_bounded(io, &backup, MAX_BACKUP_FILE_BYTES) else {
                return false;
            };
            if !io.write(&target, &bytes) {
                return false;
            }
        } else if !remove_present(io, &target) {
            return false;
        }
    }
    true
}

/// Launch recovery before scanning: committed records never restore (only
/// marker/cleanup), uncommitted records restore and clean up. Issues are
/// classified so callers only use reinstall copy for genuine quarantine.
pub fn recover(
    io: &mut impl BackupIo,
    app_dir: &str,
    own_dir: Option<&str>,
) -> Option<RecoveryResult> {
    let names = io.list(app_dir)?;
    let mut result = RecoveryResult::default();
    let mut rec_ids: Vec<String> = Vec::new();
    let mut rec_names: Vec<String> = Vec::new();
    for name in &names {
        if let Some(id) = parse_rec_name(name) {
            rec_ids.push(id.clone());
            if rec_names.len() < MAX_RECOVERY_RECORDS {
                rec_names.push(name.clone());
            }
        }
    }
    for name in &rec_names {
        let Some(id) = parse_rec_name(name) else {
            continue;
        };
        let rec_path = join(app_dir, name);
        let Some(bytes) = read_bounded(io, &rec_path, MAX_RECORD_BYTES) else {
            result.add_issue(
                RecoveryIssueKind::CorruptRecord,
                String::from("record"),
                String::new(),
            );
            continue;
        };
        let Some(rec) = decode_record(&bytes) else {
            result.add_issue(
                RecoveryIssueKind::CorruptRecord,
                String::from("record"),
                String::new(),
            );
            continue;
        };
        let label = target_label(&rec, name);
        let folder = folder_label(&rec);
        if !valid_target_dir(&rec.target_dir, own_dir) {
            result.add_issue(RecoveryIssueKind::CorruptRecord, label, folder);
            continue;
        }
        let is_self = rec.target_app == "bento-apps" || own_dir == Some(rec.target_dir.as_str());
        let marker_owned = if is_self {
            None
        } else {
            Some(join(&rec.target_dir, ".installing"))
        };
        let done_state = done_state_in_dir(io, app_dir, &id, Some(&names));
        match done_state {
            DoneState::Valid => {
                // Committed: never restore. Remove marker (if any), then cleanup.
                if let Some(marker) = marker_owned.as_deref() {
                    if probe(io, marker) && !remove_present(io, marker) {
                        result.add_issue(RecoveryIssueKind::MarkerRetry, label, folder);
                        continue;
                    }
                }
                if !cleanup_committed(io, app_dir, &id, &rec) {
                    result.cleanup_pending = true;
                    result.add_issue(RecoveryIssueKind::CleanupPending, label, folder);
                }
            }
            DoneState::Error => {
                result.add_issue(RecoveryIssueKind::UncertainCommit, label, folder);
            }
            DoneState::Invalid | DoneState::Absent => {
                // Invalid/empty/partial .done counts as uncommitted; remove it
                // safely before touching target files.
                if done_state == DoneState::Invalid
                    && !remove_present(io, &join(app_dir, &done_name(&id)))
                {
                    result.add_issue(RecoveryIssueKind::CorruptRecord, label, folder);
                    continue;
                }
                if !restorable(io, app_dir, &id, &rec) {
                    result.add_issue(RecoveryIssueKind::Quarantined, label, folder);
                    continue;
                }
                result.restored.push(rec.target_app.clone());
                if let Some(marker) = marker_owned.as_deref() {
                    if !remove_present(io, marker) {
                        result.add_issue(RecoveryIssueKind::Quarantined, label, folder);
                        continue;
                    }
                }
                if !remove_cleanup(io, app_dir, &id, &rec) {
                    result.cleanup_pending = true;
                    result.add_issue(RecoveryIssueKind::CleanupPending, label, folder);
                }
            }
        }
    }
    // Orphan cleanup: only validated own naming without a record file.
    let zip = join(app_dir, "_update.zip");
    let mut orphan_pending = false;
    if probe(io, &zip) && !remove_present(io, &zip) {
        orphan_pending = true;
    }
    for name in &names {
        if let Some(id) = parse_done_name(name) {
            if !rec_ids.iter().any(|r| r == &id) && !remove_present(io, &join(app_dir, name)) {
                orphan_pending = true;
            }
        } else if let Some((id, _)) = parse_backup_name(name) {
            if !rec_ids.iter().any(|r| r == &id) && !remove_present(io, &join(app_dir, name)) {
                orphan_pending = true;
            }
        }
    }
    if orphan_pending {
        result.cleanup_pending = true;
        result.add_issue(
            RecoveryIssueKind::CleanupPending,
            String::from("Bento Apps"),
            String::new(),
        );
    }
    Some(result)
}

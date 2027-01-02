//! Update job state machine: one-tick-ahead stages, download/verify/backup/
//! write/commit transaction, cancellation and progress data.

use alloc::string::String;
use alloc::vec::Vec;

use crate::backup::{self, Record, RecordFile};
use crate::device::{self, DeviceIo, FileSource};
use crate::manifest;
use crate::model::{self, Row};
use crate::package::{self, VerifiedPackage};

pub const MILESTONE_DOWNLOAD: u32 = 42;
pub const MILESTONE_VERIFY: u32 = 70;
pub const MILESTONE_WRITE: u32 = 92;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Connect,
    Download,
    Verify,
    Backup,
    Write,
    Commit,
    Next,
    Done,
}

pub struct UpdateJob {
    queue: Vec<Row>,
    index: usize,
    stage: Stage,
    stage_label: String,
    percent: Option<u32>,
    current_title: String,
    single: bool,
    wifi_ready: bool,
    app_dir: String,
    failed: usize,
    succeeded: usize,
    self_updated: bool,
    cleanup_pending: bool,
    cancelled: bool,
    notice: String,
    final_notice: String,
    swallow_back: bool,
    parked: bool,
    fail_write_armed: bool,
    zip_size: u32,
    package: Option<VerifiedPackage>,
    rec_id: String,
    rec: Option<Record>,
    target_dir: String,
    write_files: Vec<String>,
}

impl UpdateJob {
    pub fn update_all(rows: Vec<Row>, wifi_ready: bool, app_dir: String) -> Option<UpdateJob> {
        if rows.is_empty() {
            return None;
        }
        let mut job = UpdateJob {
            queue: rows,
            index: 0,
            stage: Stage::Connect,
            stage_label: String::new(),
            percent: None,
            current_title: String::new(),
            single: false,
            wifi_ready,
            app_dir,
            failed: 0,
            succeeded: 0,
            self_updated: false,
            cleanup_pending: false,
            cancelled: false,
            notice: String::new(),
            final_notice: String::new(),
            swallow_back: false,
            parked: false,
            fail_write_armed: device::fail_write(),
            zip_size: 0,
            package: None,
            rec_id: String::new(),
            rec: None,
            target_dir: String::new(),
            write_files: Vec::new(),
        };
        job.clean_temps();
        job.start_target();
        Some(job)
    }

    pub fn update_one(row: Row, wifi_ready: bool, app_dir: String) -> UpdateJob {
        let mut job = UpdateJob {
            queue: alloc::vec![row],
            index: 0,
            stage: Stage::Connect,
            stage_label: String::new(),
            percent: None,
            current_title: String::new(),
            single: true,
            wifi_ready,
            app_dir,
            failed: 0,
            succeeded: 0,
            self_updated: false,
            cleanup_pending: false,
            cancelled: false,
            notice: String::new(),
            final_notice: String::new(),
            swallow_back: false,
            parked: false,
            fail_write_armed: device::fail_write(),
            zip_size: 0,
            package: None,
            rec_id: String::new(),
            rec: None,
            target_dir: String::new(),
            write_files: Vec::new(),
        };
        job.clean_temps();
        job.start_target();
        job
    }

    fn clean_temps(&self) {
        for name in [
            "_update.zip",
            "meta.tmp",
            "rawicon.png",
            "rawicon.jpg",
            "rawicon.jpeg",
        ] {
            let _ = device::remove_present(&device::app_child(&self.app_dir, name));
        }
    }

    pub fn is_done(&self) -> bool {
        self.stage == Stage::Done
    }

    pub fn is_parked(&self) -> bool {
        self.parked
    }

    pub fn is_write_stage(&self) -> bool {
        self.stage == Stage::Write
    }

    pub fn total(&self) -> usize {
        self.queue.len().max(1)
    }
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn title(&self) -> &str {
        &self.current_title
    }
    pub fn stage_label(&self) -> &str {
        &self.stage_label
    }
    pub fn percent(&self) -> Option<u32> {
        self.percent
    }
    pub fn notice(&self) -> &str {
        &self.notice
    }
    pub fn swallow_back(&self) -> bool {
        self.swallow_back
    }
    pub fn wifi_ready(&self) -> bool {
        self.wifi_ready
    }

    fn current_row(&self) -> Option<&Row> {
        self.queue.get(self.index)
    }
    fn current_title_of(&self) -> String {
        self.current_row()
            .map(|r| r.title.clone())
            .unwrap_or_default()
    }
    fn current_is_self(&self) -> bool {
        self.current_row().is_some_and(|r| r.is_self())
    }

    fn start_target(&mut self) {
        self.package = None;
        self.rec = None;
        self.rec_id.clear();
        self.target_dir.clear();
        self.write_files.clear();
        self.zip_size = 0;
        self.parked = false;
        self.current_title = self.current_title_of();
        let _ = device::remove_present(&device::app_child(&self.app_dir, device::UPDATE_ZIP));
        if !self.wifi_ready {
            self.stage = Stage::Connect;
            self.stage_label = String::from("Connecting to Wi-Fi");
            self.percent = None;
        } else {
            self.begin_download();
        }
    }

    fn begin_download(&mut self) {
        self.stage = Stage::Download;
        self.stage_label = String::from("Downloading");
        self.percent = model::progress_percent(self.index, self.total(), Some(MILESTONE_DOWNLOAD));
    }

    fn verify_package_fail(&mut self) {
        let _ = device::remove_present(&device::app_child(&self.app_dir, device::UPDATE_ZIP));
        if self.single {
            let title = self.current_title_of();
            self.failed += 1;
            self.final_notice = model::verify_failure_notice(&title);
            self.finish_done();
        } else {
            self.failed += 1;
            self.stage = Stage::Next;
        }
    }

    fn update_fail(&mut self) {
        self.failed += 1;
        if self.single {
            let title = self.current_title_of();
            let is_self = self.current_is_self();
            self.final_notice = model::update_failure_notice(&title, is_self);
            self.finish_done();
        } else {
            self.stage = Stage::Next;
        }
    }

    fn finish_done(&mut self) {
        self.stage = Stage::Done;
        if self.cancelled {
            self.notice = String::from("Update cancelled.");
        } else if !self.final_notice.is_empty() {
            self.notice = self.final_notice.clone();
        } else if self.single {
            let title = self.current_title_of();
            let is_self = self.current_is_self();
            self.notice = model::update_failure_notice(&title, is_self);
        } else {
            self.notice = model::update_all_notice(
                self.succeeded,
                self.failed,
                self.self_updated,
                self.cleanup_pending,
            );
        }
    }

    fn cancel_job(&mut self) {
        let _ = device::remove_present(&device::app_child(&self.app_dir, device::UPDATE_ZIP));
        self.cancelled = true;
        self.swallow_back = true;
        self.notice = String::from("Update cancelled.");
        self.stage = Stage::Done;
    }

    fn cleanup_backup_partial(&mut self, id: &str, rec_paths: &[String]) {
        let _ = device::remove_present(&device::app_child(&self.app_dir, &backup::rec_name(id)));
        for path in rec_paths {
            let _ = device::remove_present(path);
        }
        let _ = device::remove_present(&device::app_child(&self.app_dir, device::UPDATE_ZIP));
    }

    pub fn step(&mut self) {
        if self.stage == Stage::Done {
            return;
        }
        if self.stage == Stage::Write && device::hold_write() {
            self.parked = true;
            return;
        }
        match self.stage {
            Stage::Connect => self.run_connect(),
            Stage::Download => self.run_download(),
            Stage::Verify => self.run_verify(),
            Stage::Backup => self.run_backup(),
            Stage::Write => self.run_write(),
            Stage::Commit => self.run_commit(),
            Stage::Next => self.run_next(),
            Stage::Done => {}
        }
    }

    fn run_connect(&mut self) {
        let result = device::connect_wifi();
        if result >= 0 {
            self.wifi_ready = true;
            self.begin_download();
            return;
        }
        let title = self.current_title_of();
        let is_self = self.current_is_self();
        self.failed = 0;
        self.succeeded = 0;
        self.self_updated = false;
        self.final_notice = model::connect_failure_notice(!self.single, &title, is_self);
        self.finish_done();
    }

    fn run_download(&mut self) {
        let Some(row) = self.current_row().cloned() else {
            self.finish_done();
            return;
        };
        let dest = device::app_child(&self.app_dir, device::UPDATE_ZIP);
        if row.asset_size as usize > package::MAX_ARCHIVE_BYTES {
            let _ = device::remove_present(&dest);
            self.verify_package_fail();
            return;
        }
        let code = device::fetch_to_sd_url(&row.asset_url, &dest);
        if code < 0 {
            let _ = device::remove_present(&dest);
            if code == -6 {
                self.cancel_job();
            } else {
                self.update_fail();
            }
            return;
        }
        let size = code as u32;
        if size == 0 || size as usize > package::MAX_ARCHIVE_BYTES {
            let _ = device::remove_present(&dest);
            self.verify_package_fail();
            return;
        }
        self.zip_size = size;
        self.stage = Stage::Verify;
        self.stage_label = String::from("Checking package");
        self.percent = model::progress_percent(self.index, self.total(), Some(MILESTONE_VERIFY));
    }

    fn run_verify(&mut self) {
        dessen_ui::frame::flush_painted();
        let Some(row) = self.current_row().cloned() else {
            self.finish_done();
            return;
        };
        let dest = device::app_child(&self.app_dir, device::UPDATE_ZIP);
        let source = FileSource { path: dest.clone() };
        let authoritative_title = row.authoritative_title().map(String::from);
        let authoritative_icon = row.authoritative_icon().map(String::from);
        match package::verify_package(
            &source,
            self.zip_size,
            &row.app,
            &row.latest_version,
            authoritative_title.as_deref(),
            authoritative_icon.as_deref(),
        ) {
            Ok(pkg) => {
                self.package = Some(pkg);
                self.stage = Stage::Backup;
                self.stage_label = String::from("Writing files");
                self.percent =
                    model::progress_percent(self.index, self.total(), Some(MILESTONE_WRITE));
            }
            Err(_) => {
                let _ = device::remove_present(&dest);
                self.verify_package_fail();
            }
        }
    }

    fn run_backup(&mut self) {
        dessen_ui::frame::flush_painted();
        let Some(row) = self.current_row().cloned() else {
            self.finish_done();
            return;
        };
        let Some(target) = row.target.as_ref() else {
            self.update_fail();
            return;
        };
        let Some(pkg) = self.package.clone() else {
            self.update_fail();
            return;
        };
        let target_dir = target.dir.clone();
        let is_self = target.is_self;
        // Transaction precheck: target folder still the expected plugin with
        // its expected manifest and no quarantine marker, before touching any
        // backup/record state.
        let marker = device::join_path(&target_dir, ".installing");
        let manifest_path = device::join_path(&target_dir, "manifest.json");
        let manifest_ok = !device::file_exists(&marker)
            && device::read_file_capped(&manifest_path, manifest::MAX_MANIFEST_BYTES)
                .ok()
                .is_some_and(|bytes| {
                    manifest::target_manifest_matches(
                        &row.app,
                        &target.folder,
                        &target.installed_version,
                        &bytes,
                    )
                });
        if !manifest_ok {
            let _ = device::remove_present(&device::app_child(&self.app_dir, device::UPDATE_ZIP));
            self.update_fail();
            return;
        }
        let mut write_files: Vec<String> = Vec::new();
        let target_config_exists =
            device::file_exists(&device::join_path(&target_dir, "config.json"));
        for file in pkg.write_order() {
            if !package::should_write_target_file(&file.name, target_config_exists) {
                continue;
            }
            write_files.push(file.name.clone());
        }
        let mut id = String::new();
        for nonce in 0u32..64 {
            let candidate = backup::make_id(&target_dir, &row.app, &row.latest_version, nonce);
            let rec_exists = device::file_exists(&device::app_child(
                &self.app_dir,
                &backup::rec_name(&candidate),
            ));
            let done_exists = device::file_exists(&device::app_child(
                &self.app_dir,
                &backup::done_name(&candidate),
            ));
            if !rec_exists && !done_exists {
                id = candidate;
                break;
            }
        }
        if id.is_empty() {
            self.update_fail();
            return;
        }
        let mut rec_files: Vec<RecordFile> = Vec::new();
        let mut created_backups: Vec<String> = Vec::new();
        for (idx, name) in write_files.iter().enumerate() {
            let target_path = device::join_path(&target_dir, name);
            let existed = device::file_exists(&target_path);
            let backup_index = idx as u8;
            if existed {
                let mut probe = [0u8; 1];
                let extended = device::read_at_path(
                    &target_path,
                    package::MAX_PACKAGE_FILE_BYTES as u32,
                    &mut probe,
                );
                if extended != 0 {
                    self.cleanup_backup_partial(&id, &created_backups);
                    self.update_fail();
                    return;
                }
                let bytes =
                    match device::read_file_capped(&target_path, package::MAX_PACKAGE_FILE_BYTES) {
                        Ok(bytes) => bytes,
                        Err(_) => {
                            self.cleanup_backup_partial(&id, &created_backups);
                            self.update_fail();
                            return;
                        }
                    };
                let backup_path =
                    device::app_child(&self.app_dir, &backup::backup_name(&id, backup_index));
                if !device::write_file(&backup_path, &bytes) {
                    self.cleanup_backup_partial(&id, &created_backups);
                    self.update_fail();
                    return;
                }
                created_backups.push(backup_path);
            }
            rec_files.push(RecordFile {
                name: name.clone(),
                existed,
                backup_index,
            });
        }
        let rec = Record {
            target_dir: target_dir.clone(),
            target_app: row.app.clone(),
            release_version: row.latest_version.clone(),
            files: rec_files,
        };
        let Some(bytes) = backup::encode_record(&rec) else {
            self.cleanup_backup_partial(&id, &created_backups);
            self.update_fail();
            return;
        };
        let rec_path = device::app_child(&self.app_dir, &backup::rec_name(&id));
        if !device::write_file(&rec_path, &bytes) {
            self.cleanup_backup_partial(&id, &created_backups);
            self.update_fail();
            return;
        }
        self.rec_id = id;
        self.rec = Some(rec);
        self.target_dir = target_dir;
        self.write_files = write_files;
        let _ = is_self;
        self.stage = Stage::Write;
        self.stage_label = String::from("Writing files");
        self.percent = model::progress_percent(self.index, self.total(), Some(MILESTONE_WRITE));
    }

    fn run_write(&mut self) {
        dessen_ui::frame::flush_painted();
        let Some(row) = self.current_row().cloned() else {
            self.finish_done();
            return;
        };
        let Some(target) = row.target.as_ref() else {
            self.update_fail();
            return;
        };
        let Some(pkg) = self.package.clone() else {
            self.update_fail();
            return;
        };
        let Some(rec) = self.rec.clone() else {
            self.update_fail();
            return;
        };
        let marker_path = if target.is_self {
            None
        } else {
            Some(device::join_path(&self.target_dir, ".installing"))
        };
        let marker_path = marker_path.clone();
        if let Some(marker) = marker_path.as_deref() {
            if !device::write_file(marker, b"1") {
                let _ = device::remove_present(marker);
                self.cleanup_backups_and_record(&rec);
                self.update_fail();
                return;
            }
        }
        let zip_path = device::app_child(&self.app_dir, device::UPDATE_ZIP);
        let source = FileSource {
            path: zip_path.clone(),
        };
        let order = pkg.write_order();
        let mut failed = false;
        for file in order {
            if !self.write_files.iter().any(|n| n == &file.name) {
                continue;
            }
            if self.fail_write_armed {
                self.fail_write_armed = false;
                failed = true;
                break;
            }
            let bytes = match package::extract_verified_file(&source, file) {
                Ok(bytes) => bytes,
                Err(_) => {
                    failed = true;
                    break;
                }
            };
            let target_path = device::join_path(&self.target_dir, &file.name);
            if !device::write_file(&target_path, &bytes) {
                failed = true;
                break;
            }
        }
        if failed {
            let state = backup::rollback(
                &mut DeviceIo,
                &self.app_dir,
                &self.rec_id,
                &rec,
                marker_path.as_deref(),
            );
            let _ = state;
            let _ = device::remove_present(&zip_path);
            self.update_fail();
            return;
        }
        let _ = target;
        self.stage = Stage::Commit;
        self.stage_label = String::from("Writing files");
        self.percent = model::progress_percent(self.index, self.total(), Some(MILESTONE_WRITE));
    }

    fn cleanup_backups_and_record(&mut self, rec: &Record) {
        let _ = device::remove_present(&device::app_child(
            &self.app_dir,
            &backup::rec_name(&self.rec_id),
        ));
        for file in &rec.files {
            if file.existed {
                let path = device::app_child(
                    &self.app_dir,
                    &backup::backup_name(&self.rec_id, file.backup_index),
                );
                let _ = device::remove_present(&path);
            }
        }
        let _ = device::remove_present(&device::app_child(&self.app_dir, device::UPDATE_ZIP));
    }

    fn run_commit(&mut self) {
        dessen_ui::frame::flush_painted();
        let Some(row) = self.current_row().cloned() else {
            self.finish_done();
            return;
        };
        let Some(rec) = self.rec.clone() else {
            self.update_fail();
            return;
        };
        let title = row.title.clone();
        let is_self = row.is_self();
        let done_path = device::app_child(&self.app_dir, &backup::done_name(&self.rec_id));
        if !backup::write_done(&mut DeviceIo, &done_path) {
            let marker_path = if is_self {
                None
            } else {
                Some(device::join_path(&self.target_dir, ".installing"))
            };
            let _ = backup::rollback(
                &mut DeviceIo,
                &self.app_dir,
                &self.rec_id,
                &rec,
                marker_path.as_deref(),
            );
            let _ = device::remove_present(&device::app_child(&self.app_dir, device::UPDATE_ZIP));
            self.update_fail();
            return;
        }
        let marker_path = if is_self {
            None
        } else {
            Some(device::join_path(&self.target_dir, ".installing"))
        };
        let state = backup::finish_commit(
            &mut DeviceIo,
            &self.app_dir,
            &self.rec_id,
            &rec,
            marker_path.as_deref(),
        );
        match state {
            backup::CommitState::Clean => {
                self.succeeded += 1;
                if is_self {
                    self.self_updated = true;
                }
                if self.single {
                    self.final_notice = model::single_update_notice(&title, is_self, false);
                }
                self.stage = Stage::Next;
            }
            backup::CommitState::Pending => {
                self.succeeded += 1;
                self.cleanup_pending = true;
                if is_self {
                    self.self_updated = true;
                }
                if self.single {
                    self.final_notice = model::single_update_notice(&title, is_self, true);
                }
                self.stage = Stage::Next;
            }
            backup::CommitState::MarkerFailed => {
                self.failed += 1;
                if self.single {
                    self.final_notice = model::marker_failure_notice(&title);
                    self.finish_done();
                } else {
                    self.stage = Stage::Next;
                }
            }
        }
    }

    fn run_next(&mut self) {
        if self.index + 1 < self.total() {
            self.index += 1;
            self.start_target();
        } else {
            if let Some(row) = self.current_row() {
                if row.is_self() {
                    // self_updated is set on commit; leave as is.
                }
            }
            self.finish_done();
        }
    }
}

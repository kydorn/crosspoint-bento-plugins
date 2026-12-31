//! The Firmware Downloader screens: the root settings/status list, the
//! device picker and folder prompt, and the pushed channel screen with its
//! download action and (for Nightly) the changelog.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use xpui::{
    Button, ButtonStyle, Either, Font, ForEach, LazyVStack, Modal, Modifiers, Renderer, Screen,
    Scrim, ScrollView, Size, Text, View, join, present, vstack, zstack,
};

use dessen_ui::frame::flush_painted;
use dessen_ui::progress::{ProgressModal, ProgressModalData, ProgressStep};
use dessen_ui::status::Status;
use xpui_dessen::system::{
    DSN_ERR_CANCELLED, DSN_ERR_DENIED, DSN_ERR_INVALID, DSN_ERR_IO, DSN_ERR_TOO_BIG,
    DSN_ERR_UNAVAILABLE,
};

use crate::config::{self, Config, DEVICES};
use crate::device;
use crate::online::{
    self, CHANNEL_COUNT, CHANNEL_NIGHTLY, CHANNEL_RC, CHANNEL_STABLE, Channel, Meta,
};
use crate::views::{
    self, CONTENT_INSET, DetailSkeleton, HeaderChrome, Heading, HintLine, HostHints, Row, TextLines,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheckStage {
    Idle,
    Wifi,
    Stable,
    Rc,
    Nightly,
}

#[derive(Clone, Copy)]
pub enum Msg {
    Step,
    OpenDevicePicker,
    DevicePicked(usize),
    PickerDismiss,
    EditFolder,
    Check,
    OpenChannel(usize),
    Prepare,
    Download,
    RunDownload,
}

pub struct Firmware {
    config: Config,
    channels: [Channel; CHANNEL_COUNT],
    changelog: Rc<String>,
    summary: Rc<String>,
    stage: CheckStage,
    hint: String,
    notice: String,
    picker_open: bool,
    status: Status,
    inset_top: i32,
}

impl Firmware {
    pub fn new() -> Firmware {
        let mut buf = [0u8; 256];
        let n = device::load_config(&mut buf);
        let saved = (n > 0).then(|| Config::parse(&buf[..n as usize])).flatten();
        let has_saved = saved.is_some();
        let detected = config::detect_device(&device::hardware());
        let mut config = saved.unwrap_or_default();
        match detected {
            Some(id) => config.device = String::from(id),
            None if !has_saved => config.device.clear(),
            None => {}
        }
        let unresolved = config.device.is_empty();
        let clock = device::load_clock();
        let status = device::load_status(clock);
        let inset_top = device::inset_top();
        let mut screen = Firmware {
            config,
            channels: core::array::from_fn(|_| Channel::pending()),
            changelog: Rc::new(String::new()),
            summary: Rc::new(String::new()),
            stage: CheckStage::Idle,
            hint: String::new(),
            notice: String::new(),
            picker_open: false,
            status,
            inset_top,
        };
        if unresolved {
            screen.channels =
                core::array::from_fn(|_| Channel::unavailable("Choose a device first."));
            screen.hint.push_str("Choose a device to check versions.");
        } else {
            screen.start_check();
        }
        screen
    }

    fn start_check(&mut self) {
        self.channels = core::array::from_fn(|_| Channel::pending());
        self.changelog = Rc::new(String::new());
        self.summary = Rc::new(String::new());
        self.stage = CheckStage::Wifi;
        self.hint.clear();
    }

    fn checking_progress(&self) -> ProgressModalData<'static> {
        let (index, percent, stage) = match self.stage {
            CheckStage::Wifi => (0usize, 0u32, "Connecting to Wi-Fi"),
            CheckStage::Stable => (0, 33, "Stable"),
            CheckStage::Rc => (1, 66, "Release candidate"),
            _ => (2, 100, "Nightly"),
        };
        ProgressModalData {
            operation: "Checking",
            step: (self.stage != CheckStage::Wifi).then_some(ProgressStep {
                label: "Version",
                index,
                total: CHANNEL_COUNT,
            }),
            title: "Firmware Downloader",
            stage,
            percent: Some(percent),
        }
    }

    fn save_config(&mut self) -> bool {
        let encoded = self.config.encode();
        if device::save_config(encoded.as_bytes()) {
            true
        } else {
            self.set_notice("Could not save config.json.");
            false
        }
    }

    fn set_notice(&mut self, message: &str) {
        self.notice.clear();
        self.notice.push_str(message);
    }

    fn finish_check(&mut self) {
        let mut errors = 0usize;
        for channel in &self.channels {
            if !channel.available() && channel.note.starts_with("Could not check") {
                errors += 1;
            }
        }
        self.hint.clear();
        if errors == CHANNEL_COUNT {
            self.hint.push_str("Could not check versions.");
        } else if errors > 0 {
            self.hint.push_str("Some versions could not be checked.");
        } else {
            self.hint.push_str("Versions checked.");
        }
    }

    fn run_step(&mut self) {
        match self.stage {
            CheckStage::Idle => {}
            CheckStage::Wifi => {
                let code = device::wifi_connect();
                if code < 0 {
                    let note = online::wifi_error_note(code);
                    for channel in &mut self.channels {
                        *channel = Channel::unavailable(&note);
                    }
                    self.stage = CheckStage::Idle;
                    self.finish_check();
                } else {
                    self.stage = CheckStage::Stable;
                }
            }
            stage => {
                let which = match stage {
                    CheckStage::Stable => CHANNEL_STABLE,
                    CheckStage::Rc => CHANNEL_RC,
                    _ => CHANNEL_NIGHTLY,
                };
                let url = match which {
                    CHANNEL_STABLE => online::STABLE_META,
                    CHANNEL_RC => online::RC_META,
                    _ => online::NIGHTLY_META,
                };
                let result = {
                    let id = self.config.device.as_str();
                    with_meta(url, id, which)
                };
                match result {
                    Ok(meta) => {
                        self.channels[which] = meta.channel;
                        if which == CHANNEL_NIGHTLY {
                            self.changelog = Rc::new(meta.changelog);
                            self.summary = Rc::new(meta.summary);
                        }
                    }
                    Err(note) => self.channels[which] = Channel::unavailable(&note),
                }
                self.stage = match which {
                    CHANNEL_STABLE => CheckStage::Rc,
                    CHANNEL_RC => CheckStage::Nightly,
                    _ => CheckStage::Idle,
                };
                if self.stage == CheckStage::Idle {
                    self.finish_check();
                }
            }
        }
    }

    fn edit_folder(&mut self) {
        let mut buf = [0u8; 130];
        let n = device::ask_text(b"Download folder", &mut buf);
        if n <= 0 {
            return;
        }
        let len = (n as usize).min(buf.len());
        let Ok(raw) = core::str::from_utf8(&buf[..len]) else {
            self.set_notice("Folder path is not valid text.");
            return;
        };
        match config::validate_dest_dir(raw) {
            Ok(clean) => {
                self.notice.clear();
                if clean != self.config.dest_dir {
                    self.config.dest_dir = clean;
                    let _ = self.save_config();
                }
            }
            Err(message) => self.set_notice(message),
        }
    }

    fn channel_row(&self, index: usize) -> Row<'_, Msg> {
        let channel = &self.channels[index];
        Row::new(online::channel_title(index), Msg::OpenChannel(index))
            .subtitle(channel.subtitle())
            .value(channel.version.as_str())
    }

    fn open_channel(&self, index: usize) {
        if index >= CHANNEL_COUNT {
            return;
        }
        present(ChannelScreen::new(
            index,
            self.channels[index].clone(),
            self.config.device.clone(),
            self.config.dest_dir.clone(),
            Rc::clone(&self.changelog),
            Rc::clone(&self.summary),
            (self.status, self.inset_top),
        ));
    }
}

fn with_meta(url: &str, device_id: &str, which: usize) -> Result<Meta, String> {
    let mut cache = [0u8; 256];
    let Some(len) = device::cache_path(&mut cache) else {
        return Err(String::from("Could not check: app folder unavailable."));
    };
    let path = &cache[..len];
    let code = device::fetch_to_sd(url, path);
    if code < 0 {
        return Err(online::fetch_error_note(code));
    }
    let reader = device::FileReader { path };
    online::parse_meta(&reader, device_id, which).map_err(online::json_error_note)
}

impl Screen for Firmware {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some("Firmware Downloader")
    }

    fn tick(&self) -> Option<Msg> {
        (self.stage != CheckStage::Idle).then_some(Msg::Step)
    }

    fn body(&self) -> impl View<Msg> {
        if self.stage != CheckStage::Idle {
            return Either::First(ProgressModal {
                data: self.checking_progress(),
                measured: Size::ZERO,
            });
        }
        let device = self
            .config
            .device
            .is_empty()
            .then(|| Row::new("Device", Msg::OpenDevicePicker).value("Choose device"));
        let rows = vstack![views::ROW_GAP;
            device,
            Row::new("Folder", Msg::EditFolder).value(self.config.dest_dir.as_str()),
            self.channel_row(CHANNEL_STABLE),
            self.channel_row(CHANNEL_RC),
            self.channel_row(CHANNEL_NIGHTLY),
        ];
        let notice = (!self.notice.is_empty()).then(|| Text::new(self.notice.as_str()).wrap());
        let content = ScrollView::new(vstack![16; rows, notice].padding(CONTENT_INSET)).flexible();
        let screen = vstack![0;
            HeaderChrome::new(self.status, self.inset_top, "Firmware Downloader")
                .refresh(Msg::Check),
            content,
            HintLine::new(self.hint.as_str()),
            HostHints,
        ];
        let current = config::device_index(&self.config.device).unwrap_or(0);
        let picker = self.picker_open.then(|| {
            Modal::picker("Device", DEVICES.iter().map(|device| device.label))
                .selected(current)
                .on_select(Msg::DevicePicked)
                .on_dismiss(Msg::PickerDismiss)
                .scrim(Scrim::Dim)
        });
        Either::Second(zstack![screen, picker])
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Step => self.run_step(),
            Msg::OpenDevicePicker => self.picker_open = true,
            Msg::DevicePicked(index) => {
                self.picker_open = false;
                let was_empty = self.config.device.is_empty();
                if let Some(device) = DEVICES.get(index) {
                    let changed = self.config.device != device.id;
                    if changed {
                        self.config.device = String::from(device.id);
                        self.notice.clear();
                        let _ = self.save_config();
                    }
                    if changed || was_empty {
                        self.start_check();
                    }
                }
            }
            Msg::PickerDismiss => self.picker_open = false,
            Msg::EditFolder => self.edit_folder(),
            Msg::Check => {
                if self.stage == CheckStage::Idle && !self.config.device.is_empty() {
                    self.start_check();
                }
            }
            Msg::OpenChannel(index) => self.open_channel(index),
            Msg::Prepare | Msg::Download | Msg::RunDownload => {}
        }
    }
}

impl Default for Firmware {
    fn default() -> Self {
        Firmware::new()
    }
}

pub struct ChannelScreen {
    index: usize,
    device_id: String,
    dest_dir: String,
    dest: String,
    channel: Channel,
    changelog: Rc<String>,
    summary: Rc<String>,
    changelog_entries: Vec<(usize, usize)>,
    changelog_lines: Vec<online::LineSpan>,
    summary_lines: Vec<online::LineSpan>,
    summary_line_height: i32,
    changelog_line_height: i32,
    version_text: String,
    size_text: String,
    dest_text: String,
    loading: bool,
    downloading: bool,
    pending_download: bool,
    downloaded: bool,
    result: String,
    status: Status,
    inset_top: i32,
}

impl ChannelScreen {
    fn new(
        index: usize,
        channel: Channel,
        device_id: String,
        dest_dir: String,
        changelog: Rc<String>,
        summary: Rc<String>,
        chrome: (Status, i32),
    ) -> ChannelScreen {
        let (status, inset_top) = chrome;
        let dest = if channel.available() {
            config::dest_path(&dest_dir, &channel.filename)
        } else {
            String::new()
        };
        let screen = ChannelScreen {
            index,
            device_id,
            dest_dir,
            dest,
            channel,
            changelog,
            summary,
            changelog_entries: Vec::new(),
            changelog_lines: Vec::new(),
            summary_lines: Vec::new(),
            summary_line_height: 0,
            changelog_line_height: 0,
            version_text: String::new(),
            size_text: String::new(),
            dest_text: String::new(),
            loading: true,
            downloading: false,
            pending_download: false,
            downloaded: false,
            result: String::new(),
            status,
            inset_top,
        };
        #[cfg(feature = "inspect")]
        let screen = {
            let mut screen = screen;
            screen.prepare();
            screen
        };
        screen
    }

    fn prepare(&mut self) {
        if !self.loading {
            return;
        }
        self.loading = false;
        if !self.channel.version.is_empty() {
            self.version_text = join!("Version ", self.channel.version.as_str());
        }
        if let Some(size) = self.channel.size {
            self.size_text = join!("Size ", online::format_size(size));
        }
        if !self.dest.is_empty() {
            self.dest_text = join!("Save to ", self.dest.as_str());
        }
        let width =
            (Renderer::screen_size().width - CONTENT_INSET.left - CONTENT_INSET.right).max(1);
        let body_font = Font::ui();
        self.summary_line_height = body_font.line_height();
        if !self.summary.is_empty() {
            self.summary_lines =
                online::wrapped_line_spans(&self.summary, width, |line| body_font.text_width(line));
        }
        let small_font = Font::ui_small();
        self.changelog_line_height = small_font.line_height();
        let entries = online::changelog_spans(&self.changelog);
        let mut lines = Vec::new();
        let mut groups = Vec::new();
        for (start, end) in entries {
            let first = lines.len();
            for mut span in online::wrapped_line_spans(&self.changelog[start..end], width, |line| {
                small_font.text_width(line)
            }) {
                span.start += start as u32;
                span.end += start as u32;
                lines.push(span);
            }
            if lines.len() > first {
                groups.push((first, lines.len()));
            }
        }
        self.changelog_lines = lines;
        self.changelog_entries = groups;
    }

    fn start_download(&mut self) {
        if self.downloading || !self.channel.available() {
            return;
        }
        self.downloading = true;
        self.pending_download = true;
        self.result = join!(
            "Downloading ",
            self.channel.filename.as_str(),
            "... This can take a minute."
        );
    }

    fn run_download(&mut self) {
        self.pending_download = false;
        if !device::folder_exists(&self.dest_dir) {
            self.result = join!(
                "Download folder ",
                self.dest_dir.as_str(),
                " does not exist. Create it on the SD card or change Folder."
            );
            self.downloading = false;
            return;
        }
        let wifi = device::wifi_connect();
        if wifi < 0 {
            self.result = if wifi == DSN_ERR_UNAVAILABLE {
                String::from(
                    "Download failed: no saved Wi-Fi network. Set one up in Settings > Network.",
                )
            } else {
                String::from(
                    "Download failed: could not connect to Wi-Fi. Check Settings > Network.",
                )
            };
            self.downloading = false;
            return;
        }
        let url = online::download_url(self.index, &self.device_id);
        let saved = device::fetch_to_sd(&url, self.dest.as_bytes());
        if saved > 0 {
            self.downloaded = true;
            self.result = join!(
                "Saved ",
                self.channel.filename.as_str(),
                " to ",
                self.dest.as_str(),
                " (",
                saved,
                " bytes). Now flash it under Settings > General > SD Card Firmware Update."
            );
        } else {
            self.result = match saved {
                DSN_ERR_CANCELLED => String::from("Download cancelled. No file was saved."),
                DSN_ERR_DENIED => {
                    String::from("Download failed: server refused the request. No file was saved.")
                }
                DSN_ERR_TOO_BIG => {
                    String::from("Download failed: file too large for the card. No file was saved.")
                }
                DSN_ERR_IO => String::from(
                    "Download failed: network or HTTP error. Check Wi-Fi and try again.",
                ),
                DSN_ERR_UNAVAILABLE => String::from(
                    "Download failed: Wi-Fi or storage unavailable. Check Wi-Fi and the card.",
                ),
                DSN_ERR_INVALID => {
                    String::from("Download failed: invalid request or path. No file was saved.")
                }
                0 => String::from("Download failed: no data was received. Try again."),
                code => join!("Download failed (error ", code, "). No file was saved."),
            };
        }
        self.downloading = false;
    }
}

impl Screen for ChannelScreen {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some(online::channel_title(self.index))
    }

    fn tick(&self) -> Option<Msg> {
        if self.loading {
            flush_painted();
            return Some(Msg::Prepare);
        }
        self.pending_download.then_some(Msg::RunDownload)
    }

    fn body(&self) -> impl View<Msg> {
        if self.loading {
            return Either::First(DetailSkeleton::new(
                self.status,
                self.inset_top,
                online::channel_title(self.index),
                self.index == CHANNEL_NIGHTLY
                    && (!self.summary.is_empty() || !self.changelog.is_empty()),
            ));
        }
        let filename = self
            .channel
            .available()
            .then(|| Text::new(self.channel.filename.as_str()).bold().wrap());
        let version =
            (!self.version_text.is_empty()).then(|| Text::new(self.version_text.as_str()));
        let size = (!self.size_text.is_empty()).then(|| Text::new(self.size_text.as_str()));
        let dest = self
            .channel
            .available()
            .then(|| Text::new(self.dest_text.as_str()).wrap());
        let label = if self.downloading {
            "Downloading..."
        } else if self.downloaded {
            "Download Again"
        } else {
            "Download"
        };
        let download = self
            .channel
            .available()
            .then(|| Button::new(label, Msg::Download).style(ButtonStyle::Prominent));
        let result = (!self.result.is_empty()).then(|| Text::new(self.result.as_str()).wrap());
        let unavailable =
            (!self.channel.available()).then(|| Text::new(self.channel.note.as_str()).wrap());
        let nightly = (self.index == CHANNEL_NIGHTLY
            && (!self.summary.is_empty() || !self.changelog.is_empty()))
        .then(|| {
            let summary = (!self.summary_lines.is_empty()).then(|| {
                TextLines::new(
                    self.summary.as_str(),
                    &self.summary_lines,
                    Font::ui(),
                    self.summary_line_height,
                )
            });
            let changelog = (!self.changelog_entries.is_empty()).then(|| {
                let changelog = self.changelog.as_str();
                let line_spans = &self.changelog_lines;
                let entries = &self.changelog_entries;
                let line_height = self.changelog_line_height;
                vstack![12;
                    Heading::new("CHANGELOG"),
                    LazyVStack::new(
                        line_height,
                        ForEach::new(0..entries.len(), move |index| {
                            let (first, last) = entries[index];
                            TextLines::new(
                                changelog,
                                &line_spans[first..last],
                                Font::ui_small(),
                                line_height,
                            )
                        }),
                    ),
                ]
            });
            vstack![12; summary, changelog]
        });
        let content = ScrollView::new(
            vstack![16;
                filename,
                version,
                size,
                dest,
                download,
                result,
                unavailable,
                nightly,
            ]
            .padding(CONTENT_INSET),
        )
        .flexible();
        Either::Second(vstack![0;
            HeaderChrome::new(self.status, self.inset_top, online::channel_title(self.index)),
            content,
            HintLine::new(""),
            HostHints,
        ])
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Prepare => self.prepare(),
            Msg::Download => self.start_download(),
            Msg::RunDownload => self.run_download(),
            _ => {}
        }
    }
}

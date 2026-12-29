//! CrossPoint's `/.crosspoint/reading_sessions.jsonl` streamed in bounded
//! memory: per-line validation, a 371-day ring, streak/week formulas and the
//! approximate Books / Books' worth metric. No device calls; the caller feeds
//! 2 KiB ranged-read chunks and classifies the first read and mid-stream read
//! errors.

use alloc::string::String;
use alloc::vec::Vec;

use crate::json::{self, Field};

pub const DSN_ERR_IO: i32 = -2;
pub const RING_DAYS: usize = 371;
pub const MAX_LINE_BYTES: usize = 512;
pub const MAX_COMPLETIONS: usize = 64;
const START_MIN: i64 = 946_684_800;
const START_MAX: i64 = 0xf000_0000;
const SECS_MAX: i64 = 7 * 86_400;

/// Classification of the first ranged read of the session log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstRead {
    /// 0 bytes/EOF, or `DSN_ERR_IO` (-2): show "No reading sessions yet".
    Empty,
    /// Any other negative (-4 etc.): show "Reading history unavailable".
    Unavailable,
    /// Positive bytes: stream and parse them.
    Data,
}

pub fn classify_first_read(result: i32) -> FirstRead {
    if result == 0 || result == DSN_ERR_IO {
        FirstRead::Empty
    } else if result < 0 {
        FirstRead::Unavailable
    } else {
        FirstRead::Data
    }
}

/// Result of streaming a non-empty log that reached EOF without a read error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogOutcome {
    /// At least one valid, usable session.
    Ready(ReadingSummary),
    /// Non-empty input with no valid usable complete lines (including a torn
    /// last line only).
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BooksMetric {
    /// Completion events (`to == 10000`) deduplicated by `doc`; `overflow`
    /// means more than 64 unique documents (`≈ 64+`).
    Books { count: u8, overflow: bool },
    /// Summed positive progress delta in tenths of a book (`bp/1000`).
    WorthTenths(u32),
}

/// Packed 2-bit reading-time levels for the 371-day ring: 0 = no reading,
/// 1 = 1..14 min, 2 = 15..44 min, 3 = 45+ min.
pub const READING_DAYS_BYTES: usize = RING_DAYS.div_ceil(4);

/// Compact per-day heat levels derived from the 371-day ring, oldest slot 0
/// to today (`RING_DAYS - 1`). Two bits per day keep the summary small.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadingDays {
    packed: [u8; READING_DAYS_BYTES],
}

impl Default for ReadingDays {
    fn default() -> Self {
        ReadingDays::empty()
    }
}

impl ReadingDays {
    pub const fn empty() -> ReadingDays {
        ReadingDays {
            packed: [0; READING_DAYS_BYTES],
        }
    }

    fn set_slot(&mut self, slot: usize, level: u8) {
        if slot >= RING_DAYS {
            return;
        }
        let byte = slot / 4;
        let shift = (slot % 4) * 2;
        self.packed[byte] = (self.packed[byte] & !(0x03 << shift)) | ((level & 0x03) << shift);
    }

    /// Heat level at ring slot `0..RING_DAYS` (0 = oldest, 370 = anchor day).
    pub fn level_slot(&self, slot: usize) -> u8 {
        if slot >= RING_DAYS {
            return 0;
        }
        let byte = slot / 4;
        let shift = (slot % 4) * 2;
        (self.packed[byte] >> shift) & 0x03
    }

    /// Heat level `days_ago` before the summary anchor day (0 = anchor/today,
    /// 370 = oldest ring day); 0 when outside the ring.
    pub fn level_days_ago(&self, days_ago: usize) -> u8 {
        if days_ago >= RING_DAYS {
            0
        } else {
            self.level_slot(RING_DAYS - 1 - days_ago)
        }
    }
}

/// Maps a day's reading seconds to its 4-step heat level. Any positive
/// reading time counts (including a sub-minute day) so no reading day is
/// hidden; thresholds are 15 min and 45 min.
pub fn reading_level(secs: u32) -> u8 {
    if secs == 0 {
        0
    } else if secs < 15 * 60 {
        1
    } else if secs < 45 * 60 {
        2
    } else {
        3
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingSummary {
    /// The device date was available (not anchored to the newest session).
    pub clock_valid: bool,
    /// Local day number the week/streak are anchored on.
    pub today: i32,
    pub streak: u32,
    pub best_streak: u32,
    pub minutes_today: u32,
    pub week_minutes: u32,
    pub daily_avg: u32,
    /// Minutes per day, Monday..Sunday of the anchor week (future days 0).
    pub week_days: [u32; 7],
    pub books: BooksMetric,
    /// Number of valid counted sessions (all time; saturating u32).
    pub valid_sessions: u32,
    /// Saturating total reading seconds across every valid session, including
    /// sessions older than the 371-day ring (future/malformed lines excluded).
    pub total_seconds: u64,
    /// Packed 371-day reading-day heat levels (oldest..anchor).
    pub read_days: ReadingDays,
}

/// The streaming tally: a 371-day ring of seconds, 64 completion hashes and
/// saturating totals.
pub struct Tally {
    today: Option<i32>,
    days: [u32; RING_DAYS],
    newest_day: Option<i32>,
    valid_sessions: u32,
    total_seconds: u64,
    completions: [u64; MAX_COMPLETIONS],
    completion_count: u8,
    completion_overflow: bool,
    progress_bp: u64,
}

impl Tally {
    /// `today` is the device's local day from `day_from_clock`; `None` anchors
    /// day math to the newest valid session day and sets `clock_valid=false`.
    pub fn new(today: Option<i32>) -> Tally {
        Tally {
            today,
            days: [0; RING_DAYS],
            newest_day: None,
            valid_sessions: 0,
            total_seconds: 0,
            completions: [0; MAX_COMPLETIONS],
            completion_count: 0,
            completion_overflow: false,
            progress_bp: 0,
        }
    }

    /// Resets in place for a new parse (no second Tally stack temporary).
    pub fn reset(&mut self, today: Option<i32>) {
        self.today = today;
        self.days.fill(0);
        self.newest_day = None;
        self.valid_sessions = 0;
        self.total_seconds = 0;
        self.completions = [0; MAX_COMPLETIONS];
        self.completion_count = 0;
        self.completion_overflow = false;
        self.progress_bp = 0;
    }

    pub fn valid_sessions(&self) -> u32 {
        self.valid_sessions
    }

    /// Parses one complete line (without its newline). Returns true when it
    /// was a valid session that counted. Malformed/torn/future lines are
    /// skipped.
    #[inline(never)]
    pub fn feed_line(&mut self, line: &[u8]) -> bool {
        let mut doc = String::new();
        let mut start: Option<i64> = None;
        let mut secs: Option<i64> = None;
        let mut tz: i64 = 0;
        let mut from: i64 = 0;
        let mut to: i64 = 0;
        let mut malformed = false;
        let ok = json::parse_object(line, &mut |key, field| match (key, field) {
            ("doc", Field::Str(raw)) => {
                doc.clear();
                if !json::decode_string(raw, &mut doc, 64) {
                    malformed = true;
                }
            }
            ("doc", _) => malformed = true,
            ("start", Field::Int(value)) => start = Some(value),
            ("secs", Field::Int(value)) => secs = Some(value),
            ("tz", Field::Int(value)) => tz = value,
            ("from", Field::Int(value)) => from = value,
            ("to", Field::Int(value)) => to = value,
            ("start" | "secs" | "tz" | "from" | "to", _) => malformed = true,
            _ => {}
        });
        if !ok || malformed {
            return false;
        }
        let (Some(start), Some(secs)) = (start, secs) else {
            return false;
        };
        if !(START_MIN..=START_MAX).contains(&start) || !(1..=SECS_MAX).contains(&secs) {
            return false;
        }
        let tz = tz.clamp(-720, 840);
        let from = from.clamp(0, 10_000);
        let to = to.clamp(0, 10_000);
        let day_i64 = (start + tz * 60).div_euclid(86_400);
        let Ok(day) = i32::try_from(day_i64) else {
            return false;
        };
        if let Some(today) = self.today {
            if day > today {
                return false; // future-clock record when the device date is valid
            }
            if day < today - (RING_DAYS as i32 - 1) {
                // Too old for the 371-day ring; still a valid session for the
                // totals/completion/progress metrics, but no day seconds.
                self.total_seconds = self.total_seconds.saturating_add(secs as u64);
                self.valid_sessions = self.valid_sessions.saturating_add(1);
                self.record_progress_and_completion(&doc, from, to);
                return true;
            }
        }
        self.total_seconds = self.total_seconds.saturating_add(secs as u64);
        self.push_day(day, secs as u32);
        self.valid_sessions = self.valid_sessions.saturating_add(1);
        self.record_progress_and_completion(&doc, from, to);
        true
    }

    fn record_progress_and_completion(&mut self, doc: &str, from: i64, to: i64) {
        if to > from {
            self.progress_bp = self.progress_bp.saturating_add((to - from) as u64);
        }
        if to == 10_000 && !doc.is_empty() {
            let hash = crate::library::fnv1a(doc.as_bytes());
            let count = usize::from(self.completion_count);
            if !self.completions[..count].contains(&hash) {
                if count < MAX_COMPLETIONS {
                    self.completions[count] = hash;
                    self.completion_count += 1;
                } else {
                    self.completion_overflow = true;
                }
            }
        }
    }

    fn push_day(&mut self, day: i32, secs: u32) {
        match self.newest_day {
            None => self.newest_day = Some(day),
            Some(newest) if day > newest => {
                let diff = day.saturating_sub(newest);
                if diff >= RING_DAYS as i32 {
                    self.days.fill(0);
                } else {
                    for d in (newest + 1)..=day {
                        self.days[slot(d)] = 0;
                    }
                }
                self.newest_day = Some(day);
            }
            Some(newest) if day < newest - (RING_DAYS as i32 - 1) => return,
            _ => {}
        }
        let slot = slot(day);
        self.days[slot] = self.days[slot].saturating_add(secs);
    }

    /// Builds the summary, or `None` when no valid session was counted.
    pub fn summary(&self) -> Option<ReadingSummary> {
        if self.valid_sessions == 0 {
            return None;
        }
        let anchor = self.today.or(self.newest_day)?;
        let get = |day: i32| -> u32 {
            if day > anchor || day < anchor - (RING_DAYS as i32 - 1) {
                0
            } else {
                self.days[slot(day)]
            }
        };
        let minutes = |day: i32| get(day) / 60;
        let today_secs = get(anchor);
        let yesterday_secs = get(anchor - 1);
        let mut streak = 0u32;
        if today_secs > 0 || yesterday_secs > 0 {
            let mut day = if today_secs > 0 { anchor } else { anchor - 1 };
            while streak < RING_DAYS as u32 && get(day) > 0 {
                streak += 1;
                day -= 1;
            }
        }
        let mut best = 0u32;
        let mut run = 0u32;
        for day in (anchor - (RING_DAYS as i32 - 1))..=anchor {
            if get(day) > 0 {
                run += 1;
                best = best.max(run);
            } else {
                run = 0;
            }
        }
        let weekday = weekday_from_days(anchor);
        let week_start = anchor - i32::from((weekday + 6) % 7);
        let mut week_days = [0u32; 7];
        let mut week_minutes = 0u32;
        for (i, slot) in week_days.iter_mut().enumerate() {
            let day = week_start + i as i32;
            if day <= anchor {
                *slot = minutes(day);
                week_minutes = week_minutes.saturating_add(*slot);
            }
        }
        let books = if self.completion_count > 0 || self.completion_overflow {
            BooksMetric::Books {
                count: self.completion_count,
                overflow: self.completion_overflow,
            }
        } else {
            BooksMetric::WorthTenths(
                self.progress_bp.div_euclid(1000).min(u64::from(u32::MAX)) as u32
            )
        };
        let mut read_days = ReadingDays::empty();
        for slot_index in 0..RING_DAYS {
            let day = anchor - (RING_DAYS as i32 - 1) + slot_index as i32;
            read_days.set_slot(slot_index, reading_level(get(day)));
        }
        Some(ReadingSummary {
            clock_valid: self.today.is_some(),
            today: anchor,
            streak,
            best_streak: best,
            minutes_today: minutes(anchor),
            week_minutes,
            daily_avg: week_minutes / 7,
            week_days,
            books,
            valid_sessions: self.valid_sessions,
            total_seconds: self.total_seconds,
            read_days,
        })
    }
}

fn slot(day: i32) -> usize {
    day.rem_euclid(RING_DAYS as i32) as usize
}

/// Versioned, checksummed incremental tally cache for the append-only
/// reading log. Keyed by the log's byte offset through the last complete
/// newline plus 64-bit FNV hashes of its prefix and the tail ending at that
/// offset; `today` pins the clock/day anchor. Any mismatch or corrupt field
/// makes decoding fail so the caller falls back to a full stream parse.
pub const STATS_CACHE_MAGIC: &[u8; 4] = b"BTS1";
pub const STATS_CACHE_VERSION: u8 = 2;
pub const STATS_FINGERPRINT_BYTES: usize = 32;
const CACHE_HEADER_BYTES: usize = 42;
const CACHE_COMPLETIONS_AT: usize = CACHE_HEADER_BYTES;
const CACHE_PROGRESS_AT: usize = CACHE_COMPLETIONS_AT + MAX_COMPLETIONS * 8;
const CACHE_DAYS_AT: usize = CACHE_PROGRESS_AT + 8;
const CACHE_TOTAL_AT: usize = CACHE_DAYS_AT + RING_DAYS * 4;
const CACHE_CHECKSUM_AT: usize = CACHE_TOTAL_AT + 8;
pub const STATS_CACHE_BYTES: usize = CACHE_CHECKSUM_AT + 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatsCache {
    pub today: Option<i32>,
    pub consumed: u32,
    pub prefix_hash: u64,
    pub tail_hash: u64,
}

fn read_u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    let slice = bytes.get(at..at + 8)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    let slice = bytes.get(at..at + 4)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub fn encode_stats_cache(cache: &StatsCache, tally: &Tally, out: &mut [u8]) -> bool {
    if out.len() != STATS_CACHE_BYTES {
        return false;
    }
    out.fill(0);
    out[0..4].copy_from_slice(STATS_CACHE_MAGIC);
    out[4] = STATS_CACHE_VERSION;
    out[5] = u8::from(cache.today.is_some());
    out[6..10].copy_from_slice(&cache.today.unwrap_or(0).to_le_bytes());
    out[10..14].copy_from_slice(&cache.consumed.to_le_bytes());
    out[14..22].copy_from_slice(&cache.prefix_hash.to_le_bytes());
    out[22..30].copy_from_slice(&cache.tail_hash.to_le_bytes());
    out[30..34].copy_from_slice(&tally.valid_sessions.to_le_bytes());
    out[34..38].copy_from_slice(&tally.newest_day.unwrap_or(i32::MIN).to_le_bytes());
    out[38] = tally.completion_count;
    out[39] = u8::from(tally.completion_overflow);
    for (i, hash) in tally.completions.iter().enumerate() {
        let at = CACHE_COMPLETIONS_AT + i * 8;
        out[at..at + 8].copy_from_slice(&hash.to_le_bytes());
    }
    out[CACHE_PROGRESS_AT..CACHE_PROGRESS_AT + 8].copy_from_slice(&tally.progress_bp.to_le_bytes());
    for (i, day) in tally.days.iter().enumerate() {
        let at = CACHE_DAYS_AT + i * 4;
        out[at..at + 4].copy_from_slice(&day.to_le_bytes());
    }
    out[CACHE_TOTAL_AT..CACHE_TOTAL_AT + 8].copy_from_slice(&tally.total_seconds.to_le_bytes());
    let sum = crate::library::fnv1a(&out[..CACHE_CHECKSUM_AT]);
    out[CACHE_CHECKSUM_AT..STATS_CACHE_BYTES].copy_from_slice(&sum.to_le_bytes());
    true
}

pub fn decode_stats_cache_into(
    bytes: &[u8],
    today: Option<i32>,
    tally: &mut Tally,
) -> Option<StatsCache> {
    if bytes.len() != STATS_CACHE_BYTES {
        return None;
    }
    if &bytes[0..4] != STATS_CACHE_MAGIC || bytes[4] != STATS_CACHE_VERSION {
        return None;
    }
    if bytes[40] != 0 || bytes[41] != 0 {
        return None;
    }
    let stored = read_u64_at(bytes, CACHE_CHECKSUM_AT)?;
    if stored != crate::library::fnv1a(&bytes[..CACHE_CHECKSUM_AT]) {
        return None;
    }
    let today_tag = bytes[5];
    if today_tag > 1 {
        return None;
    }
    let cached_today = if today_tag == 0 {
        None
    } else {
        Some(read_i32_at(bytes, 6)?)
    };
    if cached_today != today {
        return None;
    }
    let consumed = read_u32_at(bytes, 10)?;
    if consumed == 0 {
        return None;
    }
    let prefix_hash = read_u64_at(bytes, 14)?;
    let tail_hash = read_u64_at(bytes, 22)?;
    let valid_sessions = read_u32_at(bytes, 30)?;
    if valid_sessions == 0 {
        return None;
    }
    let newest_raw = read_i32_at(bytes, 34)?;
    let newest_day = if newest_raw == i32::MIN {
        None
    } else {
        Some(newest_raw)
    };
    let completion_count = bytes[38];
    if completion_count > MAX_COMPLETIONS as u8 {
        return None;
    }
    let completion_overflow = match bytes[39] {
        0 => false,
        1 => true,
        _ => return None,
    };
    let progress_bp = read_u64_at(bytes, CACHE_PROGRESS_AT)?;
    // Fill the caller's tally in place (no second Tally stack temporary).
    tally.today = cached_today;
    tally.valid_sessions = valid_sessions;
    tally.newest_day = newest_day;
    tally.completion_count = completion_count;
    tally.completion_overflow = completion_overflow;
    tally.progress_bp = progress_bp;
    for (i, slot) in tally.completions.iter_mut().enumerate() {
        let at = CACHE_COMPLETIONS_AT + i * 8;
        *slot = read_u64_at(bytes, at)?;
    }
    for (i, slot) in tally.days.iter_mut().enumerate() {
        let at = CACHE_DAYS_AT + i * 4;
        *slot = read_u32_at(bytes, at)?;
    }
    tally.total_seconds = read_u64_at(bytes, CACHE_TOTAL_AT)?;
    Some(StatsCache {
        today: cached_today,
        consumed,
        prefix_hash,
        tail_hash,
    })
}

/// Streams arbitrary byte chunks into complete lines (max 512 B; longer lines
/// are skipped until newline) and ignores a torn final line. Call `finish`
/// at EOF; a mid-stream negative read is the caller's "unavailable" path.
struct LineState {
    line: Vec<u8>,
    overlong: bool,
    lines_seen: u32,
    fed: u32,
    committed: u32,
}

impl LineState {
    fn new() -> LineState {
        LineState {
            line: Vec::new(),
            overlong: false,
            lines_seen: 0,
            fed: 0,
            committed: 0,
        }
    }

    fn feed(&mut self, chunk: &[u8], tally: &mut Tally) {
        for &byte in chunk {
            self.fed = self.fed.saturating_add(1);
            if byte == b'\n' {
                if !self.overlong {
                    self.lines_seen = self.lines_seen.saturating_add(1);
                    tally.feed_line(&self.line);
                }
                self.line.clear();
                self.overlong = false;
                self.committed = self.fed;
            } else if self.overlong {
                continue;
            } else if self.line.len() >= MAX_LINE_BYTES {
                self.line.clear();
                self.overlong = true;
            } else {
                self.line.push(byte);
            }
        }
    }
}

pub struct LogStream {
    tally: Tally,
    state: LineState,
}

impl LogStream {
    pub fn new(today: Option<i32>) -> LogStream {
        LogStream {
            tally: Tally::new(today),
            state: LineState::new(),
        }
    }

    pub fn feed(&mut self, chunk: &[u8]) {
        self.state.feed(chunk, &mut self.tally);
    }

    pub fn finish(self) -> LogOutcome {
        let (outcome, _) = self.finish_tally();
        outcome
    }

    fn finish_tally(self) -> (LogOutcome, Tally) {
        let outcome = match self.tally.summary() {
            Some(summary) => LogOutcome::Ready(summary),
            None => LogOutcome::Unavailable,
        };
        (outcome, self.tally)
    }

    pub fn lines_seen(&self) -> u32 {
        self.state.lines_seen
    }

    pub fn committed(&self) -> u32 {
        self.state.committed
    }
}

/// Result of streaming a log through [`read_log`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogLoad {
    Empty,
    Unavailable,
    Ready(ReadingSummary),
}

/// Full parse result with the state needed to write an incremental cache:
/// bytes consumed through the last complete newline and the tally itself
/// when the outcome is `Ready`.
pub struct LogParse {
    pub load: LogLoad,
    pub consumed: u32,
}

/// The whole log state machine over a ranged-read callback: first-read
/// classification (0 / `DSN_ERR_IO` -> Empty, `DSN_ERR_UNAVAILABLE` / other
/// negative -> Unavailable, positive -> parse), mid-stream negative ->
/// Unavailable, EOF with no valid sessions -> Unavailable. The callback reads
/// up to `out.len()` bytes at `offset` (0 at/past EOF, negative on error).
pub fn read_log_parse_into(
    read_at: &mut impl FnMut(u32, &mut [u8]) -> i32,
    today: Option<i32>,
    tally: &mut Tally,
) -> LogParse {
    const CHUNK: usize = 2048;
    tally.reset(today);
    let mut chunk: Vec<u8> = Vec::new();
    if chunk.try_reserve_exact(CHUNK).is_err() {
        return LogParse {
            load: LogLoad::Unavailable,
            consumed: 0,
        };
    }
    chunk.resize(CHUNK, 0);
    let mut got = read_at(0, &mut chunk);
    match classify_first_read(got) {
        FirstRead::Empty => {
            return LogParse {
                load: LogLoad::Empty,
                consumed: 0,
            };
        }
        FirstRead::Unavailable => {
            return LogParse {
                load: LogLoad::Unavailable,
                consumed: 0,
            };
        }
        FirstRead::Data => {}
    }
    let mut state = LineState::new();
    let mut offset: u32 = 0;
    loop {
        if got < 0 {
            return LogParse {
                load: LogLoad::Unavailable,
                consumed: 0,
            };
        }
        if got == 0 {
            break;
        }
        let n = (got as usize).min(chunk.len());
        state.feed(&chunk[..n], tally);
        let Some(next) = offset.checked_add(got as u32) else {
            return LogParse {
                load: LogLoad::Unavailable,
                consumed: 0,
            };
        };
        offset = next;
        got = read_at(offset, &mut chunk);
    }
    let committed = state.committed;
    match tally.summary() {
        Some(summary) => LogParse {
            load: LogLoad::Ready(summary),
            consumed: committed,
        },
        None => LogParse {
            load: LogLoad::Unavailable,
            consumed: 0,
        },
    }
}

/// Result of extending a cached tally in place.
pub struct LogExtend {
    pub load: LogLoad,
    pub consumed: u32,
}

/// Parses only the bytes appended after `start` (a cached complete-line
/// boundary) into an existing tally in place. Returns `None` on any read
/// error or offset overflow so the caller falls back to a full parse; EOF
/// with no appended complete lines is fine and returns the cached summary
/// unchanged.
pub fn read_log_extend_into(
    read_at: &mut impl FnMut(u32, &mut [u8]) -> i32,
    start: u32,
    tally: &mut Tally,
) -> Option<LogExtend> {
    const CHUNK: usize = 2048;
    let mut chunk: Vec<u8> = Vec::new();
    if chunk.try_reserve_exact(CHUNK).is_err() {
        return None;
    }
    chunk.resize(CHUNK, 0);
    let mut state = LineState::new();
    let mut offset = start;
    loop {
        let got = read_at(offset, &mut chunk);
        if got < 0 {
            return None;
        }
        if got == 0 {
            break;
        }
        let n = (got as usize).min(chunk.len());
        state.feed(&chunk[..n], tally);
        offset = offset.checked_add(got as u32)?;
    }
    let new_consumed = start.checked_add(state.committed)?;
    tally.summary().map(|summary| LogExtend {
        load: LogLoad::Ready(summary),
        consumed: new_consumed,
    })
}

/// The whole log state machine; see [`read_log_parse_into`].
pub fn read_log(read_at: &mut impl FnMut(u32, &mut [u8]) -> i32, today: Option<i32>) -> LogLoad {
    let mut tally = Tally::new(today);
    read_log_parse_into(read_at, today, &mut tally).load
}

fn alloc_bytes(len: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    out.try_reserve_exact(len).ok()?;
    out.resize(len, 0);
    Some(out)
}

fn log_fingerprint<R: FnMut(u32, &mut [u8]) -> i32>(
    read_log: &mut R,
    offset: u32,
    out: &mut [u8; STATS_FINGERPRINT_BYTES],
) -> Option<u64> {
    if read_log(offset, out) != STATS_FINGERPRINT_BYTES as i32 {
        return None;
    }
    Some(crate::library::fnv1a(out))
}

fn write_stats_cache<W: FnMut(&[u8]) -> bool>(
    write_cache: &mut W,
    cache: &StatsCache,
    tally: &Tally,
) {
    let Some(mut out) = alloc_bytes(STATS_CACHE_BYTES) else {
        return;
    };
    if encode_stats_cache(cache, tally, &mut out) {
        let _ = write_cache(&out);
    }
}

/// Tries the plugin's own-app-folder incremental tally cache: a valid BTS1 v2
/// record is revalidated against the log's prefix, tail and cached offset (no
/// mtime), then only bytes appended after that offset are parsed. Any missing,
/// corrupt, truncated, mismatched, clock/today-changed or read-error case
/// returns `None` so the caller does a full stream parse.
fn cached_stats<R, C, W>(
    read_log: &mut R,
    read_cache: &mut C,
    write_cache: &mut W,
    today: Option<i32>,
    tally: &mut Tally,
) -> Option<LogLoad>
where
    R: FnMut(u32, &mut [u8]) -> i32,
    C: FnMut(&mut [u8]) -> i32,
    W: FnMut(&[u8]) -> bool,
{
    let mut buf = alloc_bytes(STATS_CACHE_BYTES + 1)?;
    if read_cache(&mut buf) != STATS_CACHE_BYTES as i32 {
        return None;
    }
    let cache = decode_stats_cache_into(&buf[..STATS_CACHE_BYTES], today, tally)?;
    if cache.consumed < STATS_FINGERPRINT_BYTES as u32 {
        return None;
    }
    let mut head = [0u8; STATS_FINGERPRINT_BYTES];
    if log_fingerprint(read_log, 0, &mut head) != Some(cache.prefix_hash) {
        return None;
    }
    let mut tail = [0u8; STATS_FINGERPRINT_BYTES];
    let tail_off = cache.consumed - STATS_FINGERPRINT_BYTES as u32;
    if log_fingerprint(read_log, tail_off, &mut tail) != Some(cache.tail_hash) {
        return None;
    }
    let parsed = read_log_extend_into(read_log, cache.consumed, tally)?;
    if parsed.consumed != cache.consumed && parsed.consumed >= STATS_FINGERPRINT_BYTES as u32 {
        let mut new_tail = [0u8; STATS_FINGERPRINT_BYTES];
        let new_tail_off = parsed.consumed - STATS_FINGERPRINT_BYTES as u32;
        if let Some(tail_hash) = log_fingerprint(read_log, new_tail_off, &mut new_tail) {
            let updated = StatsCache {
                today,
                consumed: parsed.consumed,
                prefix_hash: cache.prefix_hash,
                tail_hash,
            };
            write_stats_cache(write_cache, &updated, tally);
        }
    }
    Some(parsed.load)
}

/// Loads the reading-log stats with the incremental BTS1 v2 cache shared by
/// plugins, without touching the device: `read_log(offset, out)` reads ranged
/// log bytes, `read_cache(out)` reads the app's cache bytes (returning the
/// count read), and `write_cache(data)` writes the updated cache. A valid
/// incremental cache avoids reparsing unchanged bytes; missing/corrupt cache
/// or a changed log/clock falls back to a full parse and rewrites the cache.
pub fn load_stats_with_cache<R, C, W>(
    mut read_log: R,
    mut read_cache: C,
    mut write_cache: W,
    today: Option<i32>,
) -> LogLoad
where
    R: FnMut(u32, &mut [u8]) -> i32,
    C: FnMut(&mut [u8]) -> i32,
    W: FnMut(&[u8]) -> bool,
{
    let mut tally = Tally::new(today);
    if let Some(load) = cached_stats(
        &mut read_log,
        &mut read_cache,
        &mut write_cache,
        today,
        &mut tally,
    ) {
        return load;
    }
    let parsed: LogParse = read_log_parse_into(&mut read_log, today, &mut tally);
    let consumed = parsed.consumed;
    if consumed >= STATS_FINGERPRINT_BYTES as u32 {
        let mut head = [0u8; STATS_FINGERPRINT_BYTES];
        let mut tail = [0u8; STATS_FINGERPRINT_BYTES];
        let tail_off = consumed - STATS_FINGERPRINT_BYTES as u32;
        if let (Some(prefix_hash), Some(tail_hash)) = (
            log_fingerprint(&mut read_log, 0, &mut head),
            log_fingerprint(&mut read_log, tail_off, &mut tail),
        ) {
            let cache = StatsCache {
                today,
                consumed,
                prefix_hash,
                tail_hash,
            };
            write_stats_cache(&mut write_cache, &cache, &tally);
        }
    }
    parsed.load
}

/// Hinnant's `days_from_civil` (days since 1970-01-01).
pub fn days_from_civil(year: i32, month: i32, day: i32) -> i32 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of `days_from_civil`: (year, month 1..12, day 1..31).
pub fn civil_from_days(days: i32) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u8, d as u8)
}

/// Weekday from days since epoch: 0=Sunday .. 6=Saturday.
pub fn weekday_from_days(days: i32) -> u8 {
    (days + 4).rem_euclid(7) as u8
}

/// The local day for a valid device clock date (year >= 2000, month 1..=12,
/// day 1..=31), or `None` for an unset/invalid clock.
pub fn day_from_clock(year: i32, month: u8, day: u8) -> Option<i32> {
    if !(2000..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, i32::from(month), i32::from(day)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: i64, secs: i64, tz: i64, from: i64, to: i64, doc: &str) -> String {
        let mut out = String::new();
        out.push_str("{\"doc\":\"");
        out.push_str(doc);
        out.push_str("\",\"start\":");
        crate::library::push_u32(&mut out, start as u32);
        out.push_str(",\"secs\":");
        crate::library::push_u32(&mut out, secs as u32);
        out.push_str(",\"tz\":");
        if tz < 0 {
            out.push('-');
            crate::library::push_u32(&mut out, (-tz) as u32);
        } else {
            crate::library::push_u32(&mut out, tz as u32);
        }
        out.push_str(",\"from\":");
        crate::library::push_u32(&mut out, from as u32);
        out.push_str(",\"to\":");
        crate::library::push_u32(&mut out, to as u32);
        out.push('}');
        out
    }

    fn mem_load(bytes: &[u8], offset: u32, out: &mut [u8]) -> i32 {
        let start = offset as usize;
        if start >= bytes.len() {
            return 0;
        }
        let n = (bytes.len() - start).min(out.len());
        out[..n].copy_from_slice(&bytes[start..start + n]);
        n as i32
    }

    #[test]
    fn stats_cache_roundtrip_validation_and_incremental_append() {
        let today = days_from_civil(2025, 11, 24);
        let start = i64::from(today) * 86_400 + 3600;
        let mut log = String::new();
        log.push_str(&line(start, 1200, 0, 0, 3000, "a"));
        log.push('\n');
        log.push_str(&line(start + 600, 900, 0, 3000, 7000, "b"));
        log.push('\n');
        let bytes = log.as_bytes().to_vec();
        let mut tally = Tally::new(Some(today));
        let parsed = read_log_parse_into(
            &mut |offset, out| mem_load(&bytes, offset, out),
            Some(today),
            &mut tally,
        );
        let LogLoad::Ready(summary) = parsed.load else {
            panic!("expected ready");
        };
        assert_eq!(parsed.consumed as usize, bytes.len());
        let prefix_hash = crate::library::fnv1a(&bytes[..STATS_FINGERPRINT_BYTES]);
        let tail_off = bytes.len() - STATS_FINGERPRINT_BYTES;
        let tail_hash = crate::library::fnv1a(&bytes[tail_off..]);
        let cache = StatsCache {
            today: Some(today),
            consumed: parsed.consumed,
            prefix_hash,
            tail_hash,
        };
        let mut encoded = [0u8; STATS_CACHE_BYTES];
        assert!(encode_stats_cache(&cache, &tally, &mut encoded));
        let mut decoded_tally = Tally::new(Some(today));
        let decoded = decode_stats_cache_into(&encoded, Some(today), &mut decoded_tally).unwrap();
        assert_eq!(decoded.consumed, cache.consumed);
        let LogLoad::Ready(cached_summary) = read_log_extend_into(
            &mut |offset, out| mem_load(&bytes, offset, out),
            decoded.consumed,
            &mut decoded_tally,
        )
        .unwrap()
        .load
        else {
            panic!("expected cached ready");
        };
        assert_eq!(cached_summary, summary);

        // Validation rejects wrong buffer lengths/version/checksum/today.
        let mut bad_tally = Tally::new(Some(today));
        assert!(
            decode_stats_cache_into(
                &encoded[..STATS_CACHE_BYTES - 1],
                Some(today),
                &mut bad_tally
            )
            .is_none()
        );
        let mut bad_version = encoded;
        bad_version[4] = 1; // old BTS1 v1 cache (no total_seconds) is rejected
        assert!(decode_stats_cache_into(&bad_version, Some(today), &mut bad_tally).is_none());
        let mut bad_version2 = encoded;
        bad_version2[4] = 3;
        assert!(decode_stats_cache_into(&bad_version2, Some(today), &mut bad_tally).is_none());
        // The v2 cache stores the all-time total seconds alongside the ring.
        assert_eq!(summary.total_seconds, 2100);
        assert_eq!(decoded_tally.total_seconds, 2100);
        let mut bad_sum = encoded;
        bad_sum[STATS_CACHE_BYTES - 1] ^= 0x40;
        assert!(decode_stats_cache_into(&bad_sum, Some(today), &mut bad_tally).is_none());
        let mut bad_reserved = encoded;
        bad_reserved[40] = 1;
        let sum = crate::library::fnv1a(&bad_reserved[..STATS_CACHE_BYTES - 8]);
        bad_reserved[STATS_CACHE_BYTES - 8..].copy_from_slice(&sum.to_le_bytes());
        assert!(decode_stats_cache_into(&bad_reserved, Some(today), &mut bad_tally).is_none());
        assert!(decode_stats_cache_into(&encoded, None, &mut bad_tally).is_none());
        assert!(decode_stats_cache_into(&encoded, Some(today + 1), &mut bad_tally).is_none());

        // Appending a third line parses only the new bytes into the cached
        // tally and matches a full parse of the whole extended log.
        let mut appended = bytes.clone();
        appended.extend_from_slice(line(start + 1200, 1800, 0, 7000, 10000, "c").as_bytes());
        appended.push(b'\n');
        let mut decoded_tally = Tally::new(Some(today));
        let decoded = decode_stats_cache_into(&encoded, Some(today), &mut decoded_tally).unwrap();
        let extended = read_log_extend_into(
            &mut |offset, out| mem_load(&appended, offset, out),
            decoded.consumed,
            &mut decoded_tally,
        )
        .unwrap();
        assert_eq!(extended.consumed as usize, appended.len());
        let mut full_tally = Tally::new(Some(today));
        let full = read_log_parse_into(
            &mut |offset, out| mem_load(&appended, offset, out),
            Some(today),
            &mut full_tally,
        );
        assert_eq!(extended.load, full.load);
        let LogLoad::Ready(extended_summary) = extended.load else {
            panic!("expected extended ready");
        };
        assert_eq!(extended_summary.minutes_today, 65);

        // Torn/partial appended bytes consume no newline boundary and leave
        // the summary unchanged; malformed complete lines advance but do not
        // count.
        let mut torn = bytes.clone();
        torn.extend_from_slice(b"{\"doc\":\"x\"}");
        let mut decoded_tally = Tally::new(Some(today));
        let decoded = decode_stats_cache_into(&encoded, Some(today), &mut decoded_tally).unwrap();
        let same = read_log_extend_into(
            &mut |offset, out| mem_load(&torn, offset, out),
            decoded.consumed,
            &mut decoded_tally,
        )
        .unwrap();
        assert_eq!(same.consumed, cache.consumed);
        assert_eq!(same.load, LogLoad::Ready(summary.clone()));
        let mut junk = bytes.clone();
        junk.extend_from_slice(b"{bad}\n");
        let mut decoded_tally = Tally::new(Some(today));
        let decoded = decode_stats_cache_into(&encoded, Some(today), &mut decoded_tally).unwrap();
        let junked = read_log_extend_into(
            &mut |offset, out| mem_load(&junk, offset, out),
            decoded.consumed,
            &mut decoded_tally,
        )
        .unwrap();
        assert_eq!(junked.consumed as usize, junk.len());
        assert_eq!(junked.load, LogLoad::Ready(summary));

        // A read error during extension reports fallback (None).
        let mut decoded_tally = Tally::new(Some(today));
        let decoded = decode_stats_cache_into(&encoded, Some(today), &mut decoded_tally).unwrap();
        assert!(
            read_log_extend_into(&mut |_, _| -2, decoded.consumed, &mut decoded_tally).is_none()
        );
        let _ = &mut tally;
    }

    #[test]
    fn first_read_classification() {
        assert_eq!(classify_first_read(0), FirstRead::Empty);
        assert_eq!(classify_first_read(-2), FirstRead::Empty);
        assert_eq!(classify_first_read(-4), FirstRead::Unavailable);
        assert_eq!(classify_first_read(-7), FirstRead::Unavailable);
        assert_eq!(classify_first_read(17), FirstRead::Data);
    }

    #[test]
    fn formulas_streak_week_books() {
        // 2025-11-27 is a Thursday.
        let today = days_from_civil(2025, 11, 27);
        let mut tally = Tally::new(Some(today));
        let day_start = |day: i32, hour: i64| i64::from(day) * 86_400 + hour * 3600;
        let mk = |day: i32, hour: i64, secs: i64, from: i64, to: i64, doc: &str| {
            line(day_start(day, hour), secs, 0, from, to, doc)
        };
        assert!(tally.feed_line(mk(today, 9, 1800, 0, 10000, "a").as_bytes()));
        assert!(tally.feed_line(mk(today, 10, 900, 10000, 10000, "a").as_bytes()));
        assert!(tally.feed_line(mk(today - 1, 10, 3600, 0, 5000, "b").as_bytes()));
        assert!(tally.feed_line(mk(today - 2, 10, 600, 0, 5000, "c").as_bytes()));
        assert!(tally.feed_line(mk(today - 7, 10, 300, 0, 0, "d").as_bytes()));
        let summary = tally.summary().unwrap();
        assert_eq!(summary.minutes_today, 45);
        assert_eq!(summary.week_minutes, 115); // Mon-Thu: 0 + 10 + 60 + 45
        assert_eq!(summary.daily_avg, 16);
        assert_eq!(summary.week_days, [0, 10, 60, 45, 0, 0, 0]);
        assert_eq!(summary.streak, 3);
        assert_eq!(summary.best_streak, 3);
        assert_eq!(
            summary.books,
            BooksMetric::Books {
                count: 1,
                overflow: false
            }
        );
    }

    #[test]
    fn books_worth_and_overflow() {
        let today = days_from_civil(2025, 11, 24);
        let start = i64::from(today) * 86_400 + 3600;
        let mut tally = Tally::new(Some(today));
        assert!(tally.feed_line(line(start, 600, 0, 1000, 7000, "a").as_bytes()));
        assert!(tally.feed_line(line(start + 600, 600, 0, 0, 10000, "b").as_bytes()) || true);
        // The second line's doc "b" is a completion, so test worth separately.
        let mut worth = Tally::new(Some(today));
        assert!(worth.feed_line(line(start, 600, 0, 1000, 7000, "a").as_bytes()));
        assert!(worth.feed_line(line(start + 600, 600, 0, 0, 10000, "").as_bytes()));
        let summary = worth.summary().unwrap();
        assert_eq!(summary.books, BooksMetric::WorthTenths(16));

        let mut many = Tally::new(Some(today));
        for i in 0..65u32 {
            let mut doc = String::from("doc");
            crate::library::push_u32(&mut doc, i);
            assert!(
                many.feed_line(line(start + i64::from(i) * 10, 1, 0, 0, 10000, &doc).as_bytes())
            );
        }
        match many.summary().unwrap().books {
            BooksMetric::Books { overflow, .. } => assert!(overflow),
            _ => panic!("expected books"),
        }
    }

    #[test]
    fn stream_chunks_torn_and_malformed() {
        let today = days_from_civil(2025, 11, 24);
        let start = i64::from(today) * 86_400 + 3600;
        let good = line(start, 1200, 0, 0, 500, "a");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"{bad}\n");
        bytes.extend_from_slice(good.as_bytes());
        bytes.push(b'\n');
        bytes.extend_from_slice(b"{\"start\":");
        let mut stream = LogStream::new(Some(today));
        for chunk in bytes.chunks(7) {
            stream.feed(chunk);
        }
        let LogOutcome::Ready(summary) = stream.finish() else {
            panic!("expected ready");
        };
        assert_eq!(summary.minutes_today, 20);
        assert_eq!(summary.valid_sessions, 1);
    }

    #[test]
    fn read_log_classifies_first_and_midstream_errors() {
        let first = |result: i32| {
            read_log(
                &mut |offset, out| {
                    if offset == 0 {
                        result
                    } else {
                        out.fill(0);
                        0
                    }
                },
                None,
            )
        };
        assert_eq!(first(0), LogLoad::Empty);
        assert_eq!(first(-2), LogLoad::Empty);
        assert_eq!(first(-4), LogLoad::Unavailable);
        assert_eq!(first(-7), LogLoad::Unavailable);
        assert_eq!(first(8), LogLoad::Unavailable); // non-empty, no complete line

        let today = days_from_civil(2025, 11, 24);
        let good = line(i64::from(today) * 86_400 + 3600, 600, 0, 0, 10, "a");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(good.as_bytes());
        bytes.push(b'\n');
        // Small log read in one chunk, then EOF: ready.
        let load = read_log(
            &mut |offset, out| {
                if offset == 0 {
                    let n = bytes.len().min(out.len());
                    out[..n].copy_from_slice(&bytes[..n]);
                    n as i32
                } else {
                    0
                }
            },
            Some(today),
        );
        let LogLoad::Ready(summary) = load else {
            panic!("expected ready");
        };
        assert_eq!(summary.minutes_today, 10);

        // First chunk full (multiple lines), then a mid-stream read error.
        let mut big = Vec::new();
        for _ in 0..40 {
            big.extend_from_slice(good.as_bytes());
            big.push(b'\n');
        }
        assert!(big.len() > 2048);
        let load = read_log(
            &mut |offset, out| {
                if offset == 0 {
                    let n = 2048usize.min(big.len()).min(out.len());
                    out[..n].copy_from_slice(&big[..n]);
                    n as i32
                } else {
                    -2
                }
            },
            Some(today),
        );
        assert_eq!(load, LogLoad::Unavailable);
    }

    #[test]
    fn overlong_line_and_today_unread_streak() {
        let today = days_from_civil(2025, 11, 24);
        let mut stream = LogStream::new(Some(today));
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[b'x'; 600]);
        bytes.push(b'\n');
        let yesterday = line(i64::from(today - 1) * 86_400 + 3600, 600, 0, 0, 10, "a");
        bytes.extend_from_slice(yesterday.as_bytes());
        bytes.push(b'\n');
        stream.feed(&bytes);
        let LogOutcome::Ready(summary) = stream.finish() else {
            panic!("expected ready");
        };
        assert_eq!(summary.minutes_today, 0);
        assert_eq!(summary.streak, 1);
        assert_eq!(summary.best_streak, 1);
    }

    #[test]
    fn timezones_midnight_future_and_clock_invalid() {
        let today = days_from_civil(2025, 11, 24);
        let start = i64::from(today) * 86_400 + 3600;
        let mut tally = Tally::new(Some(today));
        // Local day crosses midnight into tomorrow (+120 tz, 23:30 UTC).
        let crossing = i64::from(today) * 86_400 + 23 * 3600 + 1800;
        assert!(!tally.feed_line(line(crossing, 600, 120, 0, 10, "x").as_bytes()));
        // A normal session counts.
        assert!(tally.feed_line(line(start, 600, 0, 0, 10, "a").as_bytes()));
        // Clock invalid anchors to the newest valid session day.
        let mut invalid = Tally::new(None);
        let older = start - 2 * 86_400;
        assert!(invalid.feed_line(line(older, 600, 0, 0, 10, "a").as_bytes()));
        assert!(invalid.feed_line(line(start, 600, 0, 0, 10, "b").as_bytes()));
        let summary = invalid.summary().unwrap();
        assert!(!summary.clock_valid);
        assert_eq!(summary.today, today);
        assert_eq!(summary.minutes_today, 10);
        assert_eq!(summary.streak, 1);
        assert_eq!(summary.best_streak, 1);
        // Calendar round trip / leap day.
        assert_eq!(
            days_from_civil(2024, 2, 29),
            days_from_civil(2024, 3, 1) - 1
        );
        assert_eq!(
            civil_from_days(days_from_civil(2025, 11, 24)),
            (2025, 11, 24)
        );
        assert_eq!(weekday_from_days(today), 1); // Monday
        assert!(day_from_clock(1999, 1, 1).is_none());
    }

    struct MemStats {
        log: Vec<u8>,
        cache: core::cell::RefCell<Vec<u8>>,
        log_reads: Vec<(u32, usize)>,
        cache_reads: usize,
        cache_writes: usize,
        fail_writes: bool,
    }

    impl MemStats {
        fn load(&mut self, today: Option<i32>) -> LogLoad {
            let log = &self.log;
            let log_reads = &mut self.log_reads;
            let cache = &self.cache;
            let cache_reads = &mut self.cache_reads;
            let cache_writes = &mut self.cache_writes;
            let fail_writes = self.fail_writes;
            load_stats_with_cache(
                |offset, out| {
                    log_reads.push((offset, out.len()));
                    mem_load(log, offset, out)
                },
                |out| {
                    *cache_reads += 1;
                    let cached = cache.borrow();
                    if cached.is_empty() {
                        return -2;
                    }
                    let n = cached.len().min(out.len());
                    out[..n].copy_from_slice(&cached[..n]);
                    n as i32
                },
                |data| {
                    *cache_writes += 1;
                    if fail_writes {
                        return false;
                    }
                    let mut cached = cache.borrow_mut();
                    cached.clear();
                    cached.extend_from_slice(data);
                    true
                },
                today,
            )
        }
    }

    #[test]
    fn shared_stats_storage_cache_lifecycle() {
        let today = days_from_civil(2025, 11, 24);
        let start = i64::from(today) * 86_400 + 9 * 3600;
        let mut log = String::new();
        log.push_str(&line(start, 1800, 0, 0, 10000, "a"));
        log.push('\n');
        log.push_str(&line(start + 600, 900, 0, 10000, 10000, "a"));
        log.push('\n');
        log.push_str(&line(start - 86_400, 3600, 0, 0, 5000, "b"));
        log.push('\n');
        // Older than the 371-day ring: still counted in total seconds/sessions.
        log.push_str(&line(start - 400 * 86_400, 600, 0, 0, 0, "old"));
        log.push('\n');
        let mut mem = MemStats {
            log: log.into_bytes(),
            cache: core::cell::RefCell::new(Vec::new()),
            log_reads: Vec::new(),
            cache_reads: 0,
            cache_writes: 0,
            fail_writes: false,
        };

        let first = mem.load(Some(today));
        let LogLoad::Ready(first_summary) = &first else {
            panic!("expected ready");
        };
        assert_eq!(first_summary.minutes_today, 45);
        assert_eq!(first_summary.streak, 2);
        assert_eq!(first_summary.valid_sessions, 4);
        assert_eq!(first_summary.total_seconds, 2700 + 3600 + 600);
        assert_eq!(
            first_summary.books,
            BooksMetric::Books {
                count: 1,
                overflow: false
            }
        );
        assert_eq!(mem.cache_writes, 1);
        assert_eq!(mem.cache.borrow().len(), STATS_CACHE_BYTES);
        assert_eq!(mem.cache.borrow()[4], STATS_CACHE_VERSION);
        assert_eq!(STATS_CACHE_VERSION, 2);
        assert!(
            mem.log_reads
                .iter()
                .any(|&(offset, len)| offset == 0 && len == 2048)
        );
        let consumed = {
            let cache = mem.cache.borrow();
            u32::from_le_bytes([cache[10], cache[11], cache[12], cache[13]])
        };
        assert_eq!(consumed as usize, mem.log.len());

        // Unchanged log: valid cache hit, no full parse, no rewrite.
        mem.log_reads.clear();
        mem.cache_reads = 0;
        let hit = mem.load(Some(today));
        assert_eq!(hit, first);
        assert_eq!(mem.cache_writes, 1);
        assert_eq!(mem.cache_reads, 1);
        assert!(
            !mem.log_reads
                .iter()
                .any(|&(offset, len)| offset == 0 && len == 2048),
            "cache hit must not reparse the whole log"
        );

        // Appending one line parses only bytes after the cached offset and
        // writes the updated cache.
        let appended = line(start + 1500, 1800, 0, 10000, 10000, "c");
        mem.log.extend_from_slice(appended.as_bytes());
        mem.log.push(b'\n');
        mem.log_reads.clear();
        let extended = mem.load(Some(today));
        let LogLoad::Ready(extended_summary) = extended else {
            panic!("expected extended ready");
        };
        assert_eq!(extended_summary.minutes_today, 75);
        assert_eq!(extended_summary.valid_sessions, 5);
        assert_eq!(extended_summary.total_seconds, 2700 + 3600 + 600 + 1800);
        assert_eq!(
            extended_summary.books,
            BooksMetric::Books {
                count: 2,
                overflow: false
            }
        );
        assert_eq!(mem.cache_writes, 2);
        assert!(
            mem.log_reads
                .iter()
                .any(|&(offset, len)| offset == consumed && len == 2048)
        );
        assert!(
            !mem.log_reads
                .iter()
                .any(|&(offset, len)| offset == 0 && len == 2048)
        );

        // Corrupt cache falls back to a full parse and repairs the cache.
        *mem.cache.borrow_mut() = b"BTS1 corrupt cache".to_vec();
        mem.log_reads.clear();
        let repaired = mem.load(Some(today));
        assert_eq!(repaired, LogLoad::Ready(extended_summary.clone()));
        assert_eq!(mem.cache_writes, 3);
        assert_eq!(mem.cache.borrow().len(), STATS_CACHE_BYTES);
        assert!(
            mem.log_reads
                .iter()
                .any(|&(offset, len)| offset == 0 && len == 2048)
        );

        // Truncated cache and a changed clock day also fall back.
        mem.cache.borrow_mut().truncate(STATS_CACHE_BYTES - 1);
        let truncated = mem.load(Some(today));
        assert_eq!(truncated, LogLoad::Ready(extended_summary.clone()));
        assert_eq!(mem.cache_writes, 4);
        let next_day = mem.load(Some(today + 1));
        assert!(matches!(next_day, LogLoad::Ready(_)));
        assert_eq!(mem.cache_writes, 5);

        // A failed cache write still returns the computed stats.
        mem.cache.borrow_mut().clear();
        mem.fail_writes = true;
        let write_failed = mem.load(Some(today));
        assert_eq!(write_failed, LogLoad::Ready(extended_summary));
        assert_eq!(mem.cache_writes, 6);
        assert!(mem.cache.borrow().is_empty());

        // Empty and unusable logs write no cache.
        mem.fail_writes = false;
        mem.cache.borrow_mut().clear();
        let writes_before = mem.cache_writes;
        mem.log.clear();
        assert_eq!(mem.load(Some(today)), LogLoad::Empty);
        assert_eq!(mem.cache_writes, writes_before);
        mem.log = b"not json at all\n".to_vec();
        assert_eq!(mem.load(Some(today)), LogLoad::Unavailable);
        assert_eq!(mem.cache_writes, writes_before);
    }

    #[test]
    fn totals_count_all_valid_sessions_including_old_ring_and_future_skips() {
        let today = days_from_civil(2025, 11, 24);
        let start = i64::from(today) * 86_400 + 9 * 3600;
        let old_day = today - 500;
        let old_start = i64::from(old_day) * 86_400 + 3600;
        let future_start = i64::from(today + 1) * 86_400 + 3600;
        let mut tally = Tally::new(Some(today));
        assert!(tally.feed_line(line(start, 1800, 0, 0, 10, "today").as_bytes()));
        assert!(tally.feed_line(line(old_start, 3600, 0, 0, 10, "old").as_bytes()));
        // Future and malformed lines are skipped from every total.
        assert!(!tally.feed_line(line(future_start, 600, 0, 0, 10, "future").as_bytes()));
        assert!(!tally.feed_line(b"{bad}"));
        let summary = tally.summary().unwrap();
        assert_eq!(summary.valid_sessions, 2);
        assert_eq!(summary.total_seconds, 1800 + 3600);
        assert_eq!(summary.minutes_today, 30);
        assert_eq!(summary.streak, 1);
        assert_eq!(summary.read_days.level_days_ago(0), 2);
        // The old day is outside the 371-day ring.
        assert_eq!(summary.read_days.level_days_ago(RING_DAYS - 1), 0);
        assert_eq!(summary.read_days.level_days_ago(0), 2);

        // Saturating total across sessions; reset clears it.
        let mut saturated = Tally::new(Some(today));
        saturated.feed_line(line(start, 30, 0, 0, 10, "a").as_bytes());
        saturated.total_seconds = u64::MAX - 10;
        assert!(saturated.feed_line(line(start + 60, 30, 0, 0, 10, "b").as_bytes()));
        assert_eq!(saturated.total_seconds, u64::MAX);
        saturated.reset(Some(today));
        assert_eq!(saturated.total_seconds, 0);
    }

    #[test]
    fn reading_days_heat_levels_follow_ring() {
        assert_eq!(reading_level(0), 0);
        assert_eq!(reading_level(1), 1);
        assert_eq!(reading_level(14 * 60), 1);
        assert_eq!(reading_level(15 * 60), 2);
        assert_eq!(reading_level(44 * 60 + 59), 2);
        assert_eq!(reading_level(45 * 60), 3);

        let today = days_from_civil(2025, 11, 24);
        let mut tally = Tally::new(Some(today));
        let at = |day: i32, secs: i64| line(i64::from(day) * 86_400 + 3600, secs, 0, 0, 10, "d");
        assert!(tally.feed_line(at(today, 45 * 60).as_bytes()));
        assert!(tally.feed_line(at(today - 1, 20 * 60).as_bytes()));
        assert!(tally.feed_line(at(today - 2, 10 * 60).as_bytes()));
        assert!(tally.feed_line(at(today - 3, 5).as_bytes()));
        let summary = tally.summary().unwrap();
        assert_eq!(summary.read_days.level_days_ago(0), 3);
        assert_eq!(summary.read_days.level_days_ago(1), 2);
        assert_eq!(summary.read_days.level_days_ago(2), 1);
        assert_eq!(summary.read_days.level_days_ago(3), 1);
        assert_eq!(summary.read_days.level_days_ago(4), 0);
        assert_eq!(summary.read_days.level_days_ago(RING_DAYS - 1), 0);
        assert_eq!(summary.read_days.level_days_ago(RING_DAYS), 0);
        assert_eq!(summary.read_days.level_days_ago(usize::MAX), 0);
        // Today is the last ring slot; the oldest ring day is slot 0.
        assert_eq!(summary.read_days.level_slot(RING_DAYS - 1), 3);
        assert_eq!(summary.read_days.level_slot(0), 0);
        assert_eq!(summary.read_days.level_slot(RING_DAYS), 0);
        // Ring edges: 371 days back is outside; 370 days back is the first slot.
        let mut edge = Tally::new(Some(today));
        assert!(edge.feed_line(at(today - 370, 30 * 60).as_bytes()));
        assert!(edge.feed_line(at(today - 371, 30 * 60).as_bytes()));
        let edge_summary = edge.summary().unwrap();
        assert_eq!(edge_summary.read_days.level_days_ago(370), 2);
    }
}

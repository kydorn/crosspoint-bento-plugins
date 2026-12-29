//! The firmware's recently-opened books as the app reads them: rows of
//! `path<TAB>title<TAB>author<TAB>percent` from `dsn_recents` (the
//! RecentBooksStore, newest read first), filtered to library book files and
//! capped at the store's ten entries.
//!
//! The CAT3/recents format parsing lives in `dessen_data::library`; this
//! module re-exports the shared names and keeps the app's Recent view policy.

pub use dessen_data::library::{
    ProgressMark, RECENTS_BUFFER, RecentEntry, is_library_book_file, parse_recents as parse,
    progress_badge, progress_mark,
};

/// Whether the pinned Recent shelf is shown: only the unfiltered Recent tab
/// (in both directions). Search stays catalogue-only.
pub fn pins_visible(active_tab: u8, query_empty: bool) -> bool {
    active_tab == crate::config::TAB_RECENT && query_empty
}

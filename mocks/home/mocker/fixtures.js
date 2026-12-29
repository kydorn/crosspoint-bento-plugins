/* Shared fabricated sample content for Home replacement mockups.
 * All titles, authors, series and stats are invented; keep it that way.
 * Works as a plain <script> (window.HOME_FIXTURES) and under Node (require). */
(function (root) {
  var fixtures = {
    device: {
      time: "09:41",
      date: "Mon 28 Dec",
      battery: 78,
      greeting: "Good morning"
    },
    currentBook: {
      title: "The Glass Tide",
      cover: "the-glass-tide",
      series: "Tidefall Saga · Book 2",
      author: "Rowan Hale",
      progress: 37,
      chapter: "Chapter 11 · The Lantern Room",
      remaining: "3h 20m left"
    },
    sections: {
      recentlyAdded: [
        { title: "Saltwind Atlas", author: "Mira Vale", series: "Standalone" },
        { title: "A Field Guide to Quiet Machines", author: "Tomas Arden", series: "Field Notes · Book 1" },
        { title: "The Remarkably Long Chronicle of Paper Harbors", author: "Nell Okoro", series: "Harbor Cycle · Book 3" },
        { title: "The Cartographer's Ledger", author: "Iris Quill", series: "Standalone" }
      ],
      recent: [
        { title: "The Glass Tide", author: "Rowan Hale", badge: "37%" },
        { title: "Night Orchard", author: "Nell Okoro", badge: "10%" },
        { title: "Lantern Coast Stories", author: "Rowan Hale", badge: "Read" },
        { title: "The Tide Almanac", author: "Iris Quill", badge: "Read" }
      ],
      pinned: [
        { title: "The Glass Tide", author: "Rowan Hale", badge: "37%" },
        { title: "Night Orchard", author: "Nell Okoro", badge: "10%" },
        { title: "The Tide Almanac", author: "Iris Quill", badge: "Read" }
      ]
    },
    stats: {
      streakDays: 12,
      minutesToday: 45,
      pagesToday: 38,
      minutesWeek: 318,
      booksFinished: 9,
      weekly: [
        { day: "Mon", minutes: 52 },
        { day: "Tue", minutes: 34 },
        { day: "Wed", minutes: 61 },
        { day: "Thu", minutes: 25 },
        { day: "Fri", minutes: 48 },
        { day: "Sat", minutes: 70 },
        { day: "Sun", minutes: 28 }
      ]
    },
    native: [
      { id: "settings", label: "Settings", icon: "settings" },
      { id: "file-transfer", label: "File Transfer", icon: "transfer" },
      { id: "file-explorer", label: "File Explorer", icon: "folder" },
      { id: "plugins", label: "Plugins", icon: "plug" }
    ],
    // Compatibility metadata for illustrative plugin entries only. Reading
    // Stats is a built-in screen of the home plugin (computed from CrossPoint's
    // /.crosspoint/reading_sessions.jsonl), not an installed plugin app, so it
    // is intentionally absent here.
    plugins: [
      { id: "library", title: "Library", subtitle: "Card catalogue, tabs and pins", badge: "Installed" },
      { id: "sketchpad", title: "Sketchpad", subtitle: "Quick notes and doodles", badge: "Installed" },
      { id: "sudoku", title: "Sudoku", subtitle: "Daily puzzle grid", badge: "Installed" }
    ],
    // Canonical launcher space: agnostic entry points. Each links to a plugin
    // target, a native target, or a built-in home screen (e.g. Reading Stats),
    // but has one uniform shape and no kind/grouping. Icons are distinct per
    // entry (plugin icons approximate each plugin's 64x64 manifest icon in
    // inline SVG for the mock). fixed: true marks mandatory destinations:
    // customizers may reorder them but never hide them.
    entries: [
      { id: "library", label: "Library", icon: "library", hint: "Open the full Library plugin catalogue", fixed: false },
      { id: "settings", label: "Settings", icon: "settings", hint: "Device and reading preferences", fixed: true },
      { id: "file-transfer", label: "File Transfer", icon: "transfer", hint: "Send books over Wi-Fi", fixed: true },
      { id: "reading-stats", label: "Reading Stats", icon: "reading-stats", hint: "Built-in reading stats screen", fixed: false },
      { id: "file-explorer", label: "File Explorer", icon: "explorer", hint: "Browse files on the card", fixed: true },
      { id: "plugins", label: "Plugins", icon: "plug", hint: "Plugin catalogue and updates", fixed: true },
      { id: "sketchpad", label: "Sketchpad", icon: "sketchpad", hint: "Quick notes and doodles", fixed: false },
      { id: "sudoku", label: "Sudoku", icon: "sudoku", hint: "Daily puzzle grid", fixed: false }
    ],
    // fixed: true marks mandatory home modules. The entries module is fixed so
    // the mandatory entry points (including Plugins) always stay reachable.
    modules: [
      { id: "book", label: "Current book", hint: "Cover, title, series, author and progress", fixed: false },
      { id: "stats-strip", label: "Reading stats strip", hint: "Streak and minutes link to Stats", fixed: false },
      { id: "library", label: "Built-in library", hint: "Recently Added, Recent and Pinned shelves", fixed: false },
      { id: "entries", label: "Entry points", hint: "Agnostic links to plugins and native features", fixed: true }
    ]
  };

  root.HOME_FIXTURES = fixtures;
  if (typeof module !== "undefined" && module.exports) {
    module.exports = fixtures;
  }
})(typeof window !== "undefined" ? window : globalThis);

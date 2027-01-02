# PRD — Bento Apps

Status: Approved (product + mockups, version 0.1.1 tabbed root; Phase 2 technical resolutions recorded in TECH-SPEC §0.2: 56 px icons, 56×56 radius-8 white-tile focused icon, generic write-failure copy, rate-limit copy without reset time, no HTTP validator/ETag, metadata retry semantics). Phase 2 technical spec: [`plugins/bento-apps/docs/TECH-SPEC.md`](../../../plugins/bento-apps/docs/TECH-SPEC.md)
Scope: plugin `plugins/bento-apps/` — folder `bento-apps`, manifest id
`org.example.bento-apps`, title **Bento Apps**, version **0.1.1**
Mockups: [`mockups/bento-apps/index.html`](mockups/bento-apps/index.html) · [gallery notes](mockups/bento-apps/README.md)

> **MVP is update-only; brand-new installs are deferred.** Bento Apps
> discovers all published Bento plugins (including newly published ones),
> shows each plugin's description on Plugin details, updates installed plugins
> in place (single or Update all), and self-updates. Installing a brand-new
> Bento plugin from Bento Apps is **out of MVP**: current stock CrossPoint
> (`develop` `c6c3ef2`) exposes no folder-creation call to Dessen apps, so
> updates/self-update work today but folder creation is pending. Upstream
> CrossPoint PR
> [#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)
> (authored by Katie, expected to merge) adds destination-parent creation to
> `dsn_fetch_to_sd`; adding brand-new plugin downloads to Bento Apps after it
> merges is tracked in follow-up issue
> [#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9). Until
> then, not-installed Bento plugins stay under **Available** with their
> description and a non-interactive Plugin Hub hint card — no Install action
> anywhere and no “firmware can’t create folders” UX in MVP.

## Mockups

480×800 e-ink design mockups; PNG previews are 2× captures (960×1600).

- [Installed tab (default)](mockups/bento-apps/screenshots/installed.png)
- [Updates tab — pending updates](mockups/bento-apps/screenshots/updates.png)
- [Updates tab — up to date](mockups/bento-apps/screenshots/updates-empty.png)
- [Available tab](mockups/bento-apps/screenshots/available.png)
- [No Bento plugins installed](mockups/bento-apps/screenshots/no-plugins.png)
- [Loading skeleton (boot / cold)](mockups/bento-apps/screenshots/skeleton.png)
- [Progress modal — Update all](mockups/bento-apps/screenshots/progress-all.png)
- [Progress modal — single plugin](mockups/bento-apps/screenshots/progress-single.png)
- [Progress modal — manual check](mockups/bento-apps/screenshots/progress-check.png)
- [Offline / error](mockups/bento-apps/screenshots/offline.png)
- [Plugins folder not found](mockups/bento-apps/screenshots/no-location.png)
- [Plugin details — update available](mockups/bento-apps/screenshots/details-update.png)
- [Plugin details — up to date](mockups/bento-apps/screenshots/details-up-to-date.png)
- [Plugin details — not installed](mockups/bento-apps/screenshots/details-available.png)

![Installed tab](mockups/bento-apps/screenshots/installed.png)
![Updates tab](mockups/bento-apps/screenshots/updates.png)
![Updates up to date](mockups/bento-apps/screenshots/updates-empty.png)
![Plugin details — update available](mockups/bento-apps/screenshots/details-update.png)
![Progress modal — Update all](mockups/bento-apps/screenshots/progress-all.png)
![Loading skeleton](mockups/bento-apps/screenshots/skeleton.png)

## 1. Problem

The five Bento plugins (Bento Home, Bento Library, Bento Firmware, Bento Stats,
Bento Webnovels) and Bento Apps itself are published as GitHub releases of
`kydorn/crosspoint-bento-plugins`. On the reader there is no Bento-aware way to
see which installed Bento plugins are current, to discover newly published
Bento plugins or read what each one does, or to apply updates:

- The reader has no browser and no file manager for release zips; updating
  means finding a computer, unzipping `<app>-<tag>.zip` into the SD card,
  replacing `/plugins/<app>/`, and trying not to overwrite local settings.
- A newly published Bento plugin is invisible on the device unless the user
  checks the repository on a computer; there is no on-device Bento catalog or
  description of what each Bento plugin is.
- Plugin Hub can install/update community plugins, but it is a separate generic
  catalog; it does not present the Bento list in the Bento visual language,
  does not show installed → latest Bento versions at a glance, and is not part
  of the Bento Home experience.
- Installed plugins can be in any of the three CrossPoint roots
  (`/.crosspoint/plugins`, `/plugins`, `/.plugins`); hand-copying often creates
  duplicates in another root.
- A user who only wants “keep my Bento plugins current” has to compare release
  tags (`bento-home-v0.3.0`, …) and assets (`bento-home-bento-home-v0.3.0.zip`)
  manually.
- Bento Apps itself must be updatable the same way as every other Bento
  plugin; once it has a release it should not require a computer or another
  plugin to update itself.
- Version numbers alone do not tell the user what a plugin is, especially for
  a newly published Bento plugin; the manifests already carry a short
  description.

## 2. Goals

- One on-device **Bento Apps** app that connects to Wi-Fi, checks the
  installed vs latest released version of every Bento plugin — **including
  Bento Apps itself** — and updates installed plugins that have a newer stable
  release, one at a time or with **Update all**.
- Update Bento Apps reliably in place from its own installed folder/root,
  even when no other Bento plugin is installed and no other plugin location
  can be discovered.
- Discover auto-published Bento plugins from the repository's GitHub releases
  (any plugin with at least one qualifying release), including newly published
  plugins that are not installed yet, so they are visible on-device with
  version, icon and description; installing them is deferred to follow-up
  issue [#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9).
- Show each plugin's real icon, fetched and cached with a clean fallback glyph.
- Show a readable per-plugin **description** on a second-level **Plugin
  details** screen, using the manifest `description` already present in
  installed and release manifests — no extra API request and no long text in
  the main list.
- Find Bento plugins wherever CrossPoint installed them; update in place in
  the existing root/folder without creating duplicates or losing local
  settings/data.
- Use the shared Bento chrome (`dessen_ui` status strip, back/title/rule
  header) and the shared `dessen_ui::ProgressModal` for downloads and upgrades.
- Feel instant and calm: realistic skeletons on a cold start, cached last-known
  state on later launches, no blank waits, no grey/dither selection fills.
- Keep scope tight: no settings, no beta channel, no Plugin Hub integration,
  no plugin manager.

## 3. Non-goals

- **Installing brand-new (not installed) plugins.** Deferred to follow-up
  issue [#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9) once
  upstream CrossPoint PR
  [#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)
  merges; MVP is update-only. Available rows are discovery-only and open
  Plugin details (description + non-interactive Plugin Hub hint card).
- **Uninstall / disable / enable / reorder / configure plugins.** That stays
  with CrossPoint Plugins and Plugin Hub.
- **Plugin Hub integration/handoff.** No Plugin Hub API calls, redirects or
  buttons; only a static hint line on Not installed details/empty states
  (`Use Home > Plugins > Plugin Hub.`).
- **Release notes / changelog screen.** Details shows only the manifest
  `description` as plain text; the GitHub release body is not rendered (keeps
  scope tight and avoids untrusted Markdown/text rendering).
- **Beta/pre-release channel, downgrade, pinned versions, custom
  repositories, GitHub tokens/accounts, telemetry, scheduled background
  checks, auto-reboot, or unattended updates.**
- **Update all handling Available plugins.** Update all updates only installed,
  updatable plugins; Available rows have no action.
- **Updating CrossPoint firmware or non-Bento plugins.**
- **Cryptographic release signing/verification** in MVP (trust = HTTPS from
  the fixed official repository + package manifest validation; see §5.14).

## 4. User, job and environment facts

### 4.1 Primary user and job

**Persona:** an Xteink X4 Pro (or other PSRAM CrossPoint reader) user who
already uses Bento Home / Library / Stats / Firmware / Webnovels, is used to
touching the screen and occasionally the device keys, values the calm Bento
e-ink look, and does not want destructive surprises.

**Job:** “Show me which of my Bento plugins have a newer version, show me the
new Bento plugins and what each one is, and bring my installed plugins
(including Bento Apps itself) up to date over Wi-Fi without breaking my data
or having to find a computer.”

**Secondary user:** plugin authors/maintainer — publishing a normal release in
the repo is enough for Bento Apps to discover it (and update installed copies)
on the next check; no separate catalog PR or firmware change is needed.

### 4.2 Verified repository and release facts (evidence)

Checked 2027-01-01 against the public remote
`https://github.com/kydorn/crosspoint-bento-plugins` (git remote
`git@github.com:kydorn/crosspoint-bento-plugins.git`; `gh api repos/...` reports
`private: false`, `visibility: public`).

| Fact | Evidence |
|---|---|
| Release tags are `<app>-v<version>`: `bento-home-v0.3.0`, `bento-library-v0.6.0`, `bento-firmware-v0.3.0`, `bento-stats-v0.2.0`, `bento-webnovels-v0.2.0`. | `gh release list` / `git ls-remote --tags`; `.github/workflows/release.yml`. |
| Each release has exactly one asset, named `<app>-<app>-v<version>.zip` (workflow: `$app-$GITHUB_REF_NAME.zip`): e.g. `bento-home-bento-home-v0.3.0.zip`. Sizes 37–188 KB (webnovels 187,754 B; stats 37,966 B; library 105,413 B; home 102,181 B; firmware 55,646 B). | `gh api repos/.../releases`; downloaded zip listing. |
| A release zip contains one top-level `<app>/` directory entry and flat files: `manifest.json`, `app.bin`, `<app>.png` (64×64 icon); Bento Webnovels additionally ships `README.md`, `device.json` and `plugin.js` (the other four current zips do not ship `README.md`). | `unzip -l`/`unzip -v` of all five release zips; release body/manifests. |
| Manifests carry a short **`description`** string: all source `plugins/*/app.json` files have `description` (e.g. Bento Library “Browse the books on your reader”, Bento Home “Calm e-ink home dashboard for books, reading and plugins”); the staged release `manifest.json` carries it too (verified in `bento-webnovels` release zip). | `plugins/*/app.json`; release `manifest.json`; `dsn` staged manifest. |
| Release bodies hold the app's CHANGELOG section (plain Markdown text). | Release API `body`; `.github/workflows/release.yml` (`dsn changelog --release-notes`). |
| All five plugins are installable dessen apps (`requires: ["psram"]`); manifests in source are `app.json`, staged card manifests are `manifest.json` with `title`, `description`, `id`, `version`, `icon`, `requires`. | `plugins/*/app.json`; release `manifest.json`; `plugins/bento-home/src/discovery.rs`. |
| GitHub releases API is publicly readable without a token: unauthenticated `GET /repos/kydorn/crosspoint-bento-plugins/releases?per_page=100` returned HTTP 200 with all 5 releases; response headers showed `x-ratelimit-limit: 60` per hour per IP (`x-ratelimit-remaining: 58`). | `curl -D` on the API endpoint. |
| CrossPoint discovers plugins from three roots in priority order: `/.crosspoint/plugins`, `/plugins`, `/.plugins`; direct child folders; earlier root wins on name collision; `.installing` marker quarantines a folder. | CrossPoint `docs/sd-plugins.md`, `src/util/PluginLocations.h`; Bento Home `discovery.rs` `ROOTS`. |
| Plugin Hub installs its runtime under `/.crosspoint/plugins/pluginhub/`; cross-root updates reuse the existing same-named plugin directory so local settings/tokens stay; updating preserves an existing root `config.json`. | Plugin Hub README; `PluginHubInstallActivity.cpp`. |
| Bento Home already reads `manifest.json` (≤8 KiB) `title`/`id`/`version`/`icon`/`requires` and validates `app.bin` (DSN1); it accepts legacy identities `library`/`org.example.library` and `reading-stats`/`org.example.reading-stats` (plus the renamed `bento-*` names). | `plugins/bento-home/src/discovery.rs`; rename commits and release notes. |
| A Dessen app can learn its own installed plugin folder with `dsn_fs_app_dir`: CrossPoint's `DessenAppActivity::loadApp()` sets `appDir` to the directory containing the running `app.bin` (`<root>/<name>`, e.g. `/plugins/bento-apps`), and `CrosspointServices::fsAppDir` returns that path; dessen docs describe it as “your own plugin folder” (`/plugins/myapp`); Bento Webnovels uses it with fallback `/plugins/bento-webnovels`, Bento Home stores settings/cache there. | CrossPoint `src/activities/plugins/DessenAppActivity.cpp` (`appDir = appPath.substr(0, slash)`), `CrosspointServices.cpp` `fsAppDir`; dessen `writing-apps.md`; `plugins/bento-webnovels/src/sys.rs`; `plugins/bento-home/src/device.rs`. |
| **Dessen storage ABI has no folder creation** (`develop` `c6c3ef2`, dessen `0a77ec1`): calls are `fs_list`, `fs_read`, `fs_write`, `fs_delete`, `fs_app_dir`, `fs_read_at`, `keystore`, `image_convert`, network/launch — **no mkdir/rename/plugin-install call**. `CrosspointServices::fsWrite` calls `Storage.openFileForWrite` → `SDCardManager::openFileForWrite` → `vol().open(path, O_RDWR|O_CREAT|O_TRUNC)`; SdFat does not create missing parent directories. Dessen docs: “No call makes folders”. | `dessen/abi/freeink.api`; CrossPoint `src/activities/plugins/CrosspointServices.{h,cpp}`; Free-Ink `freeink-sdk/libs/hardware/SDCardManager/src/SDCardManager.cpp:685`; dessen `docs/writing-apps.md:390`; XPUI dessen `system.md` storage list. |
| **`dsn_fetch_to_sd` also does not create parent folders** on current develop: `CrosspointServices::serviceAsyncWork` `Op::Fetch` calls `HttpDownloader::downloadToFile`, which opens `dest + ".part"` with `Storage.openFileForWrite` and no parent creation. Upstream PR **#4976** (“fix: memory for event-launched dessen apps, and downloads into new folders”, authored by Katie, **open/expected to merge** as of 2027-01-01) adds `Storage.ensureDirectoryExists(dest parent)` before the fetch. | CrossPoint `CrosspointServices.cpp` `fetchStart`/`serviceAsyncWork`; `src/network/HttpDownloader.cpp:289`; `gh pr view 4976`. |
| Firmware **does** have folder creation via `Storage.mkdir`/`ensureDirectoryExists`, used by web server `/mkdir`, `/api/fetch`, `/api/plugin-fs` (`CrossPointWebServer.cpp:2443,2702`), `PluginCatalogActivity::downloadBundle`, and `PluginHubInstallActivity`; Plugin Hub's browser `plugin.js` installs via `/mkdir` + `/api/fetch` + `/delete` during the File Transfer web session. None of these are callable from a running Dessen app (web server is a separate activity; app exits when opened; no always-on localhost API). | CrossPoint `src/network/CrossPointWebServer.cpp`; `PluginCatalogActivity.cpp`; `PluginHubInstallActivity.cpp`; Plugin Hub `plugin.js`; `CrossPointWebServerActivity.cpp`; `ActivityManager::goToFileTransfer`. |
| Brand-new install follow-up tracked in **kydorn/crosspoint-bento-plugins issue #9**: “Bento Apps: add brand-new plugin installs after CrossPoint PR #4976 merges” — only updates/self-update in MVP; revisit installs after #4976 lands. | `https://github.com/kydorn/crosspoint-bento-plugins/issues/9`. |
| Shared chrome/metrics: status strip at top 10, height 20, 22 px inset; header 56 px with 30 px three-stroke back arrow, bold title, 1 px edge-to-edge rule, content gap 12, 20 px margins. | `crates/dessen-ui/src/status.rs`, `header.rs`; Bento Stats/Webnovels goldens. |
| Shared `ProgressModal`: scrim, centred white rounded-20 2 px-outlined card (width `(w-48).clamp(280,520)`, height 248 with percent / 220 indeterminate), eyebrow `operation [· Step i of N]`, 2-line title, stage + percent + 14 px outlined bar; presentation-only (no buttons). Used by Bento Firmware version checks and Bento Webnovels check/update jobs. | `crates/dessen-ui/src/progress.rs`; firmware screenshot `07-checking-progress.png`; webnovels `screens.rs`/`jobs.rs`. |
| Skeletons are established: Bento Home hero+module skeleton, Bento Webnovels library skeleton (real header + button/card/cover placeholders). | `plugins/bento-home/tests/golden/bento-home/home-skeleton.png`; `plugins/bento-webnovels/src/views.rs` `SkeletonView`. |
| Network pattern: `dsn_wifi_connect`, `dsn_fetch_to_sd`/`dsn_net_request` via `xpui_dessen`; requests block while the app paints its own state first; errors map to “No Wi-Fi: join a network in the reader's settings”, “Could not check: no saved Wi-Fi network.”, HTTP 401/403 denied, cancellations. | `plugins/bento-webnovels/src/sys.rs`, `plugins/bento-firmware/src/online.rs`; dessen `writing-apps.md`. |

### 4.3 Consequences that shape the product (documented assumptions)

1. **MVP is update-only; brand-new installs are deferred.** Current CrossPoint
   `develop` has no Dessen-accessible folder creation (`dsn_fs_write` and
   `dsn_fetch_to_sd` fail on missing parent folders; no mkdir/install call in
   the ABI). Updates and self-update only write into an **existing** plugin
   folder, so they work on current stock firmware. Upstream CrossPoint PR
   [#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)
   (authored by Katie, expected to merge) adds parent-folder creation to
   `dsn_fetch_to_sd` (`Storage.ensureDirectoryExists`); adding brand-new
   plugin installs after it merges is tracked in
   [#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9). MVP has
   **no Install action/flow**; Available entries and their details (icon,
   version, description) remain visible, with a non-interactive Plugin Hub
   hint card. No upstream work is done in this phase.
2. **Updates need no new API and no atomic folder swap.** They write into the
   existing plugin folder; the flow stages/verifies the whole package first,
   backs up the files it will replace, marks the target with the CrossPoint
   `.installing` quarantine marker, writes package files, and restores on
   uncommitted failure; a committed update is never rolled back and only
   leftover cleanup is retried. Power loss mid-write is covered by the marker
   plus recovery on the next Bento Apps launch (except self-update; details
   §5.12).
3. **Self-update uses Bento Apps' own folder as a first-class target.**
   `dsn_fs_app_dir` returns the running plugin's own folder (e.g.
   `/plugins/bento-apps`); its parent is the plugin root. Self-update never
   depends on another plugin being installed or another plugin location being
   discoverable. Assumption for unusual hosts/emulators: the returned path is
   an absolute plugin folder path; trim trailing `/`; if `dsn_fs_app_dir` is
   unavailable or empty, locate the own folder by matching the installed
   `bento-apps` folder/manifest id in the conventional roots; if neither yields
   a usable folder, self-update is not offered and the no-location error is
   shown.
4. **Percent in the progress modal is stage-based, not byte-accurate.**
   A zip is fetched as one blocking request (existing Bento apps show stage
   milestones, e.g. Bento Firmware 33/66/100% across channels). Bento Apps uses
   honest stages: Downloading → Checking package → Writing files, with the
   plugin step counter for Update all.
5. **The repo is public and unauthenticated access works.** One releases
   request per check stays well inside the 60/hour/IP GitHub limit; icons and
   display metadata (including descriptions) come from installed manifests and
   repo raw paths (not the API limit) and are cached. No token is stored on
   the reader.
6. **Descriptions are already in manifests.** No API/schema change is needed:
   `description` is present in source `app.json` and staged/release
   `manifest.json`, and readable locally for installed plugins. Details shows
   only this short plain-text field; release notes/changelog stay out of scope.
7. **Plugin Hub hint is static only.** Not-installed details and the empty
   state may say `Use Home > Plugins > Plugin Hub.`; there is no
   Plugin Hub API integration, deep link, or redirect from Bento Apps.

## 5. Product behaviour

### 5.1 Source of truth and release discovery

- Fixed source: the public GitHub repository
  `kydorn/crosspoint-bento-plugins` (HTTPS only).
- A **check** reads the repository's GitHub releases list once and considers
  only releases that are **published, non-draft, non-prerelease**, whose tag
  has the shape `<app>-v<MAJOR>.<MINOR>.<PATCH>` and has at least one `.zip`
  asset. Each such app becomes a Bento plugin entry — including apps with no
  installed copy (auto-discovery), and including `bento-apps` itself once it
  has a release.
- One latest stable release per app: highest valid `MAJOR.MINOR.PATCH`
  (numeric compare, same rule as CrossPoint's plugin version compare). Malformed
  tags, drafts, prereleases, releases without a zip asset, and legacy/unrelated
  tags are ignored without failing the check.
- The release asset is matched by its `.zip` suffix rather than by exact
  filename (the real pattern is `<app>-<app>-v<version>.zip`); its contents are
  validated after download (§5.12).
- The plugin's display title, description and icon name come from the repo
  manifest at that release (`plugins/<app>/app.json` raw path or the staged
  manifest), cached per app/version; fallback title is the folder-derived name
  and fallback description is `No description`. Release body/notes are not
  displayed in MVP.
- To discover new plugins on every update check, the app derives the app name
  from the release tag (`<app>-v<version>` → `<app>`), so a new app with one
  qualifying release — including `bento-apps` — appears at the next check with
  no Bento Apps update.
- Network request count per check: one releases API request + cached-or-raw
  manifest/icon fetches only for apps whose icon/version/description cache is
  missing or stale. Raw GitHub URLs do not consume the API rate limit.
- **Bento Apps has no release yet:** before a `bento-apps` release exists in
  the repo, the self app is simply not in the discovery list; it is not shown
  as an update or an Available plugin, nothing crashes, and all other Bento
  plugins behave normally. **Only Bento Apps release exists:** discovery yields
  just the self entry; its row/status and self-update work with no other
  plugins present.

### 5.2 Installed plugin resolution and own-location fallback

- Scan the three CrossPoint plugin roots in CrossPoint's priority order:
  `/.crosspoint/plugins`, `/plugins`, `/.plugins`. Only direct child folders;
  skip dot folders; skip folders carrying `.installing` (quarantined by
  CrossPoint/Plugin Hub); earlier root wins on duplicate folder name (the
  shadowed copy is not listed or touched).
- **Resolve Bento Apps' own location** from `dsn_fs_app_dir` (verified to
  return the running plugin's own folder, e.g. `/plugins/bento-apps`; parent =
  plugin root). Normalize a trailing `/`; the own folder name is the folder
  basename and the own root is its parent. If `dsn_fs_app_dir` is missing or
  empty, fall back to finding the folder whose manifest id is
  `org.example.bento-apps` / folder `bento-apps` in the roots; if that also
  fails, self-update is not offered and the no-location state applies.
- **Fallback rule:** whenever scanning the three conventional roots finds no
  plugin locations (or none of the roots can be listed), derive the plugin
  root from Bento Apps' own folder (the parent path) and scan that root too.
  Even when a conventional scan returned nothing, if the own root is readable,
  scan it for other installed plugins as well — the own location is a source
  of plugin discovery, not only a self-update target.
- **Always include Bento Apps itself** as an installed Bento plugin when its
  folder/version is readable and a `bento-apps` release exists in the check
  result, even if its root was not in the conventional scan result or the
  conventional roots were unreadable. When no `bento-apps` release exists, the
  own installation is ignored for the list (no update row, no crash) while it
  still serves as the fallback plugin root.
- An installed Bento plugin is identified by folder name matching an app from
  the releases list, or by manifest id matching a Bento app id, including the
  known pre-rename legacy identities:
  `library`/`org.example.library` → Bento Library,
  `firmware`/`org.example.firmware` → Bento Firmware,
  `reading-stats`/`org.example.reading-stats` → Bento Stats,
  `webnovel-reloaded`/`org.example.webnovel-reloaded` → Bento Webnovels,
  with the current `bento-*` folders/ids as the primary names
  (`bento-apps` / `org.example.bento-apps` for the self app).
- Read `manifest.json` from the installed folder (bounded; `title`, `id`,
  `version`, `icon`, `description`). Non-Bento plugins (Sketchpad, Sudoku,
  Plugin Hub, native catalog plugins, web-only plugins) are ignored.
- **Update target = the discovered existing folder in its existing root**,
  preserved exactly (same path/folder name, no duplicate in another root).
  For self-update, target = Bento Apps' own folder (`dirname(dsn_fs_app_dir)` +
  own folder basename); never move a plugin between roots, never create a new
  folder. (Brand-new installs/root selection are deferred to issue #9.)
- If neither the three roots nor the own plugin folder can be opened/listed,
  show **Plugins folder not found** (§5.13). If roots/own folder exist but no
  Bento plugin matches a published release (for example only Bento Apps is
  installed and it has no release yet), show **No Bento plugins installed**
  and still list release-discovered plugins under Available. If only Bento
  Apps is installed and a `bento-apps` release exists, the list contains the
  Bento Apps row plus any Available plugins (not the empty state).

### 5.3 Version comparison

- Versions are `MAJOR.MINOR.PATCH` (three numeric components, no suffix).
- For each discovered app that is installed — including `bento-apps` matched
  against its own folder/version:
  - latest valid version newer than installed version → in **Installed** with
    the full version transition `<old> -> <new>` plus the short outlined
    non-interactive **New** pill, and in **Updates** with the same full
    transition (no pill); details screen offers Update;
  - installed equal or newer than latest → in **Installed** as up to date,
    subtitle `<version>` only (`0.6.0`), no update action; never offer a
    downgrade;
  - installed manifest missing/unparseable version or malformed version →
    treat as update available when latest is valid (same as CrossPoint's
    plugin catalog);
  - malformed latest version → ignore that release (never offer it);
  - no `bento-apps` release exists → self is not listed as update/available
    (no crash).
- Apps with no installed copy → **Available** tab, root subtitle
  `Latest <version>`; details shows the description and a non-interactive
  Plugin Hub hint card; no install/update action in MVP.

### 5.4 First launch and update check

- Bento Apps is a normal plugin launched from Bento Home's shortcut or
  Home → Plugins; root Back exits.
- On launch:
  1. **First frame is always the loading skeleton (§7):** screen construction
     only reads cheap status/clock/battery/size/inset chrome and enters Boot;
     keys/swipes/taps are ignored and Back is disabled while Boot runs.
  2. **After the first skeleton frame (Boot work):** resolve own folder/root,
     read the cached last successful check snapshot + cached icons, run
     launch recovery before scan, scan installed Bento plugins locally
     (including own-location fallback), merge rows and load cached icons.
     Warm cache then paints the **Installed** tab promptly with no network;
     stale cache paints Installed then auto-checks; no cache stays
     `ColdLoading` to its check. Launch always lands on Installed; an
     auto-check that discovers updates adds full vector-arrow transitions +
     **New** pills in Installed and fills Updates without auto-switching.
  3. **No cache:** after Boot, connect Wi-Fi if needed and fetch releases. On
     success, replace the skeleton with the Installed list; on failure, show
     the error state.
  4. **Cache present:** paint the Installed tab after Boot. On Updates, show
     the summary line and a quiet `Checking…` state while stale. If the last
     successful check is less than **10 minutes** old, skip the automatic
     network check; otherwise run the check and update rows in place while
     staying on the current tab (with `Checked just now` on Updates). Manual
     refresh always checks.
  5. **Check fails with cache present:** keep showing the current tab's
     cached content with an inline notice/banner `Offline · Showing last
     check <when>` (or the matching rate-limit/error note) below the tabs and
     above tab content; nothing is deleted. Update actions remain reachable
     via details and attempt a Wi-Fi/network retry.
- Manual refresh: header trailing refresh icon button on root and Plugin
  details (plain shared black glyph on the white header, no focus
  background/tile/ring; 56×56 tap target; touch-only, not a keyboard focus
  stop); tapping it re-checks even with a fresh cache. Manual Refresh and
  Retry/check actions
  show the shared indeterminate `ProgressModal` (`Checking` eyebrow, title
  `Bento Apps`, stage `Connecting to Wi-Fi` only if connecting then `Checking
  GitHub`, no percent/bar); it closes on completion/failure and updates the
  list (or the open details row, keeping details open). On cached failure the
  root keeps its offline/rate-limit/error banner and details shows the same
  failure banner above ABOUT instead of silence. Back is ignored while the
  blocking check runs; tapping Refresh during a check is a no-op. The initial
  automatic check may keep the current cached/skeleton behavior without the
  modal.
- A successful check rewrites the cache (last checked time, releases, metadata
  including descriptions, icons) even if nothing changed.
- No auto-check while an update job is running; after an update job finishes,
  the list is refreshed from the successful check + rescanned installed
  versions without an extra network request unless a new check is needed.

### 5.5 Main screen states (tabbed root)

The root is a tabbed view (480×800, 20 px margins, shared status strip +
header) with shared segmented pill tabs **Installed | Updates | Available**
below the header: 56 px touch row, 40 px 2 px-outlined outer pill, 4 px inner
inset, active tab solid black with white text, inactive paper with black text.
**Default active tab on launch is Installed.** Tabs switch by touch,
keyboard Left/Right and horizontal swipe (clamped at ends); Up/Down navigate
content/actions; PageUp/PageDown and vertical swipes page within the current
tab. Switching tabs resets page to 0 and focus to the first actionable
row/button in the tab (or none if empty; Updates empty focuses Refresh).
Details Back returns to the origin tab/page/focus. Tabs are hidden on full
error screens and details, and tab switching is disabled while a blocking
check/update modal is active. Cached offline notice/banner appears below the
tabs above tab content. There are **no root section captions** and no mixed
list.

1. **Installed tab (default):** all installed Bento plugins (self only when a
   release exists as before). No summary, Update all or all-good card here.
   - Row subtitle up-to-date: just the version, e.g. `0.6.0` (no `Installed`,
     no `· Up to date`, no `Latest`, no checkmark/status chip).
   - Row subtitle update available: the full logical transition
     `0.5.10 -> 0.6.0` (rendered as two text segments with a drawn vector
     arrow glyph; no ASCII `->` or Unicode arrow text on screen) plus a short
     non-interactive 2 px rounded-outline **New** pill before the chevron
     (white outline/text on focused solid-black rows; black outline/text on
     paper; stroke-only tag, never a capsule/tap target). The short pill keeps
     the full transition and our own Bento plugin names un-truncated;
     rows still open Plugin details.
   - Per-tab footer readout `shown/total plugins` for installed items; hidden
     at 0.
2. **Updates tab:** only installed apps with pending updates.
   - Updates > 0: summary line (`N updates available` left; `Checked just
     now` / `Last checked 2h ago` / `Checking…` right, full measured widths),
     solid-black primary **Update all (N)** 56 px button, then rows with the
     full `0.5.10 -> 0.6.0` transition drawn with the vector arrow glyph (no
     pill; whole rows open details); per-tab footer `shown/total plugins` for
     update items.
   - Updates == 0: outlined paper informational empty card (2 px black
     rounded-20 outline, black 24 px checkmark + bold title + small subtext,
     never solid black): title **You are up to date**, subtext
     `N Bento plugins · checked just now` (`1 Bento plugin · checked just
     now` singular); with zero installed: **Nothing to update** /
     `No installed Bento plugins`. Below it a full-width 56 px solid-black
     primary **Refresh** button (separate from the plain header Refresh icon)
     runs the same manual check/`Checking` modal; it is the sole content
     focus stop in the empty state. No footer readout. After Update all or a
     single update finishes while Updates is active, stay on Updates → empty
     state + notice + Refresh button.
3. **Available tab:** published Bento plugins not installed. Row subtitle
   `Latest 0.2.0` (no `· Not installed`; the tab already says Available);
   rows open details with description + static Plugin Hub hint card; no
   Install action/button (folder-creation limitation, issue #9). If none
   available: outlined paper empty card **No new Bento plugins** /
   full `All published Bento plugins are installed` (wrapped to a complete
   second line if it cannot fit on one line at device metrics; never
   ellipsized); no footer readout. Per-tab footer `shown/total plugins` for
   available items otherwise.
4. **Plugin row card** (full width 440×96, 2 px outlined rounded 20):
   - whole row navigates to **Plugin details** (chevron right; touch anywhere
     on the card; keyboard focus + Confirm). No per-row Update/Install
     action; single update stays in details, Update all stays on Updates.
   - 56×56 real icon at left (cached 56×56 from 64×64 asset; fallback glyph
     if missing); bold title (our own Bento plugin names never ellipsize at
     480×800; third-party manifest titles may ellipsize only when genuinely
     too long), small subtitle per tab above.
   - focused row = solid black card, white title/subtitle/vector arrow/chevron,
     56×56 white radius-8 tile behind the black icon; resting rows paper with
     2 px black outline and black chevron/arrow. **New** pill is white
     outlined/text on focused rows and black outlined/text on paper.
5. **Pagination/footer:** each tab paginates independently: complete cards
   only (no pixel-scrolled partial rows), capacity from the real viewport
   below tabs, notice/banner and the tab's top block/empty state. Footer
   band reserves `small_lh + 4`; footer readout is per current tab:
   `shown/total plugins` always plural (`4/5`, `5/5`, `3/3`, `4/8`, `8/8`,
   `1/1 plugins`), right-aligned small regular at bottom margin, hidden on
   empty tabs/errors/details, fixed during page switches. Column skeleton
   placeholder aligned to this readout.
6. **Transient notice/banner** (small bold, up to 2 lines; only while shown)
   below tabs above current tab content: cached offline/rate-limit/error
   banner; job results `Updated 3 plugins.`, `Updated 2 · 1 failed.`,
   `Couldn't update Bento Library. Old version kept.`, `Update cancelled.`,
   `Bento Apps updated — reopen to use it.`; recovery/incomplete notices.
7. **Full errors** (`FolderNotFound`, no-cache check failure): tabs hidden;
   existing outlined error card + focused Retry at content top; Back exits.

Visual rules: ink/paper only; selected/focused/primary = solid black with
white text/icons (focused rows, primary buttons including Updates-empty
Refresh, active tabs); resting/informational = paper + 2 px black outline
including `You are up to date` / `No new Bento plugins` cards; the **New**
pill is an outlined non-interactive tag (never a capsule/button); no grey or
dither fills except the shared `ProgressModal` scrim.

**Copy, vector arrows and ellipsis policy (0.1.1, non-negotiable):**
- Visual version transitions (`0.1.0` to `0.2.0` on Installed/Updates rows
  and `Installed 0.1.0` to `Latest 0.2.0` in Details) are drawn as text
  segments separated by a crisp vector arrow glyph (short shaft + arrowhead,
  same ink, vertically centered with the small font). Never paint ASCII `->`
  or a Unicode arrow (`→`, `➔`) as screen text; logical/inspect/accessibility
  strings keep ASCII `->` so tests and descriptions stay stable.
- Ellipsis/truncation is ONLY for dynamic/user-provided content that can
  genuinely be arbitrarily long (book titles, series, authors, long
  user-supplied/custom names/descriptions, third-party plugin manifest
  titles/descriptions from unknown plugins). NEVER ellipsize static
  product/UI copy: tabs, buttons, pills/badges, captions, footer/readout,
  hints, empty/error cards, notices, version/status lines, modal
  labels/stages, accessibility strings. Our own Bento plugin names (Bento
  Apps, Bento Home, Bento Library, Bento Firmware, Bento Stats, Bento
  Webnovels) are our content and must fit in full at 480×800, including
  focused and Installed transition + **New** pill states. If static copy
  would truncate, fix layout (widen/reposition/wrap complete lines/adjust
  gaps) or shorten copy — design/copy is wrong, not the text. Combined
  notices may shorten only the dynamic plugin-title segment so static notice
  copy stays visible; empty/info card bodies wrap to complete lines.

### 5.6 Plugin details (second level)

Tapping any plugin row (Installed, Updates, or Available — including Bento
Apps itself once it has a release) opens the **Plugin details** screen.
Back (arrow/Back key) returns to the origin tab with its page/focus preserved.
Rows show no long text on the main list.

Content (480×800, shared status strip + header title `Plugin details` with
plain shared black back arrow on paper — no black Back square/focus stop —
and a plain shared black trailing Refresh glyph matching root; touch-only, no
black focus background/tile/ring, inspect focused="no"; 1 px rule):

1. **Identity block:** real plugin icon (56 px centred in a 72 px, 2 px
   rounded frame; same 56×56 icon cache; glyph fallback), bold title (never
   ellipsized for our own Bento plugin names at 480×800; dynamic third-party
   manifest titles may ellipsize only when genuinely too long), version line,
   and status with a clear 8 px gap below
   the version line and the 12 px status checkmark vertically centered in the
   status font line box:
   - update available: logical `Installed 0.5.10 -> Latest 0.6.0` rendered
     with the vector arrow glyph (no ASCII arrow on screen), status
     **Update available**;
   - up to date: `Version 0.3.0`, status **✓ Up to date** (simplified; no
     repeated Installed/Latest);
   - not installed: `Latest 0.2.0`, status **Not installed**.
2. **About:** quiet hairline caption + plain-text **description** wrapped to
   the content width (`manifest.json description`; prefer the latest release
   manifest description from the cached check metadata, fall back to the
   installed manifest's description if the release description is absent;
   missing/empty/invalid → `No description`). Single spacing, no Markdown/
   release notes rendering. Long descriptions wrap and the description area
   scrolls vertically within the middle region; identity and bottom action
   stay fixed.
3. **Bottom actions (fixed, ≥56 px each):**
   - update available (installed non-self): stacked **Open** (outlined
     secondary) above **Update** (full-width solid-black primary; starts the
     single-plugin update job);
   - up to date (installed non-self): one full-width 56 px solid-black
     primary **Open** button (the redundant bottom "Up to date / Version X is
     the latest." status card is removed; identity status is authoritative);
   - installed Bento Apps itself: no **Open** (avoids recursive self-open);
     update-available self shows full-width primary Update, up-to-date self
     has no bottom action;
   - not installed: non-interactive outlined status card with **Not
     installed** and `Use Home > Plugins > Plugin Hub.` — no Open or Update
     (brand-new installs are deferred to issue #9).
   **Open** launches an installed non-self plugin with
   `dsn_open_app(<target dir>/app.bin)`; on success the system leaves Bento
   Apps and opens the target; on a non-zero result details shows the notice
   `Couldn't open Bento X.` while staying on details.

Behaviour:
- The details screen renders immediately from local/cached data (no separate
  skeleton or network call); description comes from cached release metadata or
  the installed manifest. If the metadata/description isn't available yet,
  show `No description` rather than blocking.
- **Update** (only when update available) starts the single-plugin job with
  the shared progress modal (eyebrow `Updating`, title = plugin display name,
  no step counter, stages as §5.10). On completion or failure the modal closes
  and the app returns to the root on the origin tab (refreshed rows +
  completion/failure notice; Updates becomes its empty state if no updates
  remain). Back during the job follows §5.7. A details-triggered update
  launched from Updates stays on Updates; from Installed stays on Installed.
- Touch: Back header target (always plain arrow; returns to list), trailing
  Refresh icon (plain black glyph on paper; 56×56 tap target; starts manual
  check), Open/Update buttons ≥56 px, description scroll swipes inside the
  middle area.
- Keys: Back is never a focus stop, and header Refresh is touch-only (never a
  focus stop). Focus stops are Open (installed non-self) and Update (update
  available) only, with directional clamp (Up/Left previous, Down/Right next,
  no wrap); initial focus is `Update` when update-available, else `Open` when
  installed non-self, else no focus stop (not-installed or self up-to-date has
  only header icons and Up/Down/Confirm do nothing); Confirm activates the
  focused control (Open launches, Update starts the single update); Back key
  returns to the main list; PageUp/PageDown and swipes scroll a long
  description.
- Details Refresh (tap on the plain trailing icon) runs the manual check with
  the shared `Checking` modal and keeps details open; after success the
  row/status/description synchronize, and cached failure shows the
  offline/error banner above ABOUT (e.g. `Offline · Showing last check
  <age>`). Back is ignored while the check blocks.
- Inspect/accessibility: `bar "Plugin details" pushed=yes`, unfocused back
  button, plain trailing `Refresh` icon button (`style=icon focused=no`),
  description/status/notice text, `Open <title>` (label Open, bordered or
  prominent when focused/primary) and `Update <title>` (label Update,
  prominent) buttons when present; not installed shows static hint text and
  no action button role.
- Release notes/changelog are **not** shown (out of scope); no extra API
  request is made for descriptions (part of the existing manifest fetch/
  install scan, cached per app/version).

### 5.7 Updating: single plugin and Update all

- **Single plugin:** tapping **Update** on Plugin details starts the job for
  that plugin. Modal shows `Updating` (no step counter when one plugin),
  title = plugin display name, stages Downloading → Checking package →
  Writing files → closes on completion; return to the **origin tab**,
  refresh installed versions, move the row to Up to date if successful, and
  show `Updated Bento Library.` (or failure notice, old version kept; row
  stays in Updates). If launched from Updates and no updates remain, Updates
  shows its empty `You are up to date` card + notice + Refresh button.
  Available/up-to-date details never offer Update.
- **Update all:** tapping `Update all (N)` on the Updates tab queues every
  Updates row in on-screen order (top to bottom), **with Bento Apps itself
  queued last whenever it is one of the updates**. It never touches Available
  plugins. Modal shows `Updating · Plugin 1 of 3`, title = current plugin
  name, same stages.
  - A failure in one plugin does **not** stop the queue; it records that
    plugin as failed, keeps its old version, and continues with the next.
  - At the end: close modal, rescan installed versions, move updated rows to
    Up to date/Installed, show completion notice with counts; if any failed,
    show `Updated 2 · 1 failed.` and keep the failed row(s) in Updates with
    its error notice. Installed/Available tabs reflect the refreshed rows.
  - Stay on **Updates**: if all updates succeeded (none pending), Updates
    shows the outlined `You are up to date` empty card + completion notice +
    focused primary **Refresh** button; if some failed, Updates shows summary
    + `Update all (N)` for the remaining failures + notice.
- **Back during an update job:** while Downloading, Back cancels the current
  transfer and the rest of the queue; the current plugin is untouched (staged
  download discarded) and already-completed plugins stay updated; return to
  the list (or main list when from details) with `Update cancelled.` During
  Checking package / Writing files (short, blocking) Back is ignored until
  the plugin completes or is restored (committed updates only finish
  cleanup), to avoid leaving a half-written plugin. No other input during the
  modal.
- Attributes/policy: downloaded bytes are verified and all-or-nothing per
  plugin; `Update all` is not offered when N = 0; detail Update is shown only
  for update-available rows.

### 5.8 Deferred: brand-new plugin installs (post-MVP, issue #9)

Brand-new plugin installation from Bento Apps is **not in MVP** and has no
Install button/flow. Rationale and follow-up:

- Current stock CrossPoint (`develop` `c6c3ef2`) exposes no folder-creation
  call to Dessen apps; `dsn_fs_write` and `dsn_fetch_to_sd` fail if the parent
  plugin folder does not exist, so a Dessen app cannot create
  `<root>/<new-app>/` today.
- Upstream CrossPoint PR
  [#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)
  (authored by Katie, expected to merge) makes `dsn_fetch_to_sd` create the
  destination's parent folders (`Storage.ensureDirectoryExists`).
- Adding brand-new downloads/installs to Bento Apps after #4976 merges is
  tracked in **kydorn/crosspoint-bento-plugins issue #9**
  ([https://github.com/kydorn/crosspoint-bento-plugins/issues/9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9)).
- In MVP, newly discovered not-installed plugins remain visible under
  **Available** with full description in Plugin details and the non-interactive
  Plugin Hub hint card — discovery and description work now; install is
  deferred. Future product direction (for #9, not this PRD’s MVP): Install
  action on Not installed details, shared `Install` progress modal, root
  selection/conflict handling and cleanup. No upstream work or implementation
  in this phase.

### 5.9 Icons and descriptions

- Installed plugins: use the local manifest icon immediately on first paint
  (no network wait), converted and cached as a 56×56 1-bit BMP (~510 B BMP,
  ~392 B decoded) in Bento Apps' app folder (Home/BMP pattern; conversion of
  a missing cache is scheduled in a bounded stage after the first frame).
  Local manifest `description` is available immediately for details.
- Latest/available icons and descriptions: after a successful check, fetch
  each plugin's icon and metadata (title/description/icon name) from the repo
  at the release tag (raw GitHub path; not API-rate-limited) and cache them
  keyed by app + version + icon file name. Metadata/icon cache validity is
  tracked per app/version; a failed raw fetch stays a missing cache entry and
  is retried on the next successful check (previous display fields may be
  carried for display only; they are never used to reject a package).
- Bento Apps' own manifest icon uses CrossPoint's native **Blocks** glyph
  rendered from `freeink-sdk/libs/assets/Icons/lucide/icons/blocks.svg` as a
  crisp 64×64 1-bit black-on-white PNG (`bento-apps.png`, 208 B), matching the
  other plugin icons and the firmware Plugins/Blocks icon.
  Metadata is authoritative only when it has a non-empty title, a valid
  non-empty icon name, and any present `id`/`version` matches the release;
  missing/invalid metadata or icon fetch keeps the previous display fields and
  prior cached release icon (available rows included), and an icon-name change
  invalidates the old icon cache and queues the new fetch.
- Fetch/conversion failure never fails the check: keep a previous cached icon
  if any (same-name regeneration can lose the old BMP; the converter removes
  the destination before/on error), otherwise draw the generic outlined
  plugin glyph in the 56 px slot (honest, no broken-image icon, no blank
  hole). Missing description shows `No description`. Icons are rendered in
  black/white; focused solid-black rows draw a 56×56 white tile (radius 8)
  exactly at the icon box behind the black icon, with a fallback glyph in
  black on the same tile. Details draws the same 56×56 icon centred in its
  72 px frame.

### 5.10 Shared progress modal stages

Uses `dessen_ui::ProgressModal` with no custom chrome; card + scrim match the
existing Bento Firmware/Webnovels modals.

| Field | Single update (from details) | Update all (from main) |
|---|---|---|
| Eyebrow | `Updating` | `Updating · Plugin i of N` (`ProgressStep { label: "Plugin", index, total }`) |
| Title | Plugin display title (e.g. `Bento Library`), max 2 wrapped lines | Current plugin display title |
| Stage 1 | `Connecting to Wi-Fi` (only if the connection was lost; no percent or 0%) | `Connecting to Wi-Fi` before the first plugin |
| Stage 2 | `Downloading` | `Downloading` |
| Stage 3 | `Checking package` | `Checking package` |
| Stage 4 | `Writing files` | `Writing files` |
| Percent | Stage-based milestones, monotonic; indeterminate allowed only before the first byte if no milestone applies | Overall stage-based percent across the queue (weights plugin index + stage); monotonic; never decreases |
| Progress bar | Shared 14 px outlined track + solid black fill (42/92% in mockups are representative snapshots) | Same |
| Interaction | None inside the modal; Back cancels Download as §5.7 | Same |

Manual root/details Refresh and Retry/check actions use the same shared
`ProgressModal` in its indeterminate form (220 px card, no percent/bar):
eyebrow `Checking`, title `Bento Apps`, stage `Connecting to Wi-Fi` (only if
connecting) then `Checking GitHub`; it closes on completion/failure.

No cancel button (shared modal has no buttons; Back handles cancellation).
After the last plugin the modal closes; no persistent “Done” modal — the
completion notice and updated list are the result. (An Install variant is
deferred with issue #9.)

### 5.11 Completion, self-update and relaunch

- **Bento Apps self-update is first-class:** once a release with tag
  `bento-apps-v<version>` exists in the repo, Bento Apps appears in the list
  like any other Bento plugin (installed version from its own manifest.json,
  latest from the release). It can self-update via its own Plugin details →
  Update or via Update all (queued last). Its target is its own installed
  folder from `dsn_fs_app_dir`; this works even when it is the only Bento
  plugin installed, when no other plugin location can be discovered, or when
  the only release in the repo is `bento-apps`. It never depends on another
  plugin being found.
- **Self-update from the installed 0.1.0:** Bento Apps 0.1.1 is a newer
  release than the installed 0.1.0, so once `bento-apps-v0.1.1` is published
  the running 0.1.0 app discovers 0.1.1 in the Installed row/Updates tab and
  updates itself from its own folder in place (Update or Update all last).
- Updated plugins take effect the next time they are launched; no reboot or
  relaunch is needed for Bento Home/Library/Stats/Firmware/Webnovels because
  Bento Apps is the running app.
- **Self-update while running:** writes its own files in place; no
  `.installing` marker on its own folder (so a mid-update reader can still
  launch Bento Apps for recovery); files are backed up and restored on
  ordinary (uncommitted) failure; a committed self-update is never rolled
  back and only leftover cleanup is retried on next launch; notice after
  completion is `Bento Apps updated — reopen to use it.` (or
  `Bento Apps updated — reopen to use it. Cleanup pending.` if a cleanup
  delete failed). No automatic relaunch/exit. If the self-update fails, the
  old running version stays usable and the row remains in Updates with the
  failure notice.
- **Completion and cleanup notices:** single plugin update shows `Updated
  <title>.` (or `Updated Bento X. Cleanup pending.` if a committed cleanup
  delete failed); Update all shows `Updated N plugins.` (or `Updated N
  plugins. Cleanup pending.`) and `Updated M · K failed.` when any failed;
  self-update as above. If removing `.installing` fails after the commit
  marker is valid, show `Couldn't finish updating Bento X. It will finish next
  launch.` (counted as failed in Update all); the committed files stay and
  next launch finishes the cleanup without restoring old files.
- Bento Home shortcuts update on the next Home discovery/launch; no cache
  invalidation of other plugins is performed by Bento Apps.

### 5.12 Storage, safety and rollback (product level)

- **Touched files:** only files present in the release zip's `<app>/` folder
  (manifest, app.bin, icon, README, device.json/plugin.js if shipped). All
  other files in the plugin folder (e.g. `config.json`, library settings,
  pins, reading cache, user data) are left untouched. No files are deleted
  from the plugin folder; stale files from older versions may remain and are
  harmless. Updates only target existing plugin folders (brand-new installs
  deferred to issue #9).
- **Never** writes outside the target existing plugin folder and its own app
  folder (cache/backup/temp), and never into another root or a new directory.
  Reject zip entries with traversal, absolute paths, nested subdirectories
  beyond expected files, or missing required files (`manifest.json`,
  `app.bin`).
- **Validation before write:** zip downloaded to temp in the app folder,
  checked for expected single top-level `<app>/` folder, manifest readable and
  valid JSON, manifest id/title matches the Bento app (accepting legacy
  aliases, including `bento-apps` self), manifest version equals the release
  version, expected launchable `app.bin` present and DSN1 header valid, bounded
  sizes (within heap/temp budget). Any mismatch → abort, old plugin untouched,
  notice `Couldn't verify Bento X package. Old version kept.`
- **Per-plugin transaction:**
  1. Download to temp; verify before touching the plugin.
  2. Precheck that the target plugin folder still has the expected
     manifest/app/version and no `.installing` marker; then back up the old
     package files into Bento Apps' app folder (bounded; only allowlisted
     package files, not user data).
  3. Write `.installing` marker into the target folder (CrossPoint hides it
     from discovery), overwrite allowlisted package files one by one (manifest
     last), write a committed marker (`.done`, exact content validated), then
     remove the marker.
  4. On any write failure (IO/card full; the ABI does not distinguish them),
     or if the committed marker write is incomplete/invalid: delete any
     partial marker, restore the backed-up files, remove `.installing` only
     after restore succeeds (keep backups/record for retry if marker removal
     fails), report `Couldn't update Bento X. Old version kept.`
  5. **Commit and cleanup:** once the committed marker is valid, the update is
     committed and is **never restored/rolled back**; leftover cleanup
     (`_update.zip`, backups, record, then committed marker last only after
     the record is confirmed absent) is retried on next launch. Cleanup
     ordering never deletes the committed marker while a record remains; an
     already-absent file counts as successfully cleaned. A committed update
     whose marker removal or cleanup delete failed shows `Couldn't finish
     updating Bento X. It will finish next launch.` (marker removal) or
     `Updated Bento X. Cleanup pending.` / `Updated N plugins. Cleanup
     pending.` (cleanup delete), and finishes on next launch without
     restoring old files.
  6. Power loss / crash mid-write: `.installing` marker keeps the half-written
     plugin out of CrossPoint discovery. On the next Bento Apps launch before
     scanning: an **uncommitted** backup/record (no valid committed marker)
     is restored (marker absent after a crash before marker write counts as
     removed success), `.installing` removed after restore, and its backups
     cleaned; a **committed** update (valid committed marker, including self
     updates) is never restored — recovery only removes `.installing` and
     cleans leftovers in the order above. Invalid/empty/partial committed
     markers are treated as uncommitted. Leftover `.installing` markers
     without a backup/record are surfaced (`Incomplete install: Bento X —
     reinstall from Plugin Hub`) and never silently launched as current.
- **Self-update special case:** target = own folder; back up and write its own
  files; no `.installing` marker on its own folder; on partial failure
  restore; notice directs reopen. Do not update itself first in Update all.
  The residual power-loss risk during self-update is accepted at product
  level: worst case Bento Apps is reinstalled by hand; other plugins are
  unaffected. Recovery checks for own-update records on next launch: an
  uncommitted self record is restored, while a committed self update is never
  rolled back and only its leftover cleanup is completed. Launch recovery
  reports genuine quarantined/incomplete installs with the reinstall hint;
  committed cleanup-pending/marker-retry, corrupt records and a recovery list
  read failure use quiet retry/cleanup notice wording, never the reinstall
  hint.
- **Package allowlist / no user config overwrite:** packages may contain only
  `manifest.json`, `app.bin`, the manifest icon file, optional `README.md`,
  `device.json`, `plugin.js` (and `config.json` only if absent in the target);
  reject every other file before writing (including cache/backup/temp/own-app
  names). Keep an existing `config.json` and only write a packaged default
  when none exists; never overwrite `token.json` or any credential-like file.
- **Cancellation/idle:** no background work after leaving the app; temp files
  cleaned at start of each job and after failure; valid cache preserved on
  failure.

### 5.13 Errors, offline, rate limit and partial failures

| Situation | What the user sees | Action |
|---|---|---|
| Cold launch, no Wi-Fi/no saved network | Error card **Couldn't check for updates**; body **No Wi-Fi connection. Join a network in Settings, then try again.** | Retry |
| Cold launch, Wi-Fi connects but request fails/timeout | Same card, body **Check your connection and try again.** | Retry |
| GitHub rate limit (HTTP 403/429 rate-limit response) | **GitHub rate limit reached**; body **Try again later.** (response headers/reset time are not exposed by the ABI) | Retry |
| Unexpected/invalid response or no qualifying releases | **Couldn't check for updates**; body **GitHub returned an unexpected answer. Try again.** | Retry |
| Check cancelled with no cache (Back) | **Couldn't check for updates**; body **Check cancelled. Try again.** | Retry |
| Check fails but cache exists | Cached list stays; inline banner `Offline · Showing last check 2h ago` (network/no-Wi-Fi), `GitHub rate limit reached · Showing last check <age>` (403/429), `Couldn't check for updates · Showing last check <age>` (unexpected), or `Check cancelled · Showing last check <age>`; summary shows `Checking…` cleared | Refresh/Retry; Update via details attempts reconnect |
| Icon fetch fails | Generic outlined glyph (or prior cached icon) | none; not an error |
| Description missing/empty | Details shows `No description` | none; not an error |
| Any of the 3 roots unreadable and own plugin folder unusable | Card **Plugins folder not found**; lists `/.crosspoint/plugins`, `/plugins`, `/.plugins`; body **Check the SD card and that Plugins is enabled in Settings, then try again.** | Retry |
| Conventional roots unreadable/missing but own folder is usable | No error: own root is derived from own folder, self-update works, own root scanned for other plugins | — |
| Only Bento Apps installed, `bento-apps` release exists | Main list shows Bento Apps (pending update **New** / up to date) + Available plugins; self-update works | — |
| Only Bento Apps installed, `bento-apps` release does not exist yet | Empty card **No Bento plugins installed** + Available list from release discovery; no self row, no crash | Refresh |
| No other Bento releases in repo, but `bento-apps` release exists | Only the Bento Apps row is listed (pending update `New` / up to date); self-update works; no Available section | — |
| Roots/own folder readable, no Bento plugins installed | Empty card **No Bento plugins installed** + Available list from release discovery | Refresh |
| Not-installed plugin opened in details | Description + `Not installed` status + static Plugin Hub hint card; no action button | none (install deferred to #9) |
| Wi-Fi connect fails | Modal closes; return to main; single-plugin notice `Couldn't update Bento X. Old version kept.`; Update all notice `Couldn't connect to Wi-Fi. Nothing was updated.`; rows stay in Updates and nothing is counted failed | retry via details/Update all |
| Update download fails/cancelled | Modal closes; return to main; notice `Couldn't update Bento X. Old version kept.` or `Update cancelled.` Row stays in Updates | retry via details/Update all |
| Package verification fails | Notice `Couldn't verify Bento X package. Old version kept.` | row stays |
| Write fails (including card full) | Notice `Couldn't update Bento X. Old version kept.`; old files restored | row stays; free space |
| Update all partial failure | Failed plugin stays in Updates; others updated; notice `Updated 2 · 1 failed.` | retry failed plugin/Update all |
| Update committed but marker removal/cleanup failed | Notice `Couldn't finish updating Bento X. It will finish next launch.` (marker removal, counted as failed in Update all) or `Updated Bento X. Cleanup pending.` / `Bento Apps updated — reopen to use it. Cleanup pending.` / `Updated N plugins. Cleanup pending.` (cleanup delete); updated files stay committed | next launch finishes cleanup; never restores old files |
| Invalid/empty/partial commit marker after crash | Treated as uncommitted; restored on next launch; no success notice | recovery restores old files |
| Self-update failure | Notice `Couldn't update Bento Apps. Old version kept.`; running old version stays usable; row stays in Updates | retry later |
| Plugin folder has `.installing` | Skipped from list with quiet note if it matches a Bento app: `Incomplete install: Bento X — reinstall from Plugin Hub` (or recovered from backup on launch) | recovery |
| Bento Apps itself updated | List shows new installed version; notice `Bento Apps updated — reopen to use it.` | reopen later |

All error states are non-destructive: nothing is deleted, no plugin is
downgraded, cache is preserved, and no error blocks Back/exiting.

### 5.14 Security and trust

- Fixed official repository over HTTPS; ignore any asset URL that is not an
  HTTPS `github.com/kydorn/crosspoint-bento-plugins/releases/download/...`
  URL (API responses are the only source of asset links).
- No accounts, tokens, telemetry, uploads or third-party origins. Request
  headers only GitHub public API/raw/asset GETs; no user data sent.
- Downloaded packages are treated as untrusted input: path/traversal/size
  validation, required manifest+app.bin, manifest id/title/version must match
  the release; invalid packages never reach the plugin folder. Updates write
  only into the existing discovered plugin folder; Available plugins are not
  downloaded in MVP.
- Manifest descriptions shown on Plugin details are untrusted text rendered as
  plain wrapped text only (no Markdown/HTML, bounded length), never executed
  or interpreted.
- MVP trust boundary is GitHub's release channel + manifest validation; there
  is no separate signing key/checksum file in releases today. UI copy does not
  claim verified publishers; a status line/source is implicitly the fixed
  repo. Future improvement: signed checksums.

## 6. Information architecture, navigation and input

```
Bento Apps (root list, launched from Bento Home shortcut / Home → Plugins)
  Back (tap arrow / Back key) → exit to launcher/Plugins
  Refresh (plain header trailing icon, 56×56, tap-only / no focus stop) → Checking modal → re-check
  Update all (N) (primary, 56 px) → progress modal → list refresh + notice
      (installed/updatable plugins only; never Available)
  Pages (PageUp/PageDown or swipe up/down; readout shown/total plugins)
  Plugin row (whole card 96 px, tap / focus + Confirm) → Plugin details
      Plugin details (second level)
        Back (plain arrow, tap / Back key) → return to main list
        Refresh (plain trailing icon, tap-only; not a focus stop) → Checking modal
        Open (installed non-self; outlined beside Update or primary alone) → dsn_open_app
        Update (primary 56 px, only when update available) → progress modal
          → return to main list refreshed + notice
        up to date: primary Open button, no bottom status card
        not installed: Not installed + static Plugin Hub hint card, no action
        self: no Open
  Retry (error/empty-offline card, 56 px) → Checking modal → re-check
```

- **Touch:** all interactive targets ≥56 px tall (back 56 px header target,
  refresh 56×56, buttons 56 px, rows 96 px). Tap anywhere on a row opens Plugin
  details (Updates, Up to date, Available, and Bento Apps itself when listed);
  tap Update on details starts that plugin's update. No Install action exists
  in MVP. No accidental tap outside dismisses anything.
- **Keys:** on the main list Up/Down/Left/Right move focus across content
  stops (Update all, each logical plugin row; Retry on error) and flip pages
  at row boundaries keeping focus visible; Confirm opens the focused row's
  Plugin details (or activates Update all/Retry); PageUp/PageDown switch
  pages. Header Refresh and Back are touch-only and never focus stops. On
  Plugin details focus stops are Open and Update only (when present), with
  directional clamp and no Back/Refresh focus stop; initial focus is Update
  when update-available, else Open when installed non-self, else none
  (not-installed or self up-to-date has no focus stop); Confirm activates the
  focused control; Back key returns to the main list (root Back exits).
  PageUp/PageDown or swipes scroll a long description and switch root pages.
  Focus is always visible when it exists: solid black for the focused row /
  primary button; no grey. Header Refresh is always a plain shared black
  glyph on the white header (no focus background/tile/ring) and is tap-only.
  Touch does not require focus.
- **Accessibility/inspect descriptions:** rows expose title, installed/latest
  version, state, `arrow="vector"|"none"` and `opens="Plugin details"` (e.g.
  logical `Bento Library, 0.5.10 -> 0.6.0`; Installed pill text `New` is
  drawn; Details status remains `Update available`); details exposes bar
  title `Plugin details`
  pushed=yes, back button (unfocused), plain trailing Refresh icon button
  (`style=icon focused=no`),
  description/status/notice text, `Open Bento Library` and `Update Bento
  Library` buttons when actionable, root pagination readout text; not-installed
  has no action button role; shared progress modal descriptions stay.
- **Tabs/settings:** none. One main list, two sections (Installed/Available),
  one pushed Plugin details screen, plus transient states; no settings screen,
  no search, no filter (≤ dozens of Bento plugins, currently 5).
- **States covered:** cold skeleton, checking (skeleton or cached list),
  updates available, all up to date, available/new plugins (discovery), only
  Bento Apps installed (with/without its release), update all modal, single
  update modal, success/partial failure notice, offline/error with and without
  cache, no plugins installed, plugins folder not found, incomplete-install
  note, Plugin details (update available / up to date / not installed with
  description + Plugin Hub hint, missing description fallback). Release notes
  are not shown; no install action (deferred to #9).

## 7. Caching and skeleton strategy (product terms)

**What is cached (in Bento Apps' own plugin app folder):**
- Last successful check snapshot: schema/version tag, last-checked timestamp,
  per-plugin app name, title, **description**, latest version, release tag,
  asset name/URL/size, icon name, metadata/icon validity per app/version
  (no HTTP validator/ETag: response headers are not exposed by the ABI;
  checks are always full GETs gated by 10-minute freshness). Small (a few
  KB), checksummed/protected; invalid/older schema ignored silently.
- Icon cache: 56×56 1-bit BMP per app/version/icon name (~510 B BMP, ~392 B
  decoded buffer each).
- Update temp/backup: downloaded zip + backup of replaced package files
  (removed on success/failure; recovered on next launch if a crash left them).

**When refreshed:**
- On launch: own folder + local scan always; cached list painted immediately.
  Network check runs if no cache, cache older than 10 minutes, or manual
  refresh.
- On successful check: snapshot + metadata (including descriptions) + missing/
  changed icons replaced; failed check never overwrites cache.
- Descriptions are cached per app/version with the existing metadata; no extra
  API request. Installed manifests are read locally for their description if
  the release manifest description is absent. A failed raw metadata/icon
  fetch is recorded as an invalid/missing cache entry and retried on the next
  successful check (never permanently skipped by a newer latest version).
- Icons are fetched only when missing or the latest version/icon name changed.
- Cache is never invalidated by plugin updates; updated installed versions are
  re-read from disk after the job.

**What the user sees while loading:**
- **No cache / first launch:** realistic static skeleton on the first frame —
  real status strip + header (`Bento Apps`, back arrow, refresh icon),
  summary bar placeholders, outlined Update all button with centered bar,
  caption placeholder + hairline, five outlined row-card placeholders (56 px
  icon outline, title/subtitle bars, chevron placeholder). Same dimensions/
  gaps as the loaded screen so replacing it causes no jump. No grey shimmer.
- **Warm cache:** no skeleton; cached rows and counts appear immediately,
  summary shows quiet `Checking…`/`Checked just now`; rows update in place
  when the check returns.
- **Check failure:** cached list remains + inline banner (never a blank screen
  after a cache existed).
- **Updates:** the list or details stays visible under the scrim while the
  shared modal shows progress for the current plugin; on completion the modal
  closes and rows/notices update in place (single update returns to main).
- **Plugin details:** opens immediately from installed/cached data; no
  skeleton and no network wait. Missing description shows `No description`.
- Icons without a cache yet show the generic glyph in the icon slot until the
  cached/fetched icon arrives; no layout shift.

## 8. Acceptance criteria / QA checklist

Product acceptance:
1. Launch with no cache paints the skeleton on the first frame (real chrome,
   no blank white/black screen, no layout shift when list replaces it).
2. Launch with cache paints the cached list immediately; within 10 minutes no
   network request is made; manual refresh always checks. With no cache or a
   stale cache, exactly one GitHub releases request is made per check (only
   missing/changed icons/metadata fetched separately).
3. Installed Bento plugins are found in any of `/.crosspoint/plugins`,
   `/plugins`, `/.plugins` in priority order; duplicates resolve to the earlier
   root; `.installing` folders are quarantined; non-Bento plugins are ignored.
4. **Self-update and own-location:** Bento Apps resolves its own folder via
   `dsn_fs_app_dir`; self-update works when only Bento Apps is installed and
   no other plugin/root is discoverable; own root is still scanned for other
   plugins; when `bento-apps` has no release it is not listed and nothing
   crashes; when only a `bento-apps` release exists, the self row and update
   work; Update all queues Bento Apps last; self-update writes without
   self-quarantine marker, backs up/restores uncommitted failures (a committed
   self-update is never restored and only cleanup is retried), and shows the
   reopen notice on success.
5. Root is tabbed **Installed | Updates | Available** (default Installed;
   shared segmented pills, touch/Left-Right/horizontal swipe, page/focus reset
   on switch, tabs hidden errors/details, details Back restores origin
   tab/page/focus). Installed shows all installed rows with plain up-to-date
   version subtitles (`0.6.0`) or the full `<old> -> <new>` transition drawn
   with the vector arrow glyph + short outlined non-interactive **New** pill
   for updates (no summary/Update all/all-good card/captions); Updates shows
   only pending updates with summary + `Update all (N)` (stays on Updates, updates only installed/updatable plugins, never
   Available) or outlined `You are up to date`/`Nothing to update` card +
   focused solid-black primary Refresh (sole content focus; runs same manual
   Check modal); Available shows not-installed plugins with `Latest X`
   subtitles and no Install action, or outlined `No new Bento plugins` empty
   card. Rows show real icons, title, short subtitle and chevron; whole row
   opens Plugin details; no per-plugin Update/Install button. No downgrade is
   ever offered; missing/invalid installed version is offered the update.
   Each tab paginates complete rows without partial rows with a per-tab fixed
   bottom-right `shown/total plugins` readout (e.g. `5/5`, `3/3`, `2/2`,
   `1/1`, `5/8`, `8/8`, `4/8`, always plural; hidden on empty tabs/errors/
   details), page keys/swipes, and focus crossing pages visibly.
6. **Plugin details:** shows plain shared Back + plain touch-only trailing Refresh (no focus background), real icon,
   title, plain-text manifest description (latest release description
   preferred, installed description fallback, `No description` when both
   missing), installed/latest versions and status with a clear gap below the
   version line (update transitions drawn with the vector arrow glyph;
   logical inspect keeps `Installed 0.5.10 -> Latest 0.6.0`) and a vertically
   centered tick (Update available / Up to date / Not installed). Update-available shows stacked Open (outlined) and
   primary Update; up-to-date shows one primary Open button and no bottom
   status card; not installed shows `Not installed` + static `Use Home >
   Plugins > Plugin Hub.` hint card and no Open/Update/Install action; self
   has no Open. Open calls `dsn_open_app(<dir>/app.bin)` and failure shows
   `Couldn't open Bento X.`. Refresh/Retry opens the shared indeterminate
   `Checking` modal (Connecting to Wi-Fi only if connecting, then Checking
   GitHub), keeps details on success/failure with cached failure banner, and
   ignores Back while the check blocks. Keyboard focus stops are Open/Update
   only when present (header Refresh is touch-only) with directional clamp;
   initial focus Update else Open else none. Long
   descriptions wrap/scroll without clipping; Back returns to the main list;
   release notes are not shown.
7. **Update-only scope / deferral:** no Install button, install progress modal,
   installed-success install notice, or “firmware can’t create folders” UX
   exists; Available plugins are discovery-only (icon, version, description,
   hint); the PRD’s deferral sections cite upstream PR #4976 and tracking issue
   #9; updates/self-update work on current stock firmware.
8. Update all runs every update row in order (Bento Apps last); single-plugin
   Update starts from details and returns to the refreshed main list with a
   notice; modal uses shared `ProgressModal` with `Updating` / `Updating ·
   Plugin i of N`, plugin title, stages Downloading → Checking package →
   Writing files, monotonic stage-based percent; no cancel button inside
   modal; Back during download cancels safely.
9. Completion updates rows and shows the notice; no reboot needed; Update all
   continues after a per-plugin failure and reports `Updated M · K failed.`
10. Failed download/verification/write leaves the old plugin files intact and
    its local files/config untouched; write-failure/rollback path restores
    (generic notice; no card-full distinction); power loss mid-write leaves
    `.installing` marker/backup and next launch recovers/reports;
    package validation rejects traversal/extra/oversized/wrong-id/version
    packages before writing; self-update failure keeps old version usable.
11. Offline/error states: no Wi-Fi, request failure, GitHub rate limit, bad
    response each show the specified title/body + Retry; with cached data the
    list survives with the offline/last-check banner. No plugins installed,
    only-Bento-Apps with/without release, and no readable plugin root (including
    unusable own folder) show their specified states.
12. Visual/input: shared status strip + header used on all screens (details
    header `Plugin details` with plain shared back arrow and plain shared black
    trailing Refresh glyph; main header `Bento Apps` with the same plain
    trailing Refresh); header Refresh has a 56×56 tap target and is touch-only
    on root/details (no focus stop, no black focus background/tile/ring,
    inspect `focused="no"`), matching Bento Firmware; 480×800 fits with no
    clipping or partial rows (paginated root, skeleton placeholder aligned to
    readout); all controls ≥56 px; touch, page keys/swipes, focus crossing
    pages, and Up/Down/Confirm/Back work (Back from details returns to main,
    plain arrow; root Back exits); focused row/primary use solid black + white;
    no grey/dither fills except shared modal scrim; icons fallback to glyph
    when missing/corrupt; static copy never ellipsizes, our Bento plugin names
    never ellipsize, only genuinely long dynamic/third-party titles or
    descriptions may wrap/ellipsize per the no-ellipsis policy.
13. No release notes/changelog screen; Plugin Hub appears only as static hint
    text on Not installed/empty states (no Plugin Hub API/redirect); no
    settings/tabs/search; no beta/custom repo/token.
14. Unit tests cover release/tag/asset parsing, version compare, root/legacy
    alias matching including self own-location fallback, cache load/save/
    corrupt fallback including descriptions, manifest validation and icon
    cache naming; screen walks cover every state/mock key/touch/error path with
    goldens inspected before update.
15. Checks: `dsn check` 0 problems/warnings, `dsn test`, unit tests, fmt/clippy;
    README/CHANGELOG updated when implementation starts.

## 9. Measurable success criteria

- Warm launch: cached list visible in the first frame; no network-driven blank
  state.
- Cold launch: skeleton visible in the first frame; loaded list aligns to the
  skeleton geometry (caption/rows/actions at same positions).
- Network efficiency: one API releases request per check; repeat launch within
  10 min = zero GitHub API requests; unchanged icon/version/description = zero
  raw fetches; failed check = zero cache loss; opening Plugin details = zero
  network requests.
- Correctness: 100% of installed Bento plugins with a newer stable release
  (including Bento Apps itself when it has a release) appear in Updates; 0
  downgrades offered; 0 non-Bento plugins listed; self-update works with only
  Bento Apps installed / own location only; newly published Bento plugins with
  ≥1 qualifying release appear under Available with icon/title/description;
  descriptions match manifest `description` with `No description` fallback;
  0 install actions/CTAs in MVP.
- Update safety: simulated download/verify/write/rollback failures leave all
  pre-existing plugin files byte-for-byte intact; no writes outside the target
  existing folder (except own app folder cache/backup); user config files
  preserved; self-update failure leaves old Bento Apps usable.
- UX: every interactive target ≥56 px; 0 grey/dither selection fills; 0
  clipped text/overlap at 480×800 with 5 plugins; Update all of 5 zips completes
  in one modal flow without input lockout beyond blocking stages; details
  navigation touch/keyboard round-trip works.

## 10. Assumptions and open questions with recommended defaults

| # | Question | Recommended default (used in this PRD) |
|---|---|---|
| A1 | Brand-new installs? | **Deferred to post-MVP follow-up issue [#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9)**, after upstream CrossPoint PR [#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976) (authored by Katie, expected to merge) adds destination-parent creation to `dsn_fetch_to_sd`. MVP is update-only: Available is discovery + description + non-interactive Plugin Hub hint card; no Install action; current stock firmware supports updates/self-update. |
| A2 | Details screen / release notes? | **Yes to a second-level Plugin details screen showing manifest `description` only** for installed, update-available, up-to-date and not-installed states; installed non-self gets Open (`dsn_open_app`) and update-available gets Update; not-installed shows Not installed + static Plugin Hub hint card and no action; self has no Open. Release notes/changelog remain out of scope. No extra API request; description cached with existing metadata. |
| A3 | Auto-check frequency and cache age | Check on launch when cache is older than 10 minutes; manual refresh always checks; cached list painted instantly. No background/periodic checks. |
| A4 | Where do cache/backup live? | Bento Apps' own plugin app folder (flat files, like other Bento apps); never inside other plugin folders except the temporary `.installing` marker and the package files being replaced during an update. |
| A5 | Confirmation dialog before Update all? | **No extra confirmation.** Button is explicit, updates are non-destructive: uncommitted failures restore old files, while committed updates are never rolled back and only finish cleanup. |
| A6 | Legacy pre-rename folders/ids | Match and update in place (preserve folder/root); map `library`, `firmware`, `reading-stats`, `webnovel-reloaded` aliases. If a future release changes folder naming, keep updating the existing folder. |
| A7 | Update all order and failures | Top-to-bottom list order; self-update last; continue on per-plugin failure; report counts; never Available plugins. |
| A8 | Back/cancel behaviour | Back during Download cancels queue safely; ignored during Verify/Write; no modal buttons. Back on details returns to the main list. |
| A9 | GitHub token/rate limit | No token stored. Unauthenticated API (60/hour/IP) is enough for one check per launch/refresh; show friendly rate-limit error + cached fallback. |
| A10 | Release signing | No signature verification in MVP; HTTPS + fixed repo + manifest/version/id validation. Add signed checksums as a follow-up. |
| A11 | Self-update and own location | Self is a first-class Bento plugin once `bento-apps` has a release; target = own folder from `dsn_fs_app_dir` (verified), fallback own folder/id lookup then no-location error. Update last; no self-quarantine marker; backup/restore only for uncommitted failure (committed self-update never restored; cleanup retried next launch); reopen notice; no relaunch. Works with no other plugin installed and with only `bento-apps` releases. |
| A12 | Icons and descriptions source/failure | Use installed local icon/description immediately (56×56 BMP cache; bounded conversion stage on cache miss); fetch latest icon/description from repo raw manifest/release metadata, cache 56×56 BMP + description per app/version with validity flags; failed fetch retries next check; fallback generic glyph and `No description` within the cycle. |
| A13 | Plugin enabled switch (`Settings → Connectivity → Plugins`) off | Still scan roots for Bento plugins; discovery is local, root listing works regardless of runtime gate. If CrossPoint hides plugins, user can still update files; show no special state. (Optional note: Bento Apps itself can only launch when plugins are enabled.) |
| A14 | Should Plugin Hub coexist/also update? | Yes — no conflict; Bento Apps preserves existing folder/root and local config files, skips `.installing` folders; either tool's update is seen by the other on next check. Plugin Hub is only referenced as a static hint line on Not installed/empty states; no integration. |
| A15 | What does `dsn_fs_app_dir` return in unusual hosts/emulators? | Verified on CrossPoint firmware it returns the running plugin folder (e.g. `/plugins/bento-apps`); assumption elsewhere: absolute folder path whose parent is the plugin root; if unavailable/empty, fall back to matching `bento-apps` folder/id in the conventional roots; if still unavailable and no roots readable, show no-location error and do not offer self-update. |
| A16 | Follow-up tracking for deferred installs | Track in kydorn/crosspoint-bento-plugins issue #9 after CrossPoint PR #4976 merges; no install design/implementation in MVP; revisit product brief then. |

No blocking open question for MVP: update-only scope is approved by user
decision; brand-new installs are deferred and tracked in issue #9 / PR #4976.

## 11. Out of scope / future

- **Brand-new plugin installs from Bento Apps** — deferred follow-up tracked
  in [issue #9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9)
  once CrossPoint PR
  [#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)
  merges (would add Install action/flow, root selection, install cleanup).
- Release notes/changelog screen, beta channel, custom repository, signed
  releases, scheduled background checks, automatic reboot.
- Uninstall/enable/disable/reorder, updating firmware or non-Bento plugins.
- Installing Bento plugins from web/phone surfaces (that remains Plugin Hub's
  domain; only the static hint line is shown on Not installed/empty states).

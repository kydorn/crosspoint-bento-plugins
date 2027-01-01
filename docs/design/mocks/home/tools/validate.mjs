// Design manifest loading and in-browser screen validation.
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { pathToFileUrl, SCREEN_W, SCREEN_H } from "./browser.mjs";

const ID_RE = /^[a-z0-9][a-z0-9-]*$/;
const require = createRequire(import.meta.url);
const SHARED_FIXTURES = require("../mocker/fixtures.js");

export function validateFixtures(fixtures) {
  const problems = [];
  if (!fixtures || typeof fixtures !== "object") return ["mocker/fixtures.js did not export an object"];
  if (fixtures.library !== undefined) {
    problems.push("fixtures.library was removed: there is no system-vs-plugin library mode or source labels");
  }
  const entries = fixtures.entries;
  if (!Array.isArray(entries) || entries.length === 0) {
    problems.push("fixtures.entries must be a non-empty unified list of native + plugin entry points");
    return problems;
  }
  const ids = new Set();
  const icons = new Set();
  const labels = new Set();
  entries.forEach((e, i) => {
    if (!e || typeof e !== "object") {
      problems.push("fixtures.entries[" + i + "] must be an object");
      return;
    }
    ["id", "label", "icon"].forEach((k) => {
      if (typeof e[k] !== "string" || !e[k].trim()) {
        problems.push("fixtures.entries[" + i + "]." + k + " must be a non-empty string");
      }
    });
    if (typeof e.id === "string") {
      if (ids.has(e.id)) problems.push("fixtures.entries has duplicate id '" + e.id + "'");
      ids.add(e.id);
    }
    if (typeof e.icon === "string" && e.icon.trim()) {
      if (icons.has(e.icon)) {
        problems.push("fixtures.entries must use a distinct icon per entry (duplicate icon '" + e.icon + "')");
      }
      icons.add(e.icon);
    }
    if (typeof e.label === "string") labels.add(e.label);
    if (e.hint !== undefined && typeof e.hint !== "string") {
      problems.push("fixtures.entries[" + i + "].hint must be a string when present");
    }
    if (e.fixed !== undefined && typeof e.fixed !== "boolean") {
      problems.push("fixtures.entries[" + i + "].fixed must be a boolean when present");
    }
    if (e.kind !== undefined) {
      problems.push("fixtures.entries[" + i + "] should not expose kind; entry points are agnostic");
    }
  });
  ["Library", "Reading Stats", "Sketchpad", "Sudoku", "Settings", "File Transfer", "File Explorer", "Plugins"].forEach((label) => {
    if (!labels.has(label)) problems.push("fixtures.entries is missing entry '" + label + "'");
  });
  const library = entries.find((e) => e && e.id === "library");
  if (!library) problems.push("fixtures.entries must include the Library entry ('library')");
  // Native core destinations are mandatory; plugin examples stay optional.
  const fixedIds = new Set(entries.filter((e) => e && e.fixed === true).map((e) => e.id));
  ["settings", "file-transfer", "file-explorer", "plugins"].forEach((id) => {
    if (!fixedIds.has(id)) problems.push("fixtures.entries must mark core destination '" + id + "' fixed: true");
  });
  ["library", "reading-stats", "sketchpad", "sudoku"].forEach((id) => {
    const e = entries.find((x) => x && x.id === id);
    if (e && e.fixed === true) problems.push("optional entry '" + id + "' must remain optional (fixed false or omitted)");
  });

  const modules = fixtures.modules;
  if (!Array.isArray(modules) || modules.length === 0) {
    problems.push("fixtures.modules must be a non-empty home module list");
  } else {
    const moduleIds = new Set();
    modules.forEach((m, i) => {
      if (!m || typeof m !== "object") {
        problems.push("fixtures.modules[" + i + "] must be an object");
        return;
      }
      ["id", "label"].forEach((k) => {
        if (typeof m[k] !== "string" || !m[k].trim()) {
          problems.push("fixtures.modules[" + i + "]." + k + " must be a non-empty string");
        }
      });
      if (typeof m.id === "string") {
        if (moduleIds.has(m.id)) problems.push("fixtures.modules has duplicate id '" + m.id + "'");
        moduleIds.add(m.id);
      }
      if (m.hint !== undefined && typeof m.hint !== "string") {
        problems.push("fixtures.modules[" + i + "].hint must be a string when present");
      }
      if (m.fixed !== undefined && typeof m.fixed !== "boolean") {
        problems.push("fixtures.modules[" + i + "].fixed must be a boolean when present");
      }
    });
    ["book", "stats-strip", "library", "entries"].forEach((id) => {
      if (!moduleIds.has(id)) problems.push("fixtures.modules is missing module '" + id + "'");
    });
    const entriesMod = modules.find((m) => m && m.id === "entries");
    if (entriesMod && entriesMod.fixed !== true) {
      problems.push("fixtures.modules must mark 'entries' fixed: true so mandatory entry points stay reachable");
    }
  }
  return problems;
}

export const fixtureProblems = validateFixtures(SHARED_FIXTURES);

export function loadDesign(designDir) {
  const dir = fs.realpathSync(path.resolve(designDir));
  const errors = [];
  const manifestPath = path.join(dir, "design.json");
  const indexPath = path.join(dir, "index.html");

  if (!fs.existsSync(manifestPath)) {
    throw new Error("Missing design.json in " + dir);
  }
  if (!fs.existsSync(indexPath)) {
    errors.push("Missing index.html in " + dir);
  }

  let raw;
  try {
    raw = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  } catch (err) {
    throw new Error("design.json is not valid JSON: " + err.message);
  }

  const folder = path.basename(dir);
  if (typeof raw.id !== "string" || !ID_RE.test(raw.id)) {
    errors.push("design.json: id must be a lowercase slug (a-z, 0-9, -)");
  } else if (raw.id !== folder) {
    errors.push("design.json: id '" + raw.id + "' must match the folder name '" + folder + "'");
  }
  if (typeof raw.title !== "string" || !raw.title.trim()) {
    errors.push("design.json: title must be a non-empty string");
  }
  if (raw.author !== undefined && typeof raw.author !== "string") {
    errors.push("design.json: author must be a string when present");
  }
  if (raw.notes !== undefined && typeof raw.notes !== "string") {
    errors.push("design.json: notes must be a string when present");
  }
  if (!Array.isArray(raw.screens) || raw.screens.length === 0) {
    errors.push("design.json: screens must be a non-empty array");
  } else {
    const seen = new Set();
    raw.screens.forEach((s, i) => {
      if (!s || typeof s !== "object") {
        errors.push("design.json: screens[" + i + "] must be an object");
        return;
      }
      if (typeof s.id !== "string" || !ID_RE.test(s.id)) {
        errors.push("design.json: screens[" + i + "].id must be a lowercase slug");
      } else if (seen.has(s.id)) {
        errors.push("design.json: duplicate screen id '" + s.id + "'");
      } else {
        seen.add(s.id);
      }
      if (typeof s.label !== "string" || !s.label.trim()) {
        errors.push("design.json: screens[" + i + "].label must be a non-empty string");
      }
      if (s.description !== undefined && typeof s.description !== "string") {
        errors.push("design.json: screens[" + i + "].description must be a string when present");
      }
    });
  }

  if (errors.length) {
    throw new Error("Invalid design in " + dir + ":\n  - " + errors.join("\n  - "));
  }

  return {
    dir,
    id: raw.id,
    title: raw.title.trim(),
    author: typeof raw.author === "string" ? raw.author.trim() : "",
    notes: typeof raw.notes === "string" ? raw.notes.trim() : "",
    screens: raw.screens.map((s) => ({
      id: s.id,
      label: s.label.trim(),
      description: typeof s.description === "string" ? s.description.trim() : ""
    })),
    indexPath
  };
}

export function screenUrl(design, screenId, capture = true) {
  const base = pathToFileUrl(design.indexPath);
  const params = new URLSearchParams();
  if (capture) params.set("capture", "1");
  params.set("screen", screenId);
  return base + "?" + params.toString();
}

export const VALIDATE_EXPR = `(function () {
  if (!window.HomeMocker || !window.HomeMocker.ready) {
    return { fatal: "HomeMocker did not initialise on the page" };
  }
  function desc(el) {
    var out = el.tagName.toLowerCase();
    if (el.id) out += "#" + el.id;
    if (el.className && typeof el.className === "string") {
      var cls = el.className.trim().split(/\\s+/).slice(0, 3).join(".");
      if (cls) out += "." + cls;
    }
    var a = el.getAttribute("data-action");
    var g = el.getAttribute("data-goto");
    var s = el.getAttribute("data-screen");
    if (a) out += "[data-action=" + a + "]";
    if (g) out += "[data-goto=" + g + "]";
    if (s) out += "[data-screen=" + s + "]";
    var text = (el.textContent || "").replace(/\\s+/g, " ").trim().slice(0, 28);
    if (text) out += " '" + text + "'";
    return out;
  }
  function round(n) { return Math.round(n * 10) / 10; }
  var root = document.getElementById("screen-root");
  if (!root) return { fatal: "missing #screen-root device screen container" };
  var active = root.querySelector(".screen.is-active");
  if (!active) return { fatal: "no active .screen.is-active section" };
  var rootRect = root.getBoundingClientRect();
  var activeRect = active.getBoundingClientRect();
  var issues = [];

  if (Math.abs(activeRect.width - ${SCREEN_W}) > 1 || Math.abs(activeRect.height - ${SCREEN_H}) > 1) {
    issues.push("active screen is " + round(activeRect.width) + "x" + round(activeRect.height) + ", expected ${SCREEN_W}x${SCREEN_H}");
  }
  if (Math.abs(activeRect.left) > 1.5 || Math.abs(activeRect.top) > 1.5) {
    issues.push("active screen is offset to (" + round(activeRect.left) + "," + round(activeRect.top) + "), expected (0,0) in capture mode");
  }
  if (Math.abs(rootRect.width - ${SCREEN_W}) > 1 || Math.abs(rootRect.height - ${SCREEN_H}) > 1) {
    issues.push("#screen-root is " + round(rootRect.width) + "x" + round(rootRect.height) + ", expected ${SCREEN_W}x${SCREEN_H}");
  }
  if (root.scrollWidth > ${SCREEN_W} + 1 || root.scrollHeight > ${SCREEN_H} + 1) {
    issues.push("#screen-root content overflows to " + root.scrollWidth + "x" + root.scrollHeight);
  }
  if (active.scrollWidth > ${SCREEN_W} + 1 || active.scrollHeight > ${SCREEN_H} + 1) {
    issues.push("active screen content overflows to " + active.scrollWidth + "x" + active.scrollHeight + " (limit ${SCREEN_W}x${SCREEN_H})");
  }
  var doc = document.documentElement;
  if (document.body.scrollWidth > ${SCREEN_W} + 1 || doc.scrollWidth > ${SCREEN_W} + 1) {
    issues.push("document horizontal overflow: " + Math.max(document.body.scrollWidth, doc.scrollWidth) + "px wide (limit ${SCREEN_W})");
  }
  if (doc.scrollHeight > ${SCREEN_H} + 1) {
    issues.push("document vertical overflow: " + doc.scrollHeight + "px tall (limit ${SCREEN_H})");
  }
  if (window.innerWidth !== ${SCREEN_W} || window.innerHeight !== ${SCREEN_H}) {
    issues.push("capture viewport is " + window.innerWidth + "x" + window.innerHeight + ", expected ${SCREEN_W}x${SCREEN_H}");
  }

  // Any visible element sticking outside the 480x800 frame.
  var overflows = [];
  var all = root.querySelectorAll("*");
  for (var i = 0; i < all.length; i++) {
    var el = all[i];
    if (el.closest("[hidden]") || el.closest("[data-allow-overflow]")) continue;
    var cs = getComputedStyle(el);
    if (cs.display === "none" || cs.visibility === "hidden" || parseFloat(cs.opacity) === 0) continue;
    var r = el.getBoundingClientRect();
    if (r.width < 0.5 || r.height < 0.5) continue;
    if (r.left < activeRect.left - 1.5 || r.top < activeRect.top - 1.5 ||
        r.right > activeRect.right + 1.5 || r.bottom > activeRect.bottom + 1.5) {
      overflows.push(desc(el) + " rect(" + round(r.left) + "," + round(r.top) + " " + round(r.width) + "x" + round(r.height) + ")");
      if (overflows.length >= 12) break;
    }
  }

  // Interactive controls must stay realistic for touch (>= 56px tall).
  var small = [];
  var interactive = root.querySelectorAll('button, a[href], [role="button"], [data-action], [data-goto], input, select, textarea');
  for (var j = 0; j < interactive.length; j++) {
    var ctl = interactive[j];
    if (ctl.closest("[hidden]")) continue;
    var cs2 = getComputedStyle(ctl);
    if (cs2.display === "none" || cs2.visibility === "hidden") continue;
    var rr = ctl.getBoundingClientRect();
    if (rr.width < 1 || rr.height < 1) continue;
    if (rr.height < 55.5) {
      small.push(desc(ctl) + " is " + round(rr.height) + "px tall (min 56px)");
      if (small.length >= 12) break;
    }
  }

  // Contract: no system-vs-plugin library mode leftovers; entries must match fixtures.
  var fixturesNow = window.HOME_FIXTURES || {};
  var entriesNow = Array.isArray(fixturesNow.entries) ? fixturesNow.entries : [];
  var entryIds = {};
  entriesNow.forEach(function (e) { if (e && e.id) entryIds[e.id] = true; });
  var leftoverModes = [];
  [
    ["data-action=set-library", '[data-action="set-library"]'],
    ["data-library", "[data-library]"],
    ["data-library-mode-btn", "[data-library-mode-btn]"],
    ["data-library-system", "[data-library-system]"],
    ["data-library-plugins", "[data-library-plugins]"],
    ["data-library-label", "[data-library-label]"]
  ].forEach(function (pair) {
    if (root.querySelector(pair[1])) leftoverModes.push(pair[0]);
  });
  var rootText = (root.textContent || "").replace(/\\s+/g, " ");
  if (/system library/i.test(rootText)) leftoverModes.push('text "System library"');
  if (/our plugin library/i.test(rootText)) leftoverModes.push('text "Our plugin library"');
  if (/library source/i.test(rootText)) leftoverModes.push('text "Library source"');
  var unknownEntries = [];
  root.querySelectorAll("[data-entry-item], [data-entry-toggle]").forEach(function (el) {
    var id = el.getAttribute("data-entry-item") || el.getAttribute("data-entry-toggle");
    if (id && !entryIds[id] && unknownEntries.indexOf(id) === -1) unknownEntries.push(id);
  });
  var missingEntryIcons = [];
  if (typeof window.HomeMocker.icon === "function") {
    entriesNow.forEach(function (e) {
      if (e && e.icon && !window.HomeMocker.icon(e.icon)) missingEntryIcons.push(e.id + ":" + e.icon);
    });
  }
  var fixedNow = {};
  entriesNow.forEach(function (e) { if (e && e.id && e.fixed === true) fixedNow[e.id] = true; });
  var fixedPresetOff = [];
  var unknownPresetEntries = [];
  root.querySelectorAll("[data-entries-off], [data-entries-on]").forEach(function (el) {
    ["data-entries-off", "data-entries-on"].forEach(function (attr) {
      var raw = el.getAttribute(attr);
      if (!raw) return;
      raw.split(",").forEach(function (id) {
        id = id.trim();
        if (!id) return;
        if (!entryIds[id] && unknownPresetEntries.indexOf(id) === -1) unknownPresetEntries.push(id);
        if (attr === "data-entries-off" && fixedNow[id] && fixedPresetOff.indexOf(id) === -1) fixedPresetOff.push(id);
      });
    });
  });
  var fixedToggleControls = [];
  root.querySelectorAll("[data-entry-toggle], [data-action=toggle-entry]").forEach(function (el) {
    var id = el.getAttribute("data-entry-toggle") || el.getAttribute("data-entry");
    if (id && fixedNow[id] && fixedToggleControls.indexOf(id) === -1) fixedToggleControls.push(id);
  });
  var stateNow = window.HomeMocker.state ? window.HomeMocker.state() : {};
  var fixedHidden = Object.keys(fixedNow).filter(function (id) {
    return stateNow.entries && stateNow.entries[id] === false;
  });

  var modulesNow = Array.isArray(fixturesNow.modules) ? fixturesNow.modules : [];
  var moduleIds = {};
  var fixedNowModules = {};
  modulesNow.forEach(function (m) {
    if (m && m.id) {
      moduleIds[m.id] = true;
      if (m.fixed === true) fixedNowModules[m.id] = true;
    }
  });
  var fixedModulePresetOff = [];
  var unknownPresetModules = [];
  root.querySelectorAll("[data-modules-off], [data-modules-on]").forEach(function (el) {
    ["data-modules-off", "data-modules-on"].forEach(function (attr) {
      var raw = el.getAttribute(attr);
      if (!raw) return;
      raw.split(",").forEach(function (id) {
        id = id.trim();
        if (!id) return;
        if (!moduleIds[id] && unknownPresetModules.indexOf(id) === -1) unknownPresetModules.push(id);
        if (attr === "data-modules-off" && fixedNowModules[id] && fixedModulePresetOff.indexOf(id) === -1) fixedModulePresetOff.push(id);
      });
    });
  });
  var fixedModuleToggleControls = [];
  root.querySelectorAll("[data-module-toggle], [data-action=toggle-module]").forEach(function (el) {
    var id = el.getAttribute("data-module-toggle") || el.getAttribute("data-module");
    if (id && fixedNowModules[id] && fixedModuleToggleControls.indexOf(id) === -1) fixedModuleToggleControls.push(id);
  });
  var fixedModulesHidden = Object.keys(fixedNowModules).filter(function (id) {
    return stateNow.modules && stateNow.modules[id] === false;
  });

  return {
    fatal: null,
    screens: window.HomeMocker.screens(),
    state: stateNow,
    activeSection: active.getAttribute("data-screen"),
    issues: issues,
    overflows: overflows,
    smallTargets: small,
    hasEntriesFixture: entriesNow.length > 0,
    hasModulesFixture: modulesNow.length > 0,
    leftoverModes: leftoverModes,
    unknownEntries: unknownEntries,
    missingEntryIcons: missingEntryIcons,
    fixedPresetOff: fixedPresetOff,
    unknownPresetEntries: unknownPresetEntries,
    fixedToggleControls: fixedToggleControls,
    fixedHidden: fixedHidden,
    fixedModulePresetOff: fixedModulePresetOff,
    unknownPresetModules: unknownPresetModules,
    fixedModuleToggleControls: fixedModuleToggleControls,
    fixedModulesHidden: fixedModulesHidden
  };
})()`;

export function collectScreenProblems(screen, result, consoleErrors) {
  const problems = [];
  consoleErrors.forEach((e) => problems.push("console/network error: " + e));
  if (!result) {
    problems.push("empty validation result");
    return problems;
  }
  if (result.fatal) {
    problems.push(result.fatal);
    return problems;
  }
  if (result.state.screen !== screen.id) {
    problems.push("active screen state is '" + result.state.screen + "', expected '" + screen.id + "'");
  }
  (result.issues || []).forEach((i) => problems.push(i));
  (result.overflows || []).forEach((o) => problems.push("element overflows 480x800 frame: " + o));
  (result.smallTargets || []).forEach((s) => problems.push("touch target too small: " + s));
  if (result.hasEntriesFixture === false) {
    problems.push("page did not load shared fixtures with unified entries (mocker/fixtures.js)");
  }
  if (result.hasModulesFixture === false) {
    problems.push("page did not load shared fixtures with home modules (mocker/fixtures.js)");
  }
  (result.leftoverModes || []).forEach((m) => problems.push("removed library-source mode leftover: " + m));
  (result.unknownEntries || []).forEach((id) => problems.push("unknown entry id '" + id + "' (not in fixtures.entries)"));
  (result.missingEntryIcons || []).forEach((x) => problems.push("fixtures.entries icon not available in mocker.js: " + x));
  (result.fixedPresetOff || []).forEach((id) => problems.push("data-entries-off references fixed entry '" + id + "' (fixed entries are always shown)"));
  (result.unknownPresetEntries || []).forEach((id) => problems.push("entries preset references unknown entry id '" + id + "'"));
  (result.fixedToggleControls || []).forEach((id) => problems.push("fixed entry '" + id + "' must be static/reorder-only, not a hide/show toggle"));
  (result.fixedHidden || []).forEach((id) => problems.push("fixed entry '" + id + "' is hidden in state (must stay true)"));
  (result.fixedModulePresetOff || []).forEach((id) => problems.push("data-modules-off references fixed module '" + id + "' (fixed modules are always shown)"));
  (result.unknownPresetModules || []).forEach((id) => problems.push("modules preset references unknown module id '" + id + "'"));
  (result.fixedModuleToggleControls || []).forEach((id) => problems.push("fixed module '" + id + "' must be static/reorder-only, not a show/hide toggle"));
  (result.fixedModulesHidden || []).forEach((id) => problems.push("fixed module '" + id + "' is hidden in state (must stay true)"));
  return problems;
}

export async function validateScreen(page, design, screen) {
  const url = screenUrl(design, screen.id, true);
  await page.navigate(url);
  const consoleErrors = page.takeErrors();
  let result = null;
  const problems = [];
  try {
    result = await page.evaluate(VALIDATE_EXPR);
  } catch (err) {
    return { screen, problems: collectScreenProblems(screen, null, consoleErrors).concat(err.message), result: null };
  }
  return { screen, problems: collectScreenProblems(screen, result, consoleErrors), result };
}

export function checkManifestAgainstDom(design, domScreens) {
  const problems = [];
  const domIds = domScreens.map((s) => s.id);
  const declared = design.screens.map((s) => s.id);
  const domSet = new Set(domIds);
  const declSet = new Set(declared);
  if (domIds.length !== domSet.size) problems.push("index.html declares duplicate data-screen ids");
  const missing = declared.filter((id) => !domSet.has(id));
  const extra = domIds.filter((id) => !declSet.has(id));
  if (missing.length) problems.push("declared in design.json but missing from index.html: " + missing.join(", "));
  if (extra.length) problems.push("present in index.html but not declared in design.json: " + extra.join(", "));
  domScreens.forEach((s) => {
    if (!s.label || s.label === s.id) {
      // label fallback is allowed but nudge designers in output
      problems.push("screen '" + s.id + "' has no data-label attribute");
    }
  });
  return problems;
}

const VALIDATE_DOM_SCREENS = `(window.HomeMocker && window.HomeMocker.ready) ? window.HomeMocker.screens() : null`;

export async function validateDesign(browser, design) {
  const page = browser.page;
  await page.setViewport(SCREEN_W, SCREEN_H, 1);
  const results = [];
  let domScreens = null;

  for (let i = 0; i < design.screens.length; i++) {
    const screen = design.screens[i];
    const res = await validateScreen(page, design, screen);
    if (!domScreens) {
      try {
        if (res.result && res.result.screens) {
          domScreens = res.result.screens;
        } else {
          // Page may have failed before HomeMocker was ready; load the first screen to inspect DOM.
          await page.navigate(screenUrl(design, screen.id, true));
          domScreens = await page.evaluate(VALIDATE_DOM_SCREENS);
          page.takeErrors();
        }
      } catch {}
    }
    results.push(res);
  }

  const globalProblems = fixtureProblems.slice();
  if (!domScreens) {
    globalProblems.push("could not read window.HomeMocker.screens() from index.html (is mocker.js loaded?)");
  } else {
    globalProblems.push(...checkManifestAgainstDom(design, domScreens));
  }
  return { results, globalProblems };
}

export function reportDesignValidation(design, validation, out = console) {
  let failures = validation.globalProblems.length;
  out.log("Design: " + design.id + " — " + design.title + " (" + path.relative(process.cwd(), design.dir) + ")");
  validation.globalProblems.forEach((p) => out.error("  ✗ manifest: " + p));
  for (const r of validation.results) {
    if (r.problems.length === 0) {
      out.log("  ✓ " + r.screen.id + " (" + r.screen.label + ")");
    } else {
      failures += r.problems.length;
      out.error("  ✗ " + r.screen.id + " (" + r.screen.label + ")");
      r.problems.forEach((p) => out.error("      - " + p));
    }
  }
  if (failures > 0) {
    out.error("FAILED: " + design.id + " has " + failures + " problem(s).");
  } else {
    out.log("OK: " + design.screens.length + " screen(s) validated — no console errors, no overflow, touch targets ≥ 56px.");
  }
  return failures;
}

// CLI: node docs/design/mocks/home/tools/validate.mjs
// Validates shared fixtures, active designs under docs/design/mocks/home/designs/* and
// that showcase/manifest.json + gallery.html contain only those active designs.
const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const mocksRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const problems = fixtureProblems.slice();
  fixtureProblems.forEach((p) => console.error("✗ fixtures: " + p));

  const designsDir = path.join(mocksRoot, "designs");
  const dirs = fs.existsSync(designsDir)
    ? fs.readdirSync(designsDir, { withFileTypes: true })
      .filter((e) => e.isDirectory())
      .map((e) => path.join(designsDir, e.name))
      .filter((d) => fs.existsSync(path.join(d, "design.json")))
      .sort()
    : [];
  if (dirs.length === 0) {
    problems.push("no active designs under docs/design/mocks/home/designs/");
    console.error("✗ no active designs under docs/design/mocks/home/designs/");
  }

  const active = [];
  for (const dir of dirs) {
    try {
      const design = loadDesign(dir);
      const missingShots = design.screens
        .map((s) => s.id)
        .filter((id) => !fs.existsSync(path.join(design.dir, "screenshots", id + ".png")));
      if (missingShots.length > 0) {
        problems.push(design.id + " missing screenshots: " + missingShots.join(", "));
        console.error("✗ " + design.id + " missing screenshots: " + missingShots.join(", "));
      } else {
        active.push(design);
        console.log("Active design: " + design.id + " — " + design.title + " (" + design.screens.length + " screens, screenshots present)");
      }
    } catch (err) {
      problems.push(err.message);
      console.error("✗ " + err.message);
    }
  }

  const activeIds = active.map((d) => d.id);
  const showcaseDir = path.join(mocksRoot, "showcase");
  const manifestPath = path.join(showcaseDir, "manifest.json");
  const galleryPath = path.join(showcaseDir, "gallery.html");
  if (!fs.existsSync(manifestPath) || !fs.existsSync(galleryPath)) {
    problems.push("showcase outputs missing; run node docs/design/mocks/home/tools/showcase.mjs");
    console.error("✗ showcase outputs missing; run node docs/design/mocks/home/tools/showcase.mjs");
  } else {
    try {
      const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
      const manifestIds = (manifest.designs || []).map((d) => d.id);
      if (JSON.stringify(manifestIds) !== JSON.stringify(activeIds)) {
        problems.push(
          "showcase/manifest.json designs [" + manifestIds.join(", ") +
          "] do not match active designs [" + activeIds.join(", ") + "]"
        );
        console.error("✗ manifest designs: " + manifestIds.join(", ") + " (expected " + activeIds.join(", ") + ")");
      } else {
        console.log("Showcase manifest: " + manifestIds.join(", "));
      }
      const missingRefs = [];
      (manifest.designs || []).forEach((d) => {
        (d.screens || []).forEach((s) => {
          if (!fs.existsSync(s.absolute)) missingRefs.push(s.absolute);
        });
      });
      if (missingRefs.length > 0) {
        problems.push("showcase manifest references missing screenshots: " + missingRefs.join(", "));
        console.error("✗ missing manifest screenshot refs: " + missingRefs.join(", "));
      }

      const html = fs.readFileSync(galleryPath, "utf8");
      const tabIds = [...html.matchAll(/class="dtab[^"]*"[^>]*data-design="([^"]+)"/g)].map((m) => m[1]);
      const panelIds = [...html.matchAll(/class="panel"[^>]*data-panel="([^"]+)"/g)].map((m) => m[1]);
      if (JSON.stringify(tabIds) !== JSON.stringify(activeIds) || JSON.stringify(panelIds) !== JSON.stringify(activeIds)) {
        problems.push(
          "showcase/gallery.html tabs [" + tabIds.join(", ") + "] / panels [" + panelIds.join(", ") +
          "] do not match active designs [" + activeIds.join(", ") + "]"
        );
        console.error("✗ gallery tabs/panels do not match active designs");
      } else {
        console.log("Gallery: " + galleryPath + " (designs: " + tabIds.join(", ") + " only)");
      }
      const absRefs = [...new Set(html.match(/\/[^"'\s]+\.png/g) || [])];
      const missingGalleryRefs = absRefs.filter((p) => !fs.existsSync(p));
      if (missingGalleryRefs.length > 0) {
        problems.push("showcase/gallery.html references missing screenshots: " + missingGalleryRefs.join(", "));
        console.error("✗ gallery missing screenshot refs: " + missingGalleryRefs.join(", "));
      } else {
        console.log("Gallery screenshots: " + absRefs.length + " absolute PNG refs, all exist");
      }
    } catch (err) {
      problems.push("showcase validation failed: " + err.message);
      console.error("✗ showcase validation failed: " + err.message);
    }
  }

  if (problems.length > 0) {
    console.error("FAILED: " + problems.length + " problem(s).");
    process.exit(1);
  }
  console.log("OK: fixtures, active designs and showcase are consistent.");
}

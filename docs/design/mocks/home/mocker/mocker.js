/* Shared browser mockup runtime.
 *
 * Conventions (see docs/design/mocks/home/README.md):
 *   <section class="screen" data-screen="id" data-label="Label"> content </section>
 *   <section class="screen" data-screen="gear" data-label="Gear"
 *            data-base="home" data-gear-open></section>   (state variant screen)
 * Hotspots / controls inside the 480x800 screen:
 *   data-goto="screen-id"                       switch declared screen
 *   data-action="set-lib-tab" data-tab="added|recent|pinned"
 *   data-action="set-gear-tab" data-gear-tab="modules|entries"
 *   data-action="toggle-module" data-module="id"
 *   data-action="toggle-entry" data-entry="id"
 *   data-action="toggle-gear" / data-action="close-gear"
 *   data-action="select-row"                    radio-style selection in [data-select-group]
 * State bindings: [data-lib-panel][data-lib-panel="added|recent|pinned"],
 *   [data-module-block="id"], [data-module-toggle="id"],
 *   [data-entry-item="id"], [data-entry-toggle="id"],
 *   [data-gear-section="modules|entries"], .gear-overlay ([data-gear-panel]).
 * Entry points are agnostic: plugin targets and native targets share one
 * launcher space with no kind badges or grouping; no system-vs-plugin library
 * mode exists. Entries with fixture flag fixed: true are mandatory: customizers
 * may reorder them but never hide them (setEntry/toggleEntry and
 * data-entries-off ignore fixed ids; HomeMocker.isFixedEntry(id) reports it).
 * Modules with fixture flag fixed: true are mandatory too: the entries module
 * is fixed so mandatory entry points stay reachable (setModule/toggleModule and
 * data-modules-off ignore fixed module ids; HomeMocker.isFixedModule(id)).
 * The library shelves are a built-in home module fed by the Library plugin
 * catalogue; the Library entry point opens the full catalogue.
 */
(function () {
  "use strict";

  var F = window.HOME_FIXTURES || {};

  var ICON_SVGS = {
    gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>',
    settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>',
    home: '<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M10 21v-6h4v6"/>',
    stats: '<path d="M4 20v-8"/><path d="M10 20V4"/><path d="M16 20v-6"/><path d="M22 20H2"/>',
    folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    plug: '<path d="M9 2v6"/><path d="M15 2v6"/><path d="M7 8h10v4a5 5 0 0 1-10 0z"/><path d="M12 17v5"/>',
    transfer: '<path d="M7 20V4"/><path d="M4 7l3-3 3 3"/><path d="M17 4v16"/><path d="M14 17l3 3 3-3"/>',
    wifi: '<path d="M2 8.5a15 15 0 0 1 20 0"/><path d="M5.5 12a10 10 0 0 1 13 0"/><path d="M9 15.5a5 5 0 0 1 6 0"/><circle cx="12" cy="19" r="1"/>',
    battery: '<rect x="2" y="7" width="18" height="10" rx="2"/><path d="M22 10v4"/><rect x="5" y="10" width="8" height="4" rx="0.5" fill="currentColor" stroke="none"/>',
    "arrow-left": '<path d="M19 12H5"/><path d="M11 18l-6-6 6-6"/>',
    check: '<path d="M20 6 9 17l-5-5"/>',
    "chevron-right": '<path d="m9 6 6 6-6 6"/>',
    sliders: '<path d="M4 6h10"/><path d="M18 6h2"/><circle cx="16" cy="6" r="2"/><path d="M4 12h2"/><path d="M10 12h10"/><circle cx="8" cy="12" r="2"/><path d="M4 18h12"/><path d="M20 18h0"/><circle cx="18" cy="18" r="2"/>',
    book: '<path d="M4 5a2 2 0 0 1 2-2h13v18H6a2 2 0 0 0-2 2z"/><path d="M4 19a2 2 0 0 1 2-2h13"/>',
    library: '<path d="M4 5a2 2 0 0 1 2-2h13v18H6a2 2 0 0 0-2 2z"/><path d="M4 19a2 2 0 0 1 2-2h11"/>',
    "reading-stats": '<path d="M4 20v-8"/><path d="M10 20V4"/><path d="M16 20v-6"/><path d="M22 20H2"/>',
    explorer: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    sketchpad: '<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>',
    sudoku: '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/><path d="M15 3v18"/><path d="M3 9h18"/><path d="M3 15h18"/><rect x="4.5" y="4.5" width="3" height="3" fill="currentColor" stroke="none"/><rect x="10.5" y="10.5" width="3" height="3" fill="currentColor" stroke="none"/>',
    grid: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    flame: '<path d="M12 3c2 4 6 5 6 10a6 6 0 0 1-12 0c0-2 1-3 2-4 0 2 1 3 2 3 0-4 1-6 2-9z"/>',
    pin: '<path d="M12 17v5"/><path d="M9 3h6l-1 7 3 3H7l3-3z"/>'
  };

  function icon(name) {
    var body = ICON_SVGS[name];
    if (!body) return "";
    return '<svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">' + body + "</svg>";
  }

  function injectIcons() {
    document.querySelectorAll("[data-icon]").forEach(function (el) {
      if (el.querySelector("svg")) return;
      var svg = icon(el.getAttribute("data-icon"));
      if (svg) el.innerHTML = svg;
    });
  }

  // Shared fictional book covers: pure ink/paper inline SVG, 2:3 (160x240).
  var COVER_FONT = "Inter, 'Segoe UI', system-ui, -apple-system, 'Helvetica Neue', Arial, sans-serif";
  var COVERS = {
    "the-glass-tide":
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 240" preserveAspectRatio="xMidYMid meet" role="img" aria-label="Cover of The Glass Tide by Rowan Hale">' +
        '<title>The Glass Tide by Rowan Hale — Tidefall Saga, Book 2</title>' +
        '<rect width="160" height="240" fill="#fff"/>' +
        '<g fill="#000" font-family="' + COVER_FONT + '" text-anchor="middle">' +
          '<text x="80" y="19" font-size="6.4" font-weight="800" letter-spacing="1.3">TIDEFALL SAGA · BOOK 2</text>' +
          '<rect x="54" y="26" width="52" height="1.6"/>' +
          '<text x="80" y="49" font-size="21" font-weight="800" letter-spacing="4">THE</text>' +
          '<text x="80" y="86" font-size="37" font-weight="900" letter-spacing="0.4">GLASS</text>' +
          '<text x="80" y="124" font-size="41" font-weight="900" letter-spacing="1">TIDE</text>' +
        "</g>" +
        '<path d="M0 159 C18 151 34 167 54 159 C74 151 88 167 108 158 C126 151 144 163 160 155 L160 240 L0 240 Z" fill="#000"/>' +
        '<circle cx="80" cy="151" r="14" fill="#fff" stroke="#000" stroke-width="2"/>' +
        '<path d="M70 147 C72 141 78 138 84 139" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/>' +
        '<g fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round">' +
          '<path d="M14 179 C30 172 44 186 62 179 C80 172 94 185 112 178 C128 172 140 178 148 176"/>' +
          '<path d="M24 194 C38 188 50 200 66 194 C82 188 96 199 112 193 C126 188 136 193 142 192"/>' +
        "</g>" +
        '<rect x="66" y="208" width="28" height="1.5" fill="#fff"/>' +
        '<text x="80" y="226" fill="#fff" font-family="' + COVER_FONT + '" font-size="10" font-weight="800" letter-spacing="2.4" text-anchor="middle">ROWAN HALE</text>' +
      "</svg>"
  };

  function cover(id) {
    var svg = COVERS[id];
    return svg || "";
  }

  function injectCovers(root) {
    var scope = root || document;
    var targets = [];
    if (scope.nodeType === 1 && scope.hasAttribute("data-cover")) targets.push(scope);
    Array.prototype.slice.call(scope.querySelectorAll("[data-cover]")).forEach(function (el) {
      targets.push(el);
    });
    targets.forEach(function (el) {
      if (el.querySelector("svg")) return;
      var svg = cover(el.getAttribute("data-cover"));
      if (svg) el.innerHTML = svg;
    });
  }

  var state = {
    screen: null,
    display: null,
    libTab: "added",
    gearOpen: false,
    gearTab: "modules",
    modules: {},
    entries: {}
  };

  var screenEls = [];
  var moduleDefaults = {};
  var entryDefaults = {};
  var fixedEntries = {};
  if (F && Array.isArray(F.entries)) {
    F.entries.forEach(function (e) {
      if (e && e.id && e.fixed === true) fixedEntries[e.id] = true;
    });
  }
  var fixedModules = {};
  if (F && Array.isArray(F.modules)) {
    F.modules.forEach(function (m) {
      if (m && m.id && m.fixed === true) fixedModules[m.id] = true;
    });
  }
  var selectionDefaults = [];
  var initialized = false;

  function isFixedEntry(id) {
    return fixedEntries[id] === true;
  }

  function isFixedModule(id) {
    return fixedModules[id] === true;
  }

  function byId(id) {
    for (var i = 0; i < screenEls.length; i++) {
      if (screenEls[i].getAttribute("data-screen") === id) return screenEls[i];
    }
    return null;
  }

  function screenRoot() {
    return document.getElementById("screen-root");
  }

  function each(selector, fn) {
    document.querySelectorAll(selector).forEach(fn);
  }

  function setHidden(el, hidden) {
    if (hidden) el.setAttribute("hidden", "");
    else el.removeAttribute("hidden");
  }

  function captureDefaults() {
    each("[data-module-toggle]", function (el) {
      var id = el.getAttribute("data-module-toggle");
      if (!id) return;
      var on = el.classList.contains("is-on") || el.getAttribute("aria-checked") === "true" || el.hasAttribute("data-default-on");
      if (el.getAttribute("aria-checked") === "false") on = false;
      moduleDefaults[id] = on;
    });
    if (F && Array.isArray(F.modules)) {
      F.modules.forEach(function (m) {
        if (!m || !m.id) return;
        if (m.fixed === true) moduleDefaults[m.id] = true;
        else if (!(m.id in moduleDefaults)) moduleDefaults[m.id] = true;
      });
    }
    each("[data-entry-toggle]", function (el) {
      var id = el.getAttribute("data-entry-toggle");
      if (!id) return;
      var on = el.classList.contains("is-on") || el.getAttribute("aria-checked") === "true" || el.hasAttribute("data-default-on");
      if (el.getAttribute("aria-checked") === "false") on = false;
      entryDefaults[id] = on;
    });
    if (F && Array.isArray(F.entries)) {
      F.entries.forEach(function (e) {
        if (!e || !e.id) return;
        if (e.fixed === true) entryDefaults[e.id] = true;
        else if (!(e.id in entryDefaults)) entryDefaults[e.id] = true;
      });
    }
    each('[data-action="select-row"]', function (el) {
      selectionDefaults.push({ el: el, on: el.classList.contains("is-selected") || el.getAttribute("aria-pressed") === "true" });
    });
  }

  function resetState() {
    state.libTab = "added";
    state.gearOpen = false;
    state.gearTab = "modules";
    state.modules = {};
    Object.keys(moduleDefaults).forEach(function (k) { state.modules[k] = moduleDefaults[k]; });
    each("[data-module-toggle]", function (el) {
      var id = el.getAttribute("data-module-toggle");
      if (id && !(id in state.modules)) state.modules[id] = moduleDefaults[id] !== false;
    });
    Object.keys(fixedModules).forEach(function (id) { state.modules[id] = true; });
    state.entries = {};
    Object.keys(entryDefaults).forEach(function (k) { state.entries[k] = entryDefaults[k]; });
    each("[data-entry-toggle]", function (el) {
      var id = el.getAttribute("data-entry-toggle");
      if (id && !(id in state.entries)) state.entries[id] = entryDefaults[id] !== false;
    });
    Object.keys(fixedEntries).forEach(function (id) { state.entries[id] = true; });
    selectionDefaults.forEach(function (item) {
      item.el.classList.toggle("is-selected", item.on);
      item.el.setAttribute("aria-pressed", item.on ? "true" : "false");
    });
  }

  function applyState() {
    var root = screenRoot();

    // Library shelf tabs (Recently Added / Recent / Pinned).
    each('[data-action="set-lib-tab"]', function (el) {
      var on = el.getAttribute("data-tab") === state.libTab;
      el.classList.toggle("is-active", on);
      el.setAttribute("aria-pressed", on ? "true" : "false");
    });
    each("[data-lib-panel]", function (el) {
      setHidden(el, el.getAttribute("data-lib-panel") !== state.libTab);
    });

    // Module visibility. Fixed modules (entries) are always shown.
    each("[data-module-toggle]", function (el) {
      var id = el.getAttribute("data-module-toggle");
      var on = isFixedModule(id) ? true : state.modules[id] !== false;
      el.classList.toggle("is-on", on);
      el.setAttribute("aria-checked", on ? "true" : "false");
    });
    each("[data-module-block]", function (el) {
      var id = el.getAttribute("data-module-block");
      setHidden(el, !isFixedModule(id) && state.modules[id] === false);
    });

    // Entry-point visibility (native features + plugins, one mixed space).
    // Fixed entries are always shown and never toggled off.
    each("[data-entry-toggle]", function (el) {
      var id = el.getAttribute("data-entry-toggle");
      var on = isFixedEntry(id) ? true : state.entries[id] !== false;
      el.classList.toggle("is-on", on);
      el.setAttribute("aria-checked", on ? "true" : "false");
    });
    each("[data-entry-item]", function (el) {
      var id = el.getAttribute("data-entry-item");
      setHidden(el, !isFixedEntry(id) && state.entries[id] === false);
    });

    // Gear overlay and its tabs.
    if (root) {
      root.classList.toggle("gear-open", state.gearOpen);
      root.setAttribute("data-gear-tab", state.gearTab);
    }
    each('[data-action="toggle-gear"]', function (el) {
      el.setAttribute("aria-expanded", state.gearOpen ? "true" : "false");
      el.classList.toggle("is-active", state.gearOpen);
    });
    each('[data-action="set-gear-tab"]', function (el) {
      var on = el.getAttribute("data-gear-tab") === state.gearTab;
      el.classList.toggle("is-active", on);
      el.setAttribute("aria-pressed", on ? "true" : "false");
    });
    each("[data-gear-section]", function (el) {
      setHidden(el, el.getAttribute("data-gear-section") !== state.gearTab);
    });
  }

  function applyPreset(el) {
    if (el.hasAttribute("data-lib-tab")) state.libTab = el.getAttribute("data-lib-tab");
    if (el.hasAttribute("data-gear-tab")) state.gearTab = el.getAttribute("data-gear-tab") === "entries" ? "entries" : "modules";
    if (el.hasAttribute("data-gear-open")) state.gearOpen = true;
    if (el.hasAttribute("data-gear-closed")) state.gearOpen = false;
    var off = el.getAttribute("data-modules-off");
    if (off) off.split(",").forEach(function (id) { id = id.trim(); if (id && !isFixedModule(id)) state.modules[id] = false; });
    var on = el.getAttribute("data-modules-on");
    if (on) on.split(",").forEach(function (id) { id = id.trim(); if (id) state.modules[id] = true; });
    var eoff = el.getAttribute("data-entries-off");
    if (eoff) eoff.split(",").forEach(function (id) { id = id.trim(); if (id && !isFixedEntry(id)) state.entries[id] = false; });
    var eon = el.getAttribute("data-entries-on");
    if (eon) eon.split(",").forEach(function (id) { id = id.trim(); if (id) state.entries[id] = true; });
  }

  function resolveChain(el) {
    var chain = [];
    var cur = el;
    var guard = 0;
    while (cur && guard++ < 10) {
      chain.push(cur);
      var base = cur.getAttribute("data-base");
      if (!base) break;
      cur = byId(base);
    }
    return chain;
  }

  function updatePreviewTabs() {
    each(".preview-tab", function (tab) {
      var on = tab.getAttribute("data-goto") === state.screen;
      tab.classList.toggle("is-active", on);
      tab.setAttribute("aria-pressed", on ? "true" : "false");
    });
  }

  function activateScreen(id, opts) {
    opts = opts || {};
    var preset = opts.preset !== false;
    var target = byId(id);
    if (!target) {
      console.error("HomeMocker: unknown screen '" + id + "'");
      return false;
    }
    if (preset) {
      resetState();
      var chain = resolveChain(target).slice().reverse();
      chain.forEach(applyPreset);
    }
    var chain2 = resolveChain(target);
    var display = chain2[chain2.length - 1];
    screenEls.forEach(function (s) { s.classList.toggle("is-active", s === display); });
    state.screen = id;
    state.display = display.getAttribute("data-screen");

    var nav = target.getAttribute("data-nav") || display.getAttribute("data-nav") || "";
    each(".nav-item[data-nav]", function (el) {
      el.classList.toggle("is-active", el.getAttribute("data-nav") === nav);
      if (nav) el.setAttribute("aria-current", el.getAttribute("data-nav") === nav ? "page" : "false");
    });
    document.documentElement.setAttribute("data-active-screen", id);
    applyState();
    updatePreviewTabs();
    return true;
  }

  function setLibTab(tab) {
    state.libTab = String(tab || "added");
    applyState();
  }

  function setModule(id, on) {
    if (isFixedModule(id)) {
      state.modules[id] = true;
      applyState();
      return;
    }
    state.modules[id] = !!on;
    applyState();
  }

  function toggleModule(id) {
    if (isFixedModule(id)) {
      state.modules[id] = true;
      applyState();
      return;
    }
    setModule(id, state.modules[id] === false);
  }

  function setEntry(id, on) {
    if (isFixedEntry(id)) {
      state.entries[id] = true;
      applyState();
      return;
    }
    state.entries[id] = !!on;
    applyState();
  }

  function toggleEntry(id) {
    if (isFixedEntry(id)) {
      state.entries[id] = true;
      applyState();
      return;
    }
    setEntry(id, state.entries[id] === false);
  }

  function setGearTab(tab) {
    state.gearTab = tab === "entries" ? "entries" : "modules";
    applyState();
  }

  function setGear(open) {
    state.gearOpen = !!open;
    applyState();
  }

  function closeGear() {
    if (!state.gearOpen) return;
    state.gearOpen = false;
    var target = byId(state.screen);
    if (target && target.getAttribute("data-base")) {
      var base = target.getAttribute("data-base");
      activateScreen(base, { preset: false });
      // activateScreen(..., preset:false) does not reset state, so gear stays closed
      return;
    }
    applyState();
  }

  function selectRow(el) {
    var group = el.closest("[data-select-group]") || el.parentElement;
    if (!group) return;
    var rows = group.querySelectorAll('[data-action="select-row"]');
    rows.forEach(function (row) {
      var on = row === el;
      row.classList.toggle("is-selected", on);
      row.setAttribute("aria-pressed", on ? "true" : "false");
    });
  }

  function onDocumentClick(e) {
    var el = e.target.closest("[data-action], [data-goto]");
    if (!el) return;
    if (el.hasAttribute("data-goto")) {
      e.preventDefault();
      activateScreen(el.getAttribute("data-goto"));
      return;
    }
    var action = el.getAttribute("data-action");
    if (action === "goto") {
      e.preventDefault();
      activateScreen(el.getAttribute("data-target"));
    } else if (action === "set-lib-tab") {
      setLibTab(el.getAttribute("data-tab"));
    } else if (action === "set-gear-tab") {
      setGearTab(el.getAttribute("data-gear-tab"));
    } else if (action === "toggle-module") {
      toggleModule(el.getAttribute("data-module"));
    } else if (action === "toggle-entry") {
      toggleEntry(el.getAttribute("data-entry"));
    } else if (action === "toggle-gear") {
      setGear(!state.gearOpen);
    } else if (action === "close-gear") {
      closeGear();
    } else if (action === "select-row") {
      selectRow(el);
    }
  }

  function onDocumentKey(e) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    var tag = (e.target && e.target.tagName) || "";
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (e.target && e.target.isContentEditable)) return;
    if (e.key === "Escape") {
      if (state.gearOpen) {
        closeGear();
        e.preventDefault();
      }
      return;
    }
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      var idx = screenEls.findIndex(function (s) { return s.getAttribute("data-screen") === state.screen; });
      if (idx < 0) idx = 0;
      var delta = e.key === "ArrowRight" ? 1 : -1;
      var next = screenEls[(idx + delta + screenEls.length) % screenEls.length];
      activateScreen(next.getAttribute("data-screen"));
      e.preventDefault();
      return;
    }
    if (/^[1-9]$/.test(e.key)) {
      var n = parseInt(e.key, 10) - 1;
      if (n < screenEls.length) {
        activateScreen(screenEls[n].getAttribute("data-screen"));
        e.preventDefault();
      }
    }
  }

  function fitDevice() {
    if (document.body.classList.contains("capture")) return;
    var stage = document.querySelector(".device-stage");
    var fit = document.querySelector(".device-fit");
    if (!stage || !fit) return;
    var top = stage.getBoundingClientRect().top + window.scrollY;
    var availH = window.innerHeight - top - 28;
    var availW = Math.min(window.innerWidth - 32, 860);
    var scale = Math.min(1, availH / 828, availW / 508);
    if (!isFinite(scale) || scale <= 0) scale = 1;
    scale = Math.max(0.3, scale);
    fit.style.transform = "scale(" + scale.toFixed(4) + ")";
    stage.style.height = Math.round(828 * scale) + "px";
  }

  function buildPreviewTabs() {
    var host = document.querySelector("[data-preview-tabs]");
    if (!host) return;
    host.innerHTML = "";
    screenEls.forEach(function (s) {
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "preview-tab";
      btn.setAttribute("data-goto", s.getAttribute("data-screen"));
      btn.textContent = s.getAttribute("data-label") || s.getAttribute("data-screen");
      host.appendChild(btn);
    });
  }

  function init() {
    var params = new URLSearchParams(window.location.search);
    var capture = params.get("capture") === "1" || params.get("capture") === "true";
    if (capture) {
      document.documentElement.classList.add("capture");
      document.body.classList.add("capture");
    }

    injectIcons();
    injectCovers(document);
    screenEls = Array.prototype.slice.call(document.querySelectorAll("[data-screen]"));
    captureDefaults();
    buildPreviewTabs();

    document.addEventListener("click", onDocumentClick);
    document.addEventListener("keydown", onDocumentKey);
    window.addEventListener("resize", fitDevice);

    var wanted = params.get("screen");
    if (!wanted) {
      wanted = screenEls.length ? screenEls[0].getAttribute("data-screen") : null;
    }
    if (wanted && byId(wanted)) {
      activateScreen(wanted);
    } else if (wanted) {
      console.error("HomeMocker: screen '" + wanted + "' is not declared in this page");
      if (screenEls.length) activateScreen(screenEls[0].getAttribute("data-screen"));
    }

    fitDevice();
    initialized = true;
    window.HomeMocker.ready = true;
  }

  window.HomeMocker = {
    version: "1",
    ready: false,
    fixtures: F,
    icon: icon,
    cover: cover,
    mountCovers: injectCovers,
    screens: function () {
      return screenEls.map(function (s) {
        return {
          id: s.getAttribute("data-screen"),
          label: s.getAttribute("data-label") || s.getAttribute("data-screen"),
          description: s.getAttribute("data-description") || "",
          base: s.getAttribute("data-base") || null,
          nav: s.getAttribute("data-nav") || null
        };
      });
    },
    activateScreen: activateScreen,
    go: activateScreen,
    reset: function () { resetState(); applyState(); },
    setLibTab: setLibTab,
    setModule: setModule,
    toggleModule: toggleModule,
    isFixedModule: isFixedModule,
    setEntry: setEntry,
    toggleEntry: toggleEntry,
    isFixedEntry: isFixedEntry,
    setGearTab: setGearTab,
    setGear: setGear,
    closeGear: closeGear,
    state: function () {
      return {
        screen: state.screen,
        display: state.display,
        libTab: state.libTab,
        gearOpen: state.gearOpen,
        gearTab: state.gearTab,
        modules: JSON.parse(JSON.stringify(state.modules)),
        entries: JSON.parse(JSON.stringify(state.entries))
      };
    }
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();

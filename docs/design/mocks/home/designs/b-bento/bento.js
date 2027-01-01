/* Bento Home — renders fixture content, built-in library rows, agnostic entry deck,
 * the Modules / Entry points customizer (with entry reordering) and preview sync. */
(function () {
  "use strict";
  var F = window.HOME_FIXTURES;

  // Fixed (mandatory) entry points come from fixtures.entries[].fixed: reorder only, never hidden.
  function isFixed(entry) {
    return entry.fixed === true;
  }

  // Fixed modules (Entry points) stay on Home so mandatory entries remain reachable.
  // Fallback: treat "entries" as fixed while fixtures.modules do not carry the flag yet.
  function isFixedModule(mod) {
    if (typeof mod.fixed === "boolean") return mod.fixed;
    return mod.id === "entries";
  }

  var LOCK_SVG = '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>';

  function getPath(obj, path) {
    return path.split(".").reduce(function (acc, key) {
      return acc == null ? undefined : acc[key];
    }, obj);
  }

  function el(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function iconSlot(name, cls) {
    var span = el("span", cls || "");
    span.setAttribute("data-icon", name);
    return span;
  }

  // Fixture text bindings.
  document.querySelectorAll("[data-fixture]").forEach(function (node) {
    var value = getPath(F, node.getAttribute("data-fixture"));
    if (value !== undefined) node.textContent = String(value);
  });

  // Status bars.
  document.querySelectorAll("[data-status]").forEach(function (bar) {
    bar.textContent = "";
    bar.appendChild(el("span", "", F.device.time));
    var right = el("span", "status-right");
    right.appendChild(el("span", "", F.device.battery + "%"));
    right.appendChild(iconSlot("wifi"));
    right.appendChild(iconSlot("battery"));
    bar.appendChild(right);
  });

  // Progress bar accessibility value.
  document.querySelectorAll(".book-tile .progress, .current-strip .progress").forEach(function (bar) {
    bar.setAttribute("aria-valuenow", String(F.currentBook.progress));
  });

  // Built-in Library shelves (three rows per shelf fit the bento grid cleanly).
  function bookRow(book, opts) {
    var row = el("button", "row lib-row");
    row.type = "button";
    row.setAttribute("data-action", "select-row");
    row.setAttribute("aria-pressed", opts.selected ? "true" : "false");
    if (opts.selected) row.classList.add("is-selected");
    row.appendChild(el("span", "lib-row__idx", opts.index));

    var main = el("span", "row-main");
    main.appendChild(el("span", "row-title", book.title));
    var sub = book.author;
    if (opts.withSeries && book.series) sub += " · " + book.series;
    main.appendChild(el("span", "row-sub", sub));
    row.appendChild(main);
    if (book.badge) row.appendChild(el("span", "row-badge", book.badge));
    return row;
  }

  function fillLib(panel, books, opts, selectFirst) {
    var list = document.querySelector('[data-lib-panel="' + panel + '"]');
    if (!list) return;
    books.slice(0, 3).forEach(function (book, i) {
      list.appendChild(bookRow(book, {
        index: "0" + (i + 1),
        withSeries: opts.withSeries,
        selected: selectFirst && i === 0
      }));
    });
  }

  fillLib("added", F.sections.recentlyAdded, { withSeries: true }, false);
  fillLib("recent", F.sections.recent, {}, false);
  fillLib("pinned", F.sections.pinned, {}, true);

  // One agnostic launcher: fixtures.entries order, identical tile shape, own icon + label.
  var entryDeck = document.querySelector('[data-select-group="entries"]');
  F.entries.forEach(function (entry) {
    var tile = el("button", "entry-tile");
    tile.type = "button";
    if (entry.id === "reading-stats") {
      // Reading Stats is a real screen in this mock, so its tile opens it.
      tile.setAttribute("data-goto", "stats");
    } else {
      // Library opens the full Library plugin on device; here it selects like other peers.
      tile.setAttribute("data-action", "select-row");
      tile.setAttribute("aria-pressed", "false");
    }
    tile.setAttribute("data-entry-item", entry.id);
    tile.title = entry.hint || entry.label;
    tile.appendChild(iconSlot(entry.icon, "entry-tile__icon"));
    tile.appendChild(el("span", "entry-tile__label", entry.label));
    entryDeck.appendChild(tile);
  });

  // Module rows in the Customize sheet (Modules tab): optional modules toggle, fixed modules
  // (Entry points) carry a lock + "Always shown" marker and no toggle.
  var moduleList = document.getElementById("module-list");
  F.modules.forEach(function (mod) {
    if (isFixedModule(mod)) {
      var fixedRow = el("div", "toggle-row bento-toggle bento-toggle--fixed");
      fixedRow.setAttribute("data-module-fixed", mod.id);
      fixedRow.title = mod.label + " is always shown";
      var marker = el("span", "bento-marker");
      marker.innerHTML = LOCK_SVG;
      fixedRow.appendChild(marker);
      var fixedText = el("span", "toggle-text");
      fixedText.appendChild(el("span", "toggle-title", mod.label));
      fixedText.appendChild(el("span", "toggle-policy", "Always shown"));
      fixedRow.appendChild(fixedText);
      moduleList.appendChild(fixedRow);
      return;
    }

    var row = el("button", "toggle-row bento-toggle is-on");
    row.type = "button";
    row.setAttribute("role", "switch");
    row.setAttribute("aria-checked", "true");
    row.setAttribute("data-action", "toggle-module");
    row.setAttribute("data-module", mod.id);
    row.setAttribute("data-module-toggle", mod.id);
    row.title = mod.hint || mod.label;

    var box = el("span", "toggle-box");
    box.appendChild(iconSlot("check"));
    row.appendChild(box);

    var text = el("span", "toggle-text");
    text.appendChild(el("span", "toggle-title", mod.label));
    text.appendChild(el("span", "toggle-hint", mod.hint));
    row.appendChild(text);
    moduleList.appendChild(row);
  });

  // Entry points tab: same row shape for everyone (leading marker + own icon + label + up/down
  // reorder arrows). Fixed entries carry a lock + "Always shown" marker instead of a toggle.
  var CHEVRON_UP = '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="m6 15 6-6 6 6"/></svg>';
  var CHEVRON_DOWN = '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="m6 9 6 6 6-6"/></svg>';
  var entryRowList = document.getElementById("entry-row-list");

  F.entries.forEach(function (entry) {
    var row = el("div", "entry-row");
    row.setAttribute("data-entry-row", entry.id);

    if (isFixed(entry)) {
      var fixed = el("div", "entry-row__fixed");
      fixed.title = entry.label + " is always shown";
      var marker = el("span", "entry-row__marker");
      marker.innerHTML = LOCK_SVG;
      fixed.appendChild(marker);
      fixed.appendChild(iconSlot(entry.icon, "entry-row__icon"));
      var fixedText = el("span", "entry-row__text");
      fixedText.appendChild(el("span", "entry-row__label", entry.label));
      fixedText.appendChild(el("span", "entry-row__policy", "Always shown"));
      fixed.appendChild(fixedText);
      row.appendChild(fixed);
    } else {
      var toggle = el("button", "entry-row__toggle is-on");
      toggle.type = "button";
      toggle.setAttribute("role", "switch");
      toggle.setAttribute("aria-checked", "true");
      toggle.setAttribute("data-action", "toggle-entry");
      toggle.setAttribute("data-entry", entry.id);
      toggle.setAttribute("data-entry-toggle", entry.id);
      toggle.title = entry.hint || entry.label;

      var box = el("span", "toggle-box");
      box.appendChild(iconSlot("check"));
      toggle.appendChild(box);
      toggle.appendChild(iconSlot(entry.icon, "entry-row__icon"));
      toggle.appendChild(el("span", "entry-row__label", entry.label));
      row.appendChild(toggle);
    }

    [["up", "Move " + entry.label + " up"], ["down", "Move " + entry.label + " down"]].forEach(function (spec) {
      var btn = el("button", "move-btn");
      btn.type = "button";
      btn.setAttribute("data-action", "move-entry");
      btn.setAttribute("data-move", spec[0]);
      btn.setAttribute("data-entry", entry.id);
      btn.setAttribute("aria-label", spec[1]);
      btn.innerHTML = spec[0] === "up" ? CHEVRON_UP : CHEVRON_DOWN;
      row.appendChild(btn);
    });
    entryRowList.appendChild(row);
  });

  // Mini entry chips in the Customize sheet's live home-layout preview (Modules tab).
  var previewEntries = document.querySelector("[data-preview-entries]");
  F.entries.forEach(function (entry) {
    var chip = el("span", "lp-entry", entry.label);
    chip.setAttribute("data-preview-entry", entry.id);
    previewEntries.appendChild(chip);
  });

  // Weekly reading minutes bars.
  var bars = document.getElementById("weekly-bars");
  var maxMinutes = Math.max.apply(null, F.stats.weekly.map(function (d) { return d.minutes; }));
  F.stats.weekly.forEach(function (day) {
    var col = el("div", "bar-col");
    col.appendChild(el("span", "bar-val", String(day.minutes)));
    var track = el("div", "bar-track");
    track.title = day.day + ": " + day.minutes + " min";
    var fill = el("div", "bar-fill");
    fill.style.setProperty("--value", Math.round((day.minutes / maxMinutes) * 100) + "%");
    track.appendChild(fill);
    col.appendChild(track);
    col.appendChild(el("span", "bar-label", day.day));
    bars.appendChild(col);
  });

  // ---------- Entry order (local state, reset per screen preset; kept across Done) ----------

  var defaultOrder = F.entries.map(function (e) { return e.id; });
  var entryOrder = defaultOrder.slice();
  var lastScreen = null;
  var preserveOnce = false;

  function normalizeOrder(ids) {
    var out = [];
    (ids || []).forEach(function (id) {
      id = String(id).trim();
      if (id && defaultOrder.indexOf(id) !== -1 && out.indexOf(id) === -1) out.push(id);
    });
    defaultOrder.forEach(function (id) {
      if (out.indexOf(id) === -1) out.push(id);
    });
    return out;
  }

  function screenEl(id) {
    var found = null;
    document.querySelectorAll("[data-screen]").forEach(function (s) {
      if (s.getAttribute("data-screen") === id) found = s;
    });
    return found;
  }

  // Local preset: a screen (or its base chain) may carry data-entry-order="id,id,..."
  function orderFromScreen(screenId) {
    var order = defaultOrder.slice();
    var chain = [];
    var cur = screenEl(screenId);
    var guard = 0;
    while (cur && guard++ < 10) {
      chain.push(cur);
      var base = cur.getAttribute("data-base");
      if (!base) break;
      cur = screenEl(base);
    }
    chain.reverse().forEach(function (node) {
      var spec = node.getAttribute("data-entry-order");
      if (spec) order = normalizeOrder(spec.split(","));
    });
    return order;
  }

  function orderNodes(container, attr, order) {
    if (!container) return;
    var map = {};
    container.querySelectorAll("[" + attr + "]").forEach(function (node) {
      map[node.getAttribute(attr)] = node;
    });
    order.forEach(function (id) {
      if (map[id]) container.appendChild(map[id]);
    });
  }

  function updateMoveButtons() {
    entryOrder.forEach(function (id, i) {
      var row = entryRowList.querySelector('[data-entry-row="' + id + '"]');
      if (!row) return;
      var up = row.querySelector('[data-move="up"]');
      var down = row.querySelector('[data-move="down"]');
      if (up) up.disabled = i === 0;
      if (down) down.disabled = i === entryOrder.length - 1;
    });
  }

  function applyOrder(order) {
    entryOrder = normalizeOrder(order);
    orderNodes(entryDeck, "data-entry-item", entryOrder);
    orderNodes(entryRowList, "data-entry-row", entryOrder);
    orderNodes(previewEntries, "data-preview-entry", entryOrder);
    updateMoveButtons();
  }

  function moveEntry(id, dir) {
    var idx = entryOrder.indexOf(id);
    var swap = idx + dir;
    if (idx < 0 || swap < 0 || swap >= entryOrder.length) return false;
    var next = entryOrder.slice();
    next[idx] = entryOrder[swap];
    next[swap] = id;
    applyOrder(next);
    scheduleSync();
    return true;
  }

  function preserveNextActivation() {
    preserveOnce = true;
    window.setTimeout(function () { preserveOnce = false; }, 0);
  }

  function onScreenChange() {
    var id = document.documentElement.getAttribute("data-active-screen");
    if (!id || id === lastScreen) return;
    lastScreen = id;
    if (preserveOnce) {
      preserveOnce = false;
      applyOrder(entryOrder);
    } else {
      applyOrder(orderFromScreen(id));
    }
    scheduleSync();
  }

  var observer = new MutationObserver(onScreenChange);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-active-screen"] });

  // ---------- Preview counters + hidden placeholders ----------

  function syncPreview() {
    var hm = window.HomeMocker;
    if (!hm || !hm.ready) return;
    var st = hm.state();

    var optionalModulesTotal = 0;
    var optionalModulesOn = 0;
    var fixedModulesTotal = 0;
    F.modules.forEach(function (mod) {
      if (isFixedModule(mod)) {
        fixedModulesTotal++;
        // Fixed modules can never be hidden: undo any stray runtime hide flag.
        document.querySelectorAll('[data-module-block="' + mod.id + '"]').forEach(function (block) {
          block.removeAttribute("hidden");
        });
      } else {
        optionalModulesTotal++;
        if (st.modules[mod.id] !== false) optionalModulesOn++;
      }
    });

    var optionalTotal = 0;
    var optionalOn = 0;
    var fixedTotal = 0;
    F.entries.forEach(function (entry) {
      if (isFixed(entry)) {
        fixedTotal++;
        // Fixed entries can never be hidden: undo any stray runtime hide flag.
        var tile = entryDeck.querySelector('[data-entry-item="' + entry.id + '"]');
        if (tile) tile.removeAttribute("hidden");
      } else {
        optionalTotal++;
        if (st.entries[entry.id] !== false) optionalOn++;
      }
    });
    var entriesOn = fixedTotal + optionalOn;

    var counts = {
      "[data-module-count]": optionalModulesOn + " of " + optionalModulesTotal + " optional shown · " + fixedModulesTotal + " always shown",
      "[data-entry-toggle-count]": optionalOn + " of " + optionalTotal + " optional shown · " + fixedTotal + " always shown",
      "[data-entry-count]": entriesOn + (entriesOn === 1 ? " shortcut" : " shortcuts"),
      "[data-preview-count]": entriesOn + (entriesOn === 1 ? " shortcut" : " shortcuts")
    };
    Object.keys(counts).forEach(function (selector) {
      document.querySelectorAll(selector).forEach(function (node) {
        node.textContent = counts[selector];
      });
    });

    document.querySelectorAll("[data-preview-module]").forEach(function (slot) {
      var id = slot.getAttribute("data-preview-module");
      var fixedModule = F.modules.some(function (mod) { return mod.id === id && isFixedModule(mod); });
      slot.classList.toggle("is-off", !fixedModule && st.modules[id] === false);
    });
    document.querySelectorAll("[data-preview-entry]").forEach(function (chip) {
      var id = chip.getAttribute("data-preview-entry");
      var fixedEntry = F.entries.some(function (entry) { return entry.id === id && isFixed(entry); });
      chip.classList.toggle("is-off", !fixedEntry && st.entries[id] === false);
    });
  }

  function scheduleSync() {
    window.setTimeout(syncPreview, 0);
  }

  // Clicks that keep the user's order when the shared runtime re-activates a screen:
  // Done / Escape closing the Customize sheet, and in-device navigation (e.g. Stats back to Home).
  document.addEventListener("click", function (e) {
    var node = e.target.closest("[data-action], [data-goto]");
    if (node) {
      var action = node.getAttribute("data-action");
      if (action === "move-entry") {
        if (node.disabled) return;
        var id = node.getAttribute("data-entry");
        var dir = node.getAttribute("data-move") === "down" ? 1 : -1;
        if (moveEntry(id, dir) && node.disabled) {
          var row = entryRowList.querySelector('[data-entry-row="' + id + '"]');
          var alt = row && row.querySelector('[data-move="' + (dir === 1 ? "up" : "down") + '"]');
          if (alt && !alt.disabled) alt.focus();
        }
        return;
      }
      if (action === "close-gear" || (node.hasAttribute("data-goto") && node.closest("#screen-root"))) {
        preserveNextActivation();
      }
    }
    scheduleSync();
  });

  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && window.HomeMocker && window.HomeMocker.ready && window.HomeMocker.state().gearOpen) {
      preserveNextActivation();
    }
    scheduleSync();
  });

  window.addEventListener("load", function () {
    onScreenChange();
    scheduleSync();
  });
})();

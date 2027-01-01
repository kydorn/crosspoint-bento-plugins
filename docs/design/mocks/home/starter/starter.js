/* Starter reference rendering from the shared fixtures. */
(function () {
  "use strict";
  var F = window.HOME_FIXTURES;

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

  function iconSlot(name) {
    var span = document.createElement("span");
    span.setAttribute("data-icon", name);
    return span;
  }

  // Simple fixture text bindings.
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
  document.querySelectorAll(".book-progress-row .progress").forEach(function (bar) {
    bar.setAttribute("aria-valuenow", String(F.currentBook.progress));
  });

  function bookRow(book, opts) {
    opts = opts || {};
    var row = el("button", "row");
    row.type = "button";
    row.setAttribute("data-action", "select-row");
    row.setAttribute("aria-pressed", opts.selected ? "true" : "false");
    if (opts.selected) row.classList.add("is-selected");

    var main = el("span", "row-main");
    main.appendChild(el("span", "row-title", book.title));
    var sub = book.author;
    if (opts.withSeries && book.series) sub += " · " + book.series;
    main.appendChild(el("span", "row-sub", sub));
    row.appendChild(main);
    if (book.badge) row.appendChild(el("span", "row-badge", book.badge));
    return row;
  }

  function fillList(selector, books, rowOpts, firstSelected) {
    var list = document.querySelector(selector);
    if (!list) return;
    // Three rows per shelf keep the home mock within 480x800.
    books.slice(0, 3).forEach(function (book, i) {
      list.appendChild(bookRow(book, Object.assign({}, rowOpts, { selected: firstSelected && i === 0 })));
    });
  }

  fillList('[data-lib-panel="added"]', F.sections.recentlyAdded, { withSeries: true }, false);
  fillList('[data-lib-panel="recent"]', F.sections.recent, {}, false);
  fillList('[data-lib-panel="pinned"]', F.sections.pinned, {}, true);

  // Agnostic entry launcher: one uniform tile per entry, each with its own icon.
  var entryGrid = document.querySelector('[data-select-group="entries"]');
  F.entries.forEach(function (entry) {
    var tile = el("button", "tile entry-tile");
    tile.type = "button";
    tile.setAttribute("data-action", "select-row");
    tile.setAttribute("aria-pressed", "false");
    tile.setAttribute("data-entry-item", entry.id);
    tile.setAttribute("data-entry", entry.id);
    tile.title = entry.hint || entry.label;
    tile.appendChild(iconSlot(entry.icon));
    tile.appendChild(el("span", "", entry.label));
    entryGrid.appendChild(tile);
  });

  // Home module rows in the gear panel: optional modules get a toggle; fixed
  // modules (Entry points) are static "Always shown" rows with no toggle.
  var moduleList = document.getElementById("module-list");
  F.modules.forEach(function (mod) {
    if (mod.fixed) {
      var fixedRow = el("div", "toggle-row module-fixed-row");
      fixedRow.title = (mod.hint || mod.label) + " (always shown)";

      var fixedText = el("span", "toggle-text");
      fixedText.appendChild(el("span", "toggle-title", mod.label));
      fixedText.appendChild(el("span", "toggle-hint", mod.hint));
      fixedRow.appendChild(fixedText);
      fixedRow.appendChild(el("span", "chip fixed-chip", "Always shown"));
      moduleList.appendChild(fixedRow);
      return;
    }

    var row = el("button", "toggle-row is-on");
    row.type = "button";
    row.setAttribute("role", "switch");
    row.setAttribute("aria-checked", "true");
    row.setAttribute("data-action", "toggle-module");
    row.setAttribute("data-module", mod.id);
    row.setAttribute("data-module-toggle", mod.id);

    var box = el("span", "toggle-box");
    box.appendChild(iconSlot("check"));
    row.appendChild(box);

    var text = el("span", "toggle-text");
    text.appendChild(el("span", "toggle-title", mod.label));
    text.appendChild(el("span", "toggle-hint", mod.hint));
    row.appendChild(text);
    moduleList.appendChild(row);
  });

  // Entry-point rows in the gear panel: optional entries get a toggle; fixed
  // (mandatory) entries are reorder-only, shown as static "Always shown" rows.
  // Same icon + label treatment for every entry, no kind badges or grouping.
  var entryToggleList = document.getElementById("entry-toggle-list");
  F.entries.forEach(function (entry) {
    if (entry.fixed) {
      var fixedRow = el("div", "toggle-row toggle-row--compact entry-fixed-row");
      fixedRow.title = (entry.hint || entry.label) + " (always shown; reorder only)";

      var fixedIcon = iconSlot(entry.icon);
      fixedIcon.classList.add("entry-toggle-icon");
      fixedRow.appendChild(fixedIcon);

      var fixedText = el("span", "toggle-text");
      fixedText.appendChild(el("span", "toggle-title", entry.label));
      fixedRow.appendChild(fixedText);

      fixedRow.appendChild(el("span", "chip fixed-chip", "Always shown"));
      entryToggleList.appendChild(fixedRow);
      return;
    }

    var row = el("button", "toggle-row toggle-row--compact is-on");
    row.type = "button";
    row.setAttribute("role", "switch");
    row.setAttribute("aria-checked", "true");
    row.setAttribute("data-action", "toggle-entry");
    row.setAttribute("data-entry", entry.id);
    row.setAttribute("data-entry-toggle", entry.id);
    row.title = entry.hint || entry.label;

    var box = el("span", "toggle-box");
    box.appendChild(iconSlot("check"));
    row.appendChild(box);

    var icon = iconSlot(entry.icon);
    icon.classList.add("entry-toggle-icon");
    row.appendChild(icon);

    var text = el("span", "toggle-text");
    text.appendChild(el("span", "toggle-title", entry.label));
    row.appendChild(text);

    entryToggleList.appendChild(row);
  });

  // Weekly reading minutes bar chart.
  var bars = document.getElementById("weekly-bars");
  var maxMinutes = Math.max.apply(null, F.stats.weekly.map(function (d) { return d.minutes; }));
  F.stats.weekly.forEach(function (day) {
    var col = el("div", "bar-col");
    var track = el("div", "bar-track");
    track.title = day.day + ": " + day.minutes + " min";
    var fill = el("div", "bar-fill");
    fill.style.setProperty("--value", Math.round((day.minutes / maxMinutes) * 100) + "%");
    track.appendChild(fill);
    col.appendChild(track);
    col.appendChild(el("span", "bar-label", day.day));
    bars.appendChild(col);
  });
})();

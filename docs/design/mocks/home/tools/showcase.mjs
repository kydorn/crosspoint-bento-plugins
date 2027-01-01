#!/usr/bin/env node
// Build the openchamber_render-ready gallery + manifest from active
// docs/design/mocks/home/designs/* folders only (the internal starter reference is
// excluded from the user-facing showcase).
//
// Usage: node docs/design/mocks/home/tools/showcase.mjs
// Output: docs/design/mocks/home/showcase/gallery.html, docs/design/mocks/home/showcase/manifest.json
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { pngSize } from "./browser.mjs";
import { loadDesign } from "./validate.mjs";

const toolsDir = path.dirname(fileURLToPath(import.meta.url));
const mocksRoot = path.resolve(toolsDir, "..");
const showcaseDir = path.join(mocksRoot, "showcase");

function collectDesignDirs() {
  const dirs = [];
  const designsDir = path.join(mocksRoot, "designs");
  if (fs.existsSync(designsDir)) {
    const entries = fs.readdirSync(designsDir, { withFileTypes: true })
      .filter((e) => e.isDirectory())
      .map((e) => e.name)
      .sort();
    for (const name of entries) {
      const dir = path.join(designsDir, name);
      if (fs.existsSync(path.join(dir, "design.json"))) dirs.push(dir);
    }
  }
  return dirs;
}

function escHtml(s) {
  return String(s)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

const dirs = collectDesignDirs();
if (dirs.length === 0) {
  console.error("No active designs found under docs/design/mocks/home/designs/.");
  process.exit(1);
}

const designs = [];
const missing = [];
const seenIds = new Set();

for (const dir of dirs) {
  let design;
  try {
    design = loadDesign(dir);
  } catch (err) {
    console.error("✗ " + err.message);
    process.exit(1);
  }
  if (seenIds.has(design.id)) {
    console.error("✗ duplicate design id across folders: " + design.id);
    process.exit(1);
  }
  seenIds.add(design.id);

  const relFolder = path.relative(mocksRoot, design.dir).split(path.sep).join("/");
  const screens = [];
  for (const screen of design.screens) {
    const shotAbs = path.join(design.dir, "screenshots", screen.id + ".png");
    if (!fs.existsSync(shotAbs)) {
      missing.push({ design: design.id, screen: screen.id, dir: design.dir });
      continue;
    }
    const size = pngSize(fs.readFileSync(shotAbs));
    if (!size) {
      console.error("✗ not a PNG: " + shotAbs);
      process.exit(1);
    }
    screens.push({
      id: screen.id,
      label: screen.label,
      description: screen.description,
      screenshot: relFolder + "/screenshots/" + screen.id + ".png",
      absolute: shotAbs,
      width: size.width,
      height: size.height
    });
  }
  designs.push({
    id: design.id,
    title: design.title,
    author: design.author,
    notes: design.notes,
    folder: relFolder,
    screens
  });
}

designs.sort((a, b) => a.id.localeCompare(b.id));

if (missing.length > 0) {
  console.error("Missing screenshots:");
  for (const m of missing) {
    console.error("  - " + m.design + "/" + m.screen + " (" + m.dir + ")");
  }
  console.error("Run capture first, e.g.: node docs/design/mocks/home/tools/capture.mjs --all");
  process.exit(1);
}

for (const design of designs) {
  if (design.screens.length === 0) {
    console.error("✗ design '" + design.id + "' has no screenshots");
    process.exit(1);
  }
}

const manifest = {
  title: "Home replacement mockups",
  description: "480x800 e-ink home-replacement proposal for the Xteink X4 Pro",
  designs
};
fs.mkdirSync(showcaseDir, { recursive: true });
fs.writeFileSync(path.join(showcaseDir, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");

// Data embedded in the gallery script keeps every screenshot as a complete
// absolute local path, both in <img src> and in quoted script strings.
const galleryData = designs.map((d) => ({
  id: d.id,
  title: d.title,
  author: d.author,
  notes: d.notes,
  screens: d.screens.map((s) => ({
    id: s.id,
    label: s.label,
    description: s.description,
    src: s.absolute
  }))
}));

const activeLine = designs.length === 1
  ? "Active proposal: " + designs[0].title
  : designs.length + " active proposals";
const designTabs = designs.map((d, i) =>
  '    <button type="button" class="dtab' + (i === 0 ? " is-active" : "") +
  '" role="tab" aria-selected="' + (i === 0 ? "true" : "false") +
  '" data-design="' + escHtml(d.id) + '">' + escHtml(d.title) + "</button>"
).join("\n");

const panels = designs.map((d, i) => {
  const firstScreen = d.screens.find((s) => s.id === "home") || d.screens[0];
  const screenTabs = d.screens.map((s) =>
    '        <button type="button" class="stab' + (s.id === firstScreen.id ? " is-active" : "") +
    '" data-screen="' + escHtml(s.id) + '">' + escHtml(s.label) + "</button>"
  ).join("\n");
  return [
    '      <section class="panel" data-panel="' + escHtml(d.id) + '"' + (i === 0 ? "" : " hidden") + ">",
    '        <div class="panel-head">',
    '          <div>',
    '            <h2>' + escHtml(d.title) + "</h2>",
    '            <div class="meta">' + (d.author ? escHtml(d.author) + " · " : "") + d.screens.length + " screen" + (d.screens.length === 1 ? "" : "s") + "</div>",
    "          </div>",
    d.notes ? '          <p class="notes">' + escHtml(d.notes) + "</p>" : "",
    "        </div>",
    '        <div class="screen-tabs" role="group" aria-label="Screens">',
    screenTabs,
    "        </div>",
    '        <figure class="stage">',
    '          <img data-shot="' + escHtml(d.id) + '" src="' + escHtml(firstScreen.absolute) + '" width="' + firstScreen.width + '" height="' + firstScreen.height + '" alt="' + escHtml(d.title + " — " + firstScreen.label) + '">',
    '          <figcaption data-caption="' + escHtml(d.id) + '"><strong>' + escHtml(firstScreen.label) + "</strong>" + (firstScreen.description ? " — " + escHtml(firstScreen.description) : "") + "</figcaption>",
    "        </figure>",
    "      </section>"
  ].filter(Boolean).join("\n");
}).join("\n");

const html = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Home replacement mockups — gallery</title>
<style>
  :root {
    --ink: #111;
    --paper: #fff;
    --line: #d8d8d2;
    --muted: #5b5b55;
    --bg: #f3f3ef;
    --font: "Inter", "Segoe UI", system-ui, -apple-system, "Helvetica Neue", Arial, sans-serif;
  }
  * { box-sizing: border-box; }
  [hidden] { display: none !important; }
  html, body { margin: 0; padding: 0; background: var(--bg); color: var(--ink); font-family: var(--font); }
  .gallery { max-width: 860px; margin: 0 auto; padding: 18px 14px 24px; display: flex; flex-direction: column; gap: 14px; }
  header h1 { margin: 0 0 4px; font-size: 1.25rem; letter-spacing: -0.01em; }
  header p { margin: 0; color: var(--muted); font-size: 0.86rem; line-height: 1.35; }
  .design-tabs { display: flex; flex-wrap: wrap; gap: 8px; }
  .dtab {
    border: 1.5px solid #111; border-radius: 999px; background: #fff; color: #111;
    padding: 7px 13px; font: inherit; font-size: 0.83rem; font-weight: 700; cursor: pointer;
  }
  .dtab.is-active { background: #000; color: #fff; }
  .dtab .tag { font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.06em; opacity: 0.75; margin-left: 3px; }
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .panel-head { display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: 8px 20px; }
  .panel-head h2 { margin: 0 0 2px; font-size: 1.05rem; }
  .counts { margin-top: 2px; color: var(--ink); font-weight: 700; }
  .meta { color: var(--muted); font-size: 0.78rem; }
  .notes { margin: 0; max-width: 520px; color: #333; font-size: 0.82rem; line-height: 1.4; }
  .screen-tabs { display: flex; flex-wrap: wrap; gap: 6px; }
  .stab {
    border: 1.5px solid #111; border-radius: 12px; background: #fff; color: #111;
    padding: 6px 11px; font: inherit; font-size: 0.78rem; font-weight: 700; cursor: pointer;
  }
  .stab.is-active { background: #000; color: #fff; }
  .stage {
    margin: 0; display: flex; flex-direction: column; align-items: center; gap: 10px;
    background: #fff; border: 1.5px solid var(--line); border-radius: 18px; padding: 16px 12px 14px;
  }
  .stage img { display: block; width: auto; height: auto; max-width: min(100%, 310px); border: 3px solid #111; border-radius: 16px; background: #fff; }
  .stage figcaption { max-width: 480px; text-align: center; font-size: 0.78rem; line-height: 1.35; color: var(--muted); }
  .stage figcaption strong { color: #111; }
  code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.85em; }
</style>
</head>
<body>
  <div class="gallery">
    <header>
      <h1>Home replacement mockups</h1>
      <p>480×800 e-ink home-replacement mockups · fabricated books and stats · generated by <code>docs/design/mocks/home/tools/showcase.mjs</code></p>
      <p class="counts">${escHtml(activeLine)}</p>
    </header>
    <div class="design-tabs" role="tablist" aria-label="Designs">
${designTabs}
    </div>
${panels}
  </div>
  <script>
    (function () {
      var DATA = ${JSON.stringify(galleryData, null, 2)};
      function activateDesign(id) {
        document.querySelectorAll(".dtab").forEach(function (t) {
          var on = t.getAttribute("data-design") === id;
          t.classList.toggle("is-active", on);
          t.setAttribute("aria-selected", on ? "true" : "false");
        });
        document.querySelectorAll(".panel").forEach(function (p) {
          p.hidden = p.getAttribute("data-panel") !== id;
        });
      }
      function activateScreen(designId, screenId) {
        var design = DATA.filter(function (d) { return d.id === designId; })[0];
        if (!design) return;
        var screen = design.screens.filter(function (s) { return s.id === screenId; })[0];
        if (!screen) return;
        var panel = document.querySelector('.panel[data-panel="' + designId + '"]');
        panel.querySelectorAll(".stab").forEach(function (b) {
          b.classList.toggle("is-active", b.getAttribute("data-screen") === screenId);
        });
        var img = panel.querySelector("[data-shot]");
        img.src = screen.src;
        img.alt = design.title + " — " + screen.label;
        var cap = panel.querySelector("[data-caption]");
        cap.innerHTML = "";
        var strong = document.createElement("strong");
        strong.textContent = screen.label;
        cap.appendChild(strong);
        if (screen.description) cap.appendChild(document.createTextNode(" — " + screen.description));
      }
      document.addEventListener("click", function (ev) {
        var dtab = ev.target.closest(".dtab");
        if (dtab) { activateDesign(dtab.getAttribute("data-design")); return; }
        var stab = ev.target.closest(".stab");
        if (stab) {
          var panel = stab.closest(".panel");
          activateScreen(panel.getAttribute("data-panel"), stab.getAttribute("data-screen"));
        }
      });
    })();
  </script>
</body>
</html>
`;

fs.writeFileSync(path.join(showcaseDir, "gallery.html"), html);
console.log("Gallery:  " + path.relative(process.cwd(), path.join(showcaseDir, "gallery.html")));
console.log("Manifest: " + path.relative(process.cwd(), path.join(showcaseDir, "manifest.json")));
console.log("Designs:  " + designs.map((d) => d.id + " (" + d.screens.length + ")").join(", "));

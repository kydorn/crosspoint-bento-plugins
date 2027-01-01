#!/usr/bin/env node
// Validate every declared screen and screenshot it at 480x800 (1x) or
// 960x1600 (2x default) into <design>/screenshots/<screen>.png.
//
// Usage:
//   node docs/design/mocks/home/tools/capture.mjs docs/design/mocks/home/designs/<id> [--scale 2]
//   node docs/design/mocks/home/tools/capture.mjs --all [--scale 2]
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { launchBrowser, findChrome, pngSize, SCREEN_W, SCREEN_H } from "./browser.mjs";
import {
  loadDesign,
  screenUrl,
  VALIDATE_EXPR,
  collectScreenProblems,
  checkManifestAgainstDom,
  fixtureProblems
} from "./validate.mjs";

const toolsDir = path.dirname(fileURLToPath(import.meta.url));
const mocksRoot = path.resolve(toolsDir, "..");
const repoRoot = path.resolve(toolsDir, "../../..");

function usage() {
  console.error("Usage: node docs/design/mocks/home/tools/capture.mjs <design-folder> [--scale 1|2|3] | --all [--scale 1|2|3]");
  process.exit(2);
}

function parseArgs(argv) {
  const args = argv.slice(2);
  let scale = 2;
  let all = false;
  const positional = [];
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a === "--all") all = true;
    else if (a === "--scale") {
      const v = Number(args[++i]);
      if (![1, 2, 3].includes(v)) usage();
      scale = v;
    } else if (a.startsWith("--scale=")) {
      const v = Number(a.split("=")[1]);
      if (![1, 2, 3].includes(v)) usage();
      scale = v;
    } else if (a === "--help" || a === "-h") usage();
    else if (a.startsWith("-")) usage();
    else positional.push(a);
  }
  return { scale, all, positional };
}

function designDirs(parsed) {
  if (parsed.all) {
    const dirs = [];
    if (fs.existsSync(path.join(mocksRoot, "starter", "design.json"))) {
      dirs.push(path.join(mocksRoot, "starter"));
    }
    const designsDir = path.join(mocksRoot, "designs");
    if (fs.existsSync(designsDir)) {
      for (const entry of fs.readdirSync(designsDir, { withFileTypes: true })) {
        if (!entry.isDirectory()) continue;
        const dir = path.join(designsDir, entry.name);
        if (fs.existsSync(path.join(dir, "design.json"))) dirs.push(dir);
      }
    }
    return dirs;
  }
  if (parsed.positional.length) return parsed.positional;
  if (fs.existsSync(path.join(process.cwd(), "design.json"))) return [process.cwd()];
  usage();
}

const parsed = parseArgs(process.argv);
const dirs = designDirs(parsed);
if (dirs.length === 0) {
  console.log("No designs found.");
  process.exit(0);
}

let failures = 0;
const designs = [];
for (const dir of dirs) {
  try {
    designs.push(loadDesign(dir));
  } catch (err) {
    failures++;
    console.error("✗ " + err.message);
  }
}

if (designs.length > 0) {
  let browser;
  try {
    const info = findChrome();
    browser = await launchBrowser({ repoRoot });
    console.log("Browser: " + browser.browserName + (browser.browserName !== info.name ? " (" + info.name + ")" : ""));
    const page = browser.page;
    const expectedW = SCREEN_W * parsed.scale;
    const expectedH = SCREEN_H * parsed.scale;

    for (const design of designs) {
      await page.setViewport(SCREEN_W, SCREEN_H, parsed.scale);
      const shotsDir = path.join(design.dir, "screenshots");
      fs.mkdirSync(shotsDir, { recursive: true });
      let designFailures = 0;
      let domScreens = null;
      let saved = 0;

      console.log("Design: " + design.id + " — " + design.title + " (" + path.relative(process.cwd(), design.dir) + ")");
      for (const p of fixtureProblems) {
        designFailures++;
        console.error("  ✗ fixtures: " + p);
      }

      for (const screen of design.screens) {
        let problems = [];
        let result = null;
        try {
          await page.navigate(screenUrl(design, screen.id, true));
          const consoleErrors = page.takeErrors();
          try {
            result = await page.evaluate(VALIDATE_EXPR);
          } catch (err) {
            problems.push(err.message);
          }
          if (result && result.screens && !domScreens) domScreens = result.screens;
          problems = collectScreenProblems(screen, result, consoleErrors).concat(problems);
        } catch (err) {
          problems.push(err.message);
        }

        if (problems.length === 0) {
          try {
            const png = await page.screenshot();
            const size = pngSize(png);
            if (!size || size.width !== expectedW || size.height !== expectedH) {
              problems.push(
                "screenshot is " + (size ? size.width + "x" + size.height : "not a PNG") +
                ", expected " + expectedW + "x" + expectedH
              );
            } else {
              fs.writeFileSync(path.join(shotsDir, screen.id + ".png"), png);
              saved++;
              console.log(
                "  ✓ " + screen.id + " → screenshots/" + screen.id + ".png (" + size.width + "x" + size.height + ")"
              );
            }
          } catch (err) {
            problems.push("screenshot failed: " + err.message);
          }
        }

        if (problems.length > 0) {
          designFailures += problems.length;
          console.error("  ✗ " + screen.id + " (" + screen.label + ")");
          problems.forEach((p) => console.error("      - " + p));
        }
      }

      if (!domScreens) {
        designFailures++;
        console.error("  ✗ manifest: could not read window.HomeMocker.screens()");
      } else {
        const manifestProblems = checkManifestAgainstDom(design, domScreens);
        for (const p of manifestProblems) {
          designFailures++;
          console.error("  ✗ manifest: " + p);
        }
      }

      if (designFailures > 0) {
        failures += designFailures;
        console.error("FAILED: " + design.id + " has " + designFailures + " problem(s); saved " + saved + " clean screenshot(s).");
      } else {
        console.log("OK: " + design.id + " captured " + saved + " screen(s) at " + expectedW + "x" + expectedH + ".");
      }
    }
  } catch (err) {
    failures++;
    console.error("Browser error: " + err.message);
  } finally {
    if (browser) await browser.close();
  }
}

process.exit(failures > 0 ? 1 : 0);

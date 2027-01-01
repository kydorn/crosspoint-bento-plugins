#!/usr/bin/env node
// Validate a design folder: manifest/DOM screens, console errors, overflow
// past 480x800 and touch targets under 56px. Does not write screenshots.
//
// Usage:
//   node docs/design/mocks/home/tools/check.mjs docs/design/mocks/home/designs/<id>
//   node docs/design/mocks/home/tools/check.mjs --all
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { launchBrowser, findChrome } from "./browser.mjs";
import { loadDesign, validateDesign, reportDesignValidation } from "./validate.mjs";

const toolsDir = path.dirname(fileURLToPath(import.meta.url));
const mocksRoot = path.resolve(toolsDir, "..");
const repoRoot = path.resolve(toolsDir, "../../..");

function usage() {
  console.error("Usage: node docs/design/mocks/home/tools/check.mjs <design-folder> | --all");
  process.exit(2);
}

function designDirsFromArgs(argv) {
  const args = argv.slice(2);
  if (args.includes("--all")) {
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
  const dirs = args.filter((a) => !a.startsWith("-"));
  if (dirs.length > 0) return dirs;
  if (fs.existsSync(path.join(process.cwd(), "design.json"))) return [process.cwd()];
  usage();
}

const dirs = designDirsFromArgs(process.argv);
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
    for (const design of designs) {
      try {
        const validation = await validateDesign(browser, design);
        failures += reportDesignValidation(design, validation);
      } catch (err) {
        failures++;
        console.error("✗ " + design.id + ": " + err.message);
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

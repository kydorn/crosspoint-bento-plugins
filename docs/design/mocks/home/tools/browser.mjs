// Minimal headless-Chrome driver over the DevTools protocol.
// No npm dependencies: uses Node's built-in fetch + WebSocket (Node >= 22).
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";

export const SCREEN_W = 480;
export const SCREEN_H = 800;

export function findChrome() {
  const envBin = process.env.HOME_MOCK_CHROME || process.env.CHROME_BIN || process.env.CHROME;
  if (envBin) {
    if (fs.existsSync(envBin)) return { kind: "native", bin: envBin, name: envBin };
    return { kind: "native", bin: envBin, name: envBin };
  }
  const names = ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "chrome"];
  const dirs = (process.env.PATH || "").split(path.delimiter).filter(Boolean);
  for (const name of names) {
    for (const dir of dirs) {
      const candidate = path.join(dir, name);
      try {
        fs.accessSync(candidate, fs.constants.X_OK);
        if (fs.statSync(candidate).isFile()) return { kind: "native", bin: candidate, name };
      } catch {}
    }
  }
  const flatpaks = ["com.google.Chrome", "org.chromium.Chromium"];
  for (const appId of flatpaks) {
    try {
      execFileSync("flatpak", ["info", appId], { stdio: "ignore" });
      return { kind: "flatpak", id: appId, bin: "flatpak", name: "flatpak:" + appId };
    } catch {}
  }
  throw new Error(
    "No Chromium/Chrome found. Set HOME_MOCK_CHROME=/path/to/chrome (or install Chrome/Chromium)."
  );
}

function freePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on("error", reject);
    srv.listen(0, "127.0.0.1", () => {
      const port = srv.address().port;
      srv.close(() => resolve(port));
    });
  });
}

function tmpRoot() {
  const preferred = "/tmp/opencode";
  try {
    fs.mkdirSync(preferred, { recursive: true });
    return preferred;
  } catch {
    return os.tmpdir();
  }
}

class CDP {
  constructor(ws) {
    this.ws = ws;
    this.nextId = 1;
    this.pending = new Map();
    this.handlers = new Map();
    ws.addEventListener("message", (ev) => {
      let msg;
      try {
        msg = JSON.parse(typeof ev.data === "string" ? ev.data : String(ev.data));
      } catch {
        return;
      }
      if (msg.id) {
        const p = this.pending.get(msg.id);
        if (!p) return;
        this.pending.delete(msg.id);
        if (msg.error) p.reject(new Error(msg.error.message || JSON.stringify(msg.error)));
        else p.resolve(msg.result || {});
      } else if (msg.method) {
        const list = this.handlers.get(msg.method) || [];
        for (const fn of list) fn(msg.params || {});
      }
    });
    ws.addEventListener("close", () => {
      for (const p of this.pending.values()) p.reject(new Error("CDP connection closed"));
      this.pending.clear();
    });
  }

  static connect(wsUrl, timeoutMs = 15000) {
    return new Promise((resolve, reject) => {
      const ws = new WebSocket(wsUrl);
      const timer = setTimeout(() => {
        try { ws.close(); } catch {}
        reject(new Error("Timed out connecting to Chrome DevTools"));
      }, timeoutMs);
      ws.addEventListener("open", () => {
        clearTimeout(timer);
        resolve(new CDP(ws));
      });
      ws.addEventListener("error", () => {
        clearTimeout(timer);
        reject(new Error("Failed to connect to Chrome DevTools at " + wsUrl));
      });
    });
  }

  on(method, fn) {
    if (!this.handlers.has(method)) this.handlers.set(method, []);
    this.handlers.get(method).push(fn);
  }

  send(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      try {
        this.ws.send(JSON.stringify({ id, method, params }));
      } catch (err) {
        this.pending.delete(id);
        reject(err);
      }
    });
  }

  close() {
    try { this.ws.close(); } catch {}
  }
}

async function waitForEndpoint(port, child, getStderr, timeoutMs = 30000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (child.exitCode !== null) {
      throw new Error("Chrome exited early (code " + child.exitCode + ").\n" + getStderr().slice(-2000));
    }
    try {
      const res = await fetch("http://127.0.0.1:" + port + "/json/version");
      if (res.ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error("Chrome DevTools endpoint did not appear on port " + port + ".\n" + getStderr().slice(-2000));
}

async function fetchPageTarget(port) {
  for (let attempt = 0; attempt < 20; attempt++) {
    try {
      let res = await fetch("http://127.0.0.1:" + port + "/json/list");
      let list = await res.json();
      const page = list.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
      if (page) return page;
      await fetch("http://127.0.0.1:" + port + "/json/new?about:blank", { method: "PUT" });
      res = await fetch("http://127.0.0.1:" + port + "/json/list");
      list = await res.json();
      const created = list.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
      if (created) return created;
    } catch {}
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error("Chrome has no page target");
}

export async function launchBrowser({ repoRoot }) {
  const chrome = findChrome();
  const root = fs.realpathSync(repoRoot);
  const profileDir = fs.mkdtempSync(path.join(tmpRoot(), "home-mocker-chrome-"));
  const port = await freePort();

  const flags = [
    "--headless=new",
    "--no-sandbox",
    "--disable-gpu",
    "--disable-dev-shm-usage",
    "--hide-scrollbars",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-extensions",
    "--disable-background-networking",
    "--disable-sync",
    "--disable-translate",
    "--metrics-recording-only",
    "--force-color-profile=srgb",
    "--window-size=" + SCREEN_W + "," + SCREEN_H,
    "--remote-debugging-port=" + port,
    "--user-data-dir=" + profileDir,
    "about:blank"
  ];

  let cmd;
  let args;
  if (chrome.kind === "flatpak") {
    cmd = "flatpak";
    args = [
      "run",
      "--filesystem=" + root,
      "--filesystem=" + profileDir,
      "--filesystem=" + tmpRoot(),
      chrome.id,
      ...flags
    ];
  } else {
    cmd = chrome.bin;
    args = flags;
  }

  const child = spawn(cmd, args, { stdio: ["ignore", "ignore", "pipe"] });
  let stderr = "";
  child.stderr.on("data", (d) => {
    stderr += d.toString();
    if (stderr.length > 20000) stderr = stderr.slice(-10000);
  });

  let cdp;
  let page;
  let closed = false;

  async function cleanup() {
    if (closed) return;
    closed = true;
    try { await Promise.race([cdp?.send("Browser.close"), new Promise((r) => setTimeout(r, 1000))]); } catch {}
    cdp?.close();
    await new Promise((resolve) => {
      if (child.exitCode !== null) return resolve();
      const timer = setTimeout(() => {
        try { child.kill("SIGTERM"); } catch {}
        setTimeout(() => {
          try { child.kill("SIGKILL"); } catch {}
          resolve();
        }, 1200);
      }, 1500);
      child.once("exit", () => { clearTimeout(timer); resolve(); });
    });
    try { fs.rmSync(profileDir, { recursive: true, force: true }); } catch {}
  }

  try {
    await waitForEndpoint(port, child, () => stderr);
    const target = await fetchPageTarget(port);
    cdp = await CDP.connect(target.webSocketDebuggerUrl);

    await cdp.send("Page.enable");
    await cdp.send("Runtime.enable");
    await cdp.send("Log.enable");
    await cdp.send("Network.enable");

    const consoleErrors = [];
    let expectedNavigations = 0;
    let loadWaiters = [];

    cdp.on("Runtime.exceptionThrown", (p) => {
      const d = p.exceptionDetails || {};
      const text = (d.exception && (d.exception.description || d.exception.value)) || d.text || "Uncaught exception";
      consoleErrors.push("exception: " + text);
    });
    cdp.on("Runtime.consoleAPICalled", (p) => {
      if (p.type !== "error" && p.type !== "assert") return;
      const text = (p.args || [])
        .map((a) => (a.value !== undefined ? String(a.value) : a.description || a.type || ""))
        .join(" ")
        .trim();
      consoleErrors.push("console." + p.type + ": " + text);
    });
    cdp.on("Log.entryAdded", (p) => {
      const e = p.entry || {};
      if (e.level !== "error") return;
      // Browser-level noise is not a page error.
      if (e.source === "deprecation" || e.source === "violation") return;
      consoleErrors.push("log: " + e.text + (e.url ? " (" + e.url + ")" : ""));
    });
    cdp.on("Network.loadingFailed", (p) => {
      if (p.canceled) return;
      consoleErrors.push("network: " + (p.errorText || "failed") + (p.requestId ? " [" + p.requestId + "]" : ""));
    });
    cdp.on("Page.loadEventFired", () => {
      const waiters = loadWaiters;
      loadWaiters = [];
      waiters.forEach((w) => w());
    });

    page = {
      async setViewport(width, height, scale = 1) {
        await cdp.send("Emulation.setDeviceMetricsOverride", {
          width,
          height,
          deviceScaleFactor: scale,
          mobile: false,
          screenWidth: width,
          screenHeight: height
        });
      },
      async navigate(url) {
        consoleErrors.length = 0;
        const loaded = new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("Timed out waiting for page load: " + url)), 15000);
          loadWaiters.push(() => { clearTimeout(timer); resolve(); });
        });
        const nav = await cdp.send("Page.navigate", { url });
        if (nav.errorText) throw new Error("Navigation failed (" + nav.errorText + "): " + url);
        await loaded;
        await page.evaluate(
          "new Promise(function(r){ requestAnimationFrame(function(){ requestAnimationFrame(function(){ setTimeout(r, 60); }); }); })",
          { awaitPromise: true }
        );
      },
      async evaluate(expression, opts = {}) {
        const res = await cdp.send("Runtime.evaluate", {
          expression,
          returnByValue: true,
          awaitPromise: opts.awaitPromise !== false
        });
        if (res.exceptionDetails) {
          const d = res.exceptionDetails;
          throw new Error("Page evaluate failed: " + ((d.exception && d.exception.description) || d.text || "unknown"));
        }
        return res.result ? res.result.value : undefined;
      },
      async screenshot() {
        const res = await cdp.send("Page.captureScreenshot", {
          format: "png",
          fromSurface: true,
          captureBeyondViewport: false
        });
        return Buffer.from(res.data, "base64");
      },
      takeErrors() {
        const out = Array.from(new Set(consoleErrors));
        consoleErrors.length = 0;
        return out;
      },
      peekErrors() {
        return Array.from(new Set(consoleErrors));
      }
    };

    return {
      browserName: chrome.name,
      page,
      async close() { await cleanup(); },
      stderrTail() { return stderr.slice(-2000); }
    };
  } catch (err) {
    await cleanup();
    throw err;
  }
}

export function pngSize(buffer) {
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  for (let i = 0; i < sig.length; i++) {
    if (buffer[i] !== sig[i]) return null;
  }
  return { width: buffer.readUInt32BE(16), height: buffer.readUInt32BE(20) };
}

export function pathToFileUrl(p) {
  return "file://" + encodeURI(p).replace(/#/g, "%23").replace(/\?/g, "%3F");
}

/*
 * Web novels (Royal Road, Scribble Hub, AO3, Pawchive) \u2192 EPUB plugin for CrossPoint Reader (SD-card plugin, browser side).
 *
 * How it works
 *  - The X4 downloads each page to the SD card (api.fetchToSd; no CORS,
 *    no 32 KB relay cap), then this page reads it back over /download and parses it.
 *  - All the heavy work (HTML cleanup, zipping) runs here in the phone/computer browser.
 *  - The EPUB itself carries the list of chapters it contains (META-INF/royalroad.json),
 *    so an update only downloads chapters that are missing and rebuilds the book.
 *
 * Install: copy manifest.json and plugin.js into /plugins/webnovel-reloaded/ on the SD card
 * (or use the combined Web Novel Reloaded plugin folder with the native app).
 */
(function () {
  "use strict";

  const RR = "https://www.royalroad.com";
  const SH = "https://www.scribblehub.com";
  const ROOT = "/.webnovels";           // library.json, config.json and scratch files
  const OLD_ROOT = "/RoyalRoad";        // 0.7.3 and earlier: library.json and Royal Road books
  const SH_ROOT = "/ScribbleHub";       // legacy Scribble Hub books
  const SH_DELAY_MS = 7500;             // Scribble Hub asks for slow, spaced-out requests
  const AO = "https://archiveofourown.org";
  const AO_ROOT = "/AO3";               // legacy Archive of Our Own works
  const AO_DELAY_MS = 3000;             // AO3 rate-limits busy clients
  const PW = "https://pawchive.pw";
  const PW_API = PW + "/api/v1";        // Pawchive's API (a public archive of creator posts)
  const PW_ROOT = "/Pawchive";          // legacy Pawchive books
  const PW_DELAY_MS = 1500;             // pause between books when checking all
  const PW_API_DELAY_MS = 150;          // Pawchive asks for gentle API pacing
  const PW_IMAGE_DELAY_MS = 1000;       // ...and slower image fetches
  const CAN_GZIP = typeof DecompressionStream !== "undefined";
  const TMP = ROOT + "/tmp";            // scratch files, deleted after each job
  const COVERS_DIR = ROOT + "/covers";  // small card thumbnails (the EPUB keeps the full cover)
  const LIB_FILE = "library.json";
  const CONFIG_FILE = "config.json";
  const AUTHORS_FILE = "authors.json";
  const DEFAULT_DOWNLOAD_DIR = "/Books";
  const DELAY_MS = 1200;                // pause between chapter requests (be polite)
  const CHECKPOINT_EVERY = 50;          // save a partial EPUB every N new chapters
  const RETRY_SCALE = 1;                // 1 = real waits after a refused request (tests set 0)
  const HEADERS = {
    "User-Agent":
      "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Mobile Safari/537.36",
    Accept: "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    "Accept-Language": "en-US,en;q=0.9",
  };
  // Honest identity, used for a site that puts its "not a bot" check in front of browser-like visitors
  const PLAIN_UA = "CrossPoint-WebNovelReloaded/0.7.11 (e-reader plugin)";
  const plainUa = {}; // site -> true once its check was met with the browser user agent
  const STATUSES = ["ONGOING", "COMPLETED", "HIATUS", "STUB", "DROPPED", "INACTIVE"];

  // ---------------------------------------------------------------- small helpers
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const txt = (el) => (el ? el.textContent.replace(/\s+/g, " ").trim() : "");
  const num = (m) => (m ? parseInt(m[1].replace(/,/g, ""), 10) : null);
  const abs = (href) => (!href ? "" : href.startsWith("http") ? href : RR + (href.startsWith("/") ? "" : "/") + href);
  const BAD_XML = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\uFFFE\uFFFF]/g;
  const esc = (s) =>
    String(s == null ? "" : s)
      .replace(BAD_XML, "")
      .replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  // A series volume the Library app can parse (plain decimal, at most three
  // fractional digits, |whole| <= 1,000,000); empty clears the override.
  const seriesNumberText = (value) => {
    const s = String(value == null ? "" : value).trim();
    if (!s) return null;
    if (!/^[+-]?(?:\d+(?:\.\d{0,3})?|\.\d{1,3})$/.test(s)) return null;
    const n = Number(s);
    if (!Number.isFinite(n) || Math.abs(Math.trunc(n)) > 1_000_000) return null;
    return s.replace(/^\+/, "");
  };
  const seriesMetaTags = (series, seriesNumber) => {
    const name = String(series == null ? "" : series).trim();
    if (!name) return "";
    const n = seriesNumberText(seriesNumber);
    return '<meta name="calibre:series" content="' + esc(name) + '"/>' +
      (n == null ? "" : '<meta name="calibre:series_index" content="' + esc(n) + '"/>');
  };
  const safeName = (s) =>
    String(s || "Untitled").replace(/[\\/:*?"<>|\u0000-\u001F]/g, "").replace(/\s+/g, " ").trim().slice(0, 80) ||
    "Untitled";
  // A download folder is one plain path under the card root; empty means the default.
  const validDownloadDir = (p) => {
    const v = String(p == null ? "" : p).trim();
    if (!v) return DEFAULT_DOWNLOAD_DIR;
    if (!/^\/[A-Za-z0-9 _.-]+(?:\/[A-Za-z0-9 _.-]+)*$/.test(v)) return null;
    if (v.split("/").some((seg) => seg === "." || seg === ".." || seg.startsWith("."))) return null;
    return v.replace(/\/+$/, "");
  };
  const thumbName = (id) => String(id).replace(/[^\w.-]/g, "_") + ".jpg";
  const sourceOf = (url) => (/scribblehub\.com/i.test(url || "") ? "sh" : /archiveofourown\.org|ao3\.org/i.test(url || "") ? "ao"
    : /pawchive\.pw/i.test(url || "") ? "pw" : "rr");
  const SOURCES = { rr: { name: "Royal Road", dir: OLD_ROOT, delay: DELAY_MS }, sh: { name: "Scribble Hub", dir: SH_ROOT, delay: SH_DELAY_MS },
    ao: { name: "AO3", dir: AO_ROOT, delay: AO_DELAY_MS }, pw: { name: "Pawchive", dir: PW_ROOT, delay: PW_DELAY_MS } };
  const fictionId = (url) => {
    if (sourceOf(url) === "pw") { const p = pwParts(url); return p ? "pw-" + p.service + "-" + p.creator + "-" + hash(pwNorm(p.series)) : null; }
    if (sourceOf(url) === "sh") { const m = (url || "").match(/\/series\/(\d+)/); return m ? "sh-" + m[1] : null; }
    if (sourceOf(url) === "ao") { const m = (url || "").match(/\/works\/(\d+)/); return m ? "ao-" + m[1] : null; }
    return ((url || "").match(/\/fiction\/(\d+)/) || [])[1] || null;
  };
  const absFor = (base, href) => (!href ? "" : /^https?:/i.test(href) ? href : href.startsWith("//") ? "https:" + href : base + (href.startsWith("/") ? "" : "/") + href);
  // Scribble Hub's Cloudflare rules block list pages fetched without a Referer
  const shHeaders = (referer) => ({ Referer: referer || SH + "/", "Sec-Fetch-Dest": "document", "Sec-Fetch-Mode": "navigate", "Sec-Fetch-Site": "same-origin" });
  const pickStatus = (labels) => labels.find((l) => STATUSES.includes(l)) || "UNKNOWN";
  const nowIso = () => new Date().toISOString().replace(/\.\d{3}Z$/, "Z");

  // ---- Pawchive helpers (pure; the API calls live with the other site code)
  // A Pawchive book is one series of posts by one creator. The series name is read from the
  // post titles: "My Novel — Chapter 12" -> "My Novel". A title that is only a chapter
  // marker ("Chapter 12 : The End") has no series name: those posts are the creator's book.
  const pwNorm = (s) => String(s == null ? "" : s).toLowerCase().replace(/\s+/g, " ").trim();
  // "B6C72 - Broken, Unbowed": book 6 of a series that marks its chapters compactly. Only the
  // unambiguous B<digits>C<digits> shape counts (a word boundary before it, nothing after the
  // number but a delimiter), so a name that merely contains those letters is left alone.
  const pwCompact = (title) => String(title == null ? "" : title).match(/\bB\d+C(\d+)\b/);
  const pwSeriesOf = (title) => {
    const t = String(title || "").trim();
    const compact = pwCompact(t);
    if (compact) return compact[0].replace(/\d+$/, "");   // "B6C72" -> "B6C"
    let s = t.split(/\s*(?:#\s*)?\b(?:chapter|chap|ch|c|episode|ep|volume|vol|part|pt|no)[:.]?\s*\d/i)[0];
    // A bare number starts the chapter part of the title: "My Novel 12. The End" -> "My Novel".
    // A number that belongs to the name ("The 10,001 Player") is left alone.
    const n = s.match(/\d[\d.,:)]*/);
    if (n) {
      const after = s.slice(n.index + n[0].length).trim();
      if (/[.:]$/.test(n[0]) || !/^[A-Za-z]/.test(after)) {
        const cut = s.slice(0, n.index).replace(/[\s\-–—:;,·|\/([{]+$/, "").trim();
        s = cut.length > 1 ? cut : t;
      }
    }
    return s.replace(/[\s\-–—:;,·|\/([{]+$/, "").trim();
  };
  const hash = (s) => {
    let h = 0x811c9dc5;
    for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 0x01000193); }
    return (h >>> 0).toString(16).padStart(8, "0");
  };
  // The link of a Pawchive book: the creator's posts, filtered by the series name
  const pwParts = (url) => {
    const m = String(url || "").match(/pawchive\.pw\/api\/v1\/([a-z]+)\/user\/([\w.-]+)\?(.+)$/i);
    if (!m) return null;
    const q = new URLSearchParams(m[3]).get("q");
    return q == null ? null : { service: m[1], creator: m[2], series: q };
  };
  const pwCreator = (url) => {
    const m = String(url || "").match(/pawchive\.pw\/(?:api\/v1\/)?([a-z]+)\/user\/([\w.-]+)/i);
    return m ? { service: m[1], creator: m[2] } : null;
  };
  const pwBookUrl = (service, creator, series) =>
    PW_API + "/" + service + "/user/" + creator + "?q=" + encodeURIComponent(series);
  // Two edits are the same series: archives have titles like "Runebond" for "Runebound",
  // and one such post would otherwise become a book of its own. Swapped letters count as one.
  const editDistance = (a, b) => {
    const n = b.length;
    let prev2 = null, prev = Array.from({ length: n + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) {
      const cur = [i];
      for (let j = 1; j <= n; j++) {
        cur[j] = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
        if (prev2 && i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
          cur[j] = Math.min(cur[j], prev2[j - 2] + 1);
        }
      }
      prev2 = prev;
      prev = cur;
    }
    return prev[n];
  };
  const pwSameSeries = (a, b) => {
    const x = pwNorm(a), y = pwNorm(b);
    if (x === y) return true;
    const len = Math.max(x.length, y.length);
    if (Math.abs(x.length - y.length) > 4) return false;
    const d = editDistance(x, y);
    return d <= len * 0.1 || (d === 1 && len >= 4);   // a typo, not a different name
  };
  // The chapter title: the post title without the series name, however it was spelled there
  const pwChapterTitle = (title) => {
    const t = String(title || "").trim(), name = pwSeriesOf(t);
    const at = name ? t.toLowerCase().indexOf(name.toLowerCase()) : -1;
    if (at < 0) return t;
    let rest = t.slice(at + name.length).trim();
    const bracket = /^[\s\-–—:;,.]*[([{]/.test(rest);        // "Family(60)" keeps the number
    rest = rest.replace(/^[\s\-–—:;,.([{]+/, "");
    if (bracket) rest = rest.replace(/\s*[)\]}]\s*$/, "");
    return rest || t;
  };
  // The chapter number a title carries: "Chapter 921: Bad Idea" -> 921, "Ch. 5" -> 5,
  // "B6C72 - Broken, Unbowed" -> 72, else null
  const chapterNum = (title) => {
    const t = String(title == null ? "" : title);
    const compact = pwCompact(t);
    if (compact) return parseFloat(compact[1]);
    const m = t.match(/\bch(?:apter|ap)?\.?\s*#?\s*(\d+(?:\.\d+)?)/i);
    if (m) return parseFloat(m[1]);
    // A chapter title already stripped of its series can start with its number: "72 - Broken,
    // Unbowed", "670. The Final Fight". A bare word after a space ("27 Kasım ...") is not one.
    const lead = t.match(/^\s*(\d+(?:\.\d+)?)\s*(?:[-–—:.)\]]|$)/);
    return lead ? parseFloat(lead[1]) : null;
  };
  // The chapters a range picks. The numbers are the ones the site shows, not positions in the
  // list: a fiction whose earlier books were stubbed starts at chapter 719 and has gaps.
  function chaptersInRange(chapters, range) {
    if (!range) return chapters;
    const from = Math.max(1, range.from || 1), to = range.to || null;
    const nums = chapters.map((c) => chapterNum(c.title));
    if (nums.filter((n) => n != null).length * 2 < chapters.length) {
      return chapters.slice(from - 1, to ? Math.min(to, chapters.length) : chapters.length);
    }
    return chapters.filter((c, i) => {
      const n = nums[i];
      return n != null ? n >= from && (to == null || n <= to) : i + 1 >= from && (to == null || i + 1 <= to);
    });
  }
  // An update may stop at the first chapter the book already has only when the book covers the
  // range it was built from: its lowest chapter is at or below range.from, and, when the range has
  // a top, its highest is at or above range.to. Otherwise the range was lowered (or a hole sits
  // below the first chapter), and the update has to read further back to backfill.
  function updateCanStop(have, range) {
    if (!range) return true;                 // no-range books: newest first, stop at the first known
    if (!have || !have.size) return false;
    const nums = [...have.values()].map((c) => (c.num != null ? c.num : chapterNum(c.title))).filter((n) => n != null);
    if (!nums.length) return false;          // unnumbered titles: no safe place to stop
    const from = Math.max(1, range.from || 1);
    if (Math.min(...nums) > from || (range.to && Math.max(...nums) < range.to)) return false;
    // A hole below a set range end means the tail was not finished: read the series to fill it.
    if (range.to) {
      const haveNums = new Set(nums);
      for (let n = from; n <= range.to; n++) if (!haveNums.has(n)) return false;
    }
    return true;
  }
  // The book's order: the site's, with the chapters the author no longer lists kept between the
  // chapters they used to sit between (a stubbed book does not scramble the reader's copy).
  function bookOrder(chapters, have) {
    const online = new Set(chapters.map((c) => c.id));
    const after = new Map();
    let anchor = "";
    for (const c of have.values()) {
      if (online.has(c.id)) { anchor = c.id; continue; }
      if (!after.has(anchor)) after.set(anchor, []);
      after.get(anchor).push(c);
    }
    const out = (after.get("") || []).slice();
    for (const c of chapters) {
      if (!have.has(c.id)) continue;
      out.push(have.get(c.id));
      for (const off of after.get(c.id) || []) out.push(off);
    }
    return out;
  }
  // The series a creator's posts belong to, newest post first
  const pwGroups = (posts) => {
    const groups = new Map();
    for (const post of posts) {
      const series = pwSeriesOf(post.title);
      const key = post.service + "/" + post.user + "/" + pwNorm(series);
      let group = groups.get(key);
      if (!group) {
        for (const g of groups.values()) {
          if (g.service === post.service && g.creator === post.user && pwSameSeries(g.series, series)) { group = g; break; }
        }
      }
      if (!group) { group = { service: post.service, creator: post.user, series, posts: [] }; groups.set(key, group); }
      group.posts.push(post);
    }
    // The name most of the posts use: a typo in the newest one doesn't name the book
    for (const g of groups.values()) {
      const counts = new Map();
      for (const p of g.posts) { const n = pwSeriesOf(p.title); counts.set(n, (counts.get(n) || 0) + 1); }
      let best = g.series, bestN = 0;
      for (const [n, c] of counts) if (c > bestN) { best = n; bestN = c; }
      g.series = best;
    }
    return [...groups.values()];
  };

  // Pawchive's creator list is one big array; keep only what an author search needs.
  // Names are lowercased for a case-insensitive match; updated/favorited let the candidate list
  // rank and label creators. The same name can belong to several services.
  const authorsFromCreators = (json) => (Array.isArray(json) ? json : [])
    .filter((c) => c && c.name && c.id != null)
    .map((c) => ({ name: String(c.name).toLowerCase(), service: String(c.service || "patreon"), id: String(c.id),
      updated: Number(c.updated) || 0, favorited: Number(c.favorited) || 0 }));
  const authorMatches = (list, query, service, limit) => {
    const q = String(query == null ? "" : query).toLowerCase().trim();
    if (!q) return [];
    const want = service && service !== "any" ? String(service).toLowerCase() : null;
    const out = [];
    for (const a of list || []) {
      if (!a || !a.name || !a.name.includes(q)) continue;
      if (want && a.service !== want) continue;
      out.push(a);
      if (limit && out.length >= limit) break;
    }
    return out;
  };
  // Ambiguous names: exact first, then names starting with the query, then the rest; newest
  // updated first inside each rank.
  const authorCandidates = (list, query, limit) => {
    const q = String(query == null ? "" : query).toLowerCase().trim();
    if (!q) return [];
    const rank = (name) => name === q ? 0 : name.startsWith(q) ? 1 : 2;
    const out = (list || []).filter((a) => a && a.name && a.name.includes(q));
    out.sort((a, b) => rank(a.name) - rank(b.name) || (b.updated || 0) - (a.updated || 0));
    return limit ? out.slice(0, limit) : out;
  };
  // The on-card author index is a compact array per creator: [name, service, id, updated, favorited]
  const authorsToFile = (list, built) => ({
    built: built || "",
    creators: (list || []).map((a) => [a.name, a.service, a.id, a.updated || 0, a.favorited || 0]),
  });
  const authorsFromFile = (data) => (data && Array.isArray(data.creators) ? data.creators : [])
    .filter((r) => Array.isArray(r) && r[0] && r[2] != null)
    .map((r) => ({ name: String(r[0]).toLowerCase(), service: String(r[1] || "patreon"), id: String(r[2]),
      updated: Number(r[3]) || 0, favorited: Number(r[4]) || 0 }));

  // ---------------------------------------------------------------- device file access
  async function readSd(path, as) {
    const r = await fetch("/download?path=" + encodeURIComponent(path), { cache: "no-store" });
    if (!r.ok) return null;
    return as === "blob" ? r.blob() : r.text();
  }
  // A Pawchive JSON fetch can come back gzipped when asked; the reader writes the raw bytes to
  // the card, so decode them here before JSON.parse (or fall back to plain text).
  async function readMaybeGzip(path) {
    const blob = await readSd(path, "blob");
    if (!blob) return null;
    const bytes = new Uint8Array(await blob.arrayBuffer());
    if (bytes.length > 2 && bytes[0] === 0x1f && bytes[1] === 0x8b) {
      if (typeof DecompressionStream === "undefined") throw new Error("this browser can't decompress gzip");
      const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
      return new Response(stream).text();
    }
    return new TextDecoder().decode(bytes);
  }
  async function postForm(url, fields) {
    const r = await fetch(url, { method: "POST", body: new URLSearchParams(fields) });
    return { ok: r.ok, status: r.status, text: await r.text().catch(() => "") };
  }
  // The reader's /upload and /rename refuse to replace an existing file, so saving is:
  // upload as "<name>.new" -> delete the old file -> rename "<name>.new" to "<name>".
  // Send one file the way the reader's own File Manager does: WebSocket on port 81 in 4 KB
  // chunks with back-pressure (START:<name>:<size>:<dir> -> READY -> data -> DONE / ERROR:...).
  // The reader deletes a half-received file itself if the connection drops.
  const WS_CHUNK = 4096;
  function uploadWs(dir, name, blob) {
    return new Promise((resolve, reject) => {
      let ws;
      try { ws = new WebSocket("ws://" + location.hostname + ":" + ((parseInt(location.port, 10) || 80) + 1) + "/"); }
      catch (e) { const err = new Error("WebSocket unavailable"); err.noWs = true; return reject(err); }
      ws.binaryType = "arraybuffer";
      let opened = false, done = false;
      const fail = (msg) => { if (done) return; done = true; try { ws.close(); } catch (e) { /* ignore */ } reject(new Error(msg)); };
      const timer = setTimeout(() => { if (!opened) { const e = new Error("WebSocket didn't connect"); e.noWs = true; done = true; try { ws.close(); } catch (x) { /* ignore */ } reject(e); } }, 8000);
      ws.onopen = () => { opened = true; clearTimeout(timer); ws.send("START:" + name + ":" + blob.size + ":" + dir); };
      ws.onmessage = async (ev) => {
        const msg = String(ev.data);
        if (msg === "READY") {
          try {
            for (let off = 0; off < blob.size; off += WS_CHUNK) {
              while (ws.bufferedAmount > WS_CHUNK * 2 && ws.readyState === WebSocket.OPEN) await sleep(5);
              if (ws.readyState !== WebSocket.OPEN) return fail("connection closed while sending");
              ws.send(await blob.slice(off, off + WS_CHUNK).arrayBuffer());
            }
          } catch (e) { fail(e.message); }
        } else if (msg === "DONE") {
          done = true; try { ws.close(); } catch (e) { /* ignore */ } resolve();
        } else if (msg.startsWith("ERROR:")) {
          fail(msg.slice(6));
        }
      };
      ws.onerror = () => { if (!opened) { clearTimeout(timer); const e = new Error("WebSocket didn't connect"); e.noWs = true; if (!done) { done = true; reject(e); } } else fail("connection error while sending"); };
      ws.onclose = () => { clearTimeout(timer); if (!done) { if (!opened) { const e = new Error("WebSocket didn't connect"); e.noWs = true; done = true; reject(e); } else fail("connection closed before the reader confirmed"); } };
    });
  }
  async function uploadHttp(dir, name, blob) {
    const fd = new FormData();
    fd.append("file", blob, name);
    let r;
    try { r = await fetch("/upload?path=" + encodeURIComponent(dir), { method: "POST", body: fd }); }
    catch (e) { throw new Error("connection lost while sending (" + e.message + ")"); }
    if (!r.ok) {
      const why = await r.text().catch(() => "");
      throw new Error("HTTP " + r.status + (why ? ": " + why : ""));
    }
  }
  let wsWorks = true;
  async function uploadOnce(dir, name, blob) {
    if (wsWorks) {
      try { return await uploadWs(dir, name, blob); }
      catch (e) { if (!e.noWs) throw e; wsWorks = false; } // no WebSocket here: use HTTP from now on
    }
    return uploadHttp(dir, name, blob);
  }

  async function uploadSd(dir, name, blob) {
    const base = dir.replace(/\/+$/, "") + "/";
    const tmpName = name + ".new";
    for (let attempt = 1; ; attempt++) {
      await postForm("/delete", { path: base + tmpName }); // leftover from an interrupted save
      try { await uploadOnce(dir, tmpName, blob); break; }
      catch (e) {
        if (attempt >= 3) throw new Error("Saving " + name + " failed: " + e.message);
        await sleep(3000 * attempt); // give the reader a moment (e.g. "Upload already in progress")
      }
    }
    await postForm("/delete", { path: base + name }); // fine if it doesn't exist yet
    const mv = await postForm("/rename", { path: base + tmpName, name });
    if (!mv.ok) {
      throw new Error("Saved as " + tmpName + " but couldn't rename it (HTTP " + mv.status +
        (mv.text ? ": " + mv.text : "") + "). Rename it on the reader to keep it.");
    }
  }
  async function deleteSd(paths) {
    try {
      await fetch("/delete", { method: "POST", body: new URLSearchParams({ paths: JSON.stringify(paths) }) });
    } catch (e) { /* ignore */ }
  }
  let rootReady = null;
  // /.webnovels is a hidden folder: the reader's /mkdir refuses dot names, but its plugin-file
  // upload creates missing parents. Probe by reading a file back instead of trusting /mkdir's
  // status (the firmware answers 400/403 for dot names without creating anything).
  async function rootProbe(name) {
    try {
      const r = await fetch("/download?path=" + encodeURIComponent(ROOT + "/" + name), { cache: "no-store" });
      return r.ok;
    } catch (e) { return false; }
  }
  async function ensureRootBoot() {
    try {
      await fetch("/mkdir", { method: "POST", body: new URLSearchParams({ name: ROOT.slice(1), path: "/" }) });
    } catch (e) { /* probe decides */ }
    if (await rootProbe(CONFIG_FILE)) return;
    const probe = "root-check.txt";
    const fd = new FormData();
    fd.append("file", new Blob(["x"], { type: "text/plain" }), probe);
    const r = await fetch("/api/plugin-fs?path=" + encodeURIComponent(ROOT + "/" + probe) +
      "&plugin=webnovel-reloaded", { method: "POST", body: fd });
    if (!r.ok) throw new Error("couldn't create " + ROOT + " (" + await r.text().catch(() => "HTTP " + r.status) + ")");
    const ok = await rootProbe(probe);
    await deleteSd([ROOT + "/" + probe]);
    if (!ok) throw new Error("couldn't create " + ROOT);
  }
  async function ensureRoot(dir) {
    if (!rootReady) rootReady = ensureRootBoot();
    try { await rootReady; } catch (e) { rootReady = null; throw e; }
    if (!dir || dir === ROOT) return;
    let parent = "/";
    for (const part of dir.split("/").filter(Boolean)) {
      if (part === ROOT.slice(1) && parent === "/") { parent = ROOT; continue; }
      try { await fetch("/mkdir", { method: "POST", body: new URLSearchParams({ name: part, path: parent }) }); }
      catch (e) { /* already exists */ }
      parent = parent === "/" ? "/" + part : parent + "/" + part;
    }
  }

  let JSZipLib = null;
  function loadJSZip() {
    if (JSZipLib) return Promise.resolve(JSZipLib);
    if (window.JSZip) return Promise.resolve((JSZipLib = window.JSZip));
    return new Promise((resolve, reject) => {
      const s = document.createElement("script");
      s.src = "/js/jszip.min.js";
      s.onload = () => resolve((JSZipLib = window.JSZip));
      s.onerror = () => reject(new Error("Could not load JSZip from the device"));
      document.head.appendChild(s);
    });
  }

  // ---------------------------------------------------------------- plugin
  CrossPoint.registerPlugin(function (container, api) {
    // ---- Royal Road access, via the device
    // The reader downloads the URL to SD. This calls /api/fetch directly (same protocol as
    // api.fetchToSd) because the host helper reports every failure as "made no progress" and
    // hides the site's real answer, e.g. HTTP 429 (too many requests) or 403 (blocked).
    async function deviceFetch(url, dest, headers, onProgress) {
      const maxBytes = 2 * 1024 * 1024;
      let offset = 0;
      for (;;) {
        let r;
        try {
          r = await fetch("/api/fetch", { method: "POST", headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ plugin: api.name || "webnovel-reloaded", url, dest, headers, offset, maxBytes }) });
        } catch (e) { const err = new Error("lost connection to the reader"); err.retry = true; throw err; }
        let j = {};
        try { j = JSON.parse((await r.text()).trim() || "{}"); } catch (e) { j = {}; }
        const status = j.status;
        if (j.complete === false && Number.isFinite(j.bytes) && j.bytes > offset && !j.error) {
          offset = j.bytes;
          if (onProgress) onProgress(offset);
          continue;
        }
        if (!j.error && r.ok && (status == null || (status >= 200 && status < 300))) return j;
        const site = SOURCES[sourceOf(url)].name;
        let msg, retry = false, wait = 0;
        if (status === 429) { msg = site + " says too many requests (HTTP 429)"; retry = true; wait = 60000; }
        else if (status === 403) { msg = site + " refused the request (HTTP 403), probably its bot protection"; retry = true; wait = 30000; }
        else if (status === 503 || status === 502 || status === 504) { msg = site + " is busy (HTTP " + status + ")"; retry = true; wait = 20000; }
        else if (status === 404) msg = "page not found on " + site + " (HTTP 404)";
        else if (status > 0) msg = site + " answered HTTP " + status;
        else if (j.error === "transport failure" || status < 0) { msg = "the reader couldn't reach " + site + " (check its Wi\u2011Fi has internet)"; retry = true; wait = 10000; }
        else { msg = j.error || ("reader error " + r.status); retry = true; wait = 5000; }
        const err = new Error(msg); err.retry = retry; err.wait = wait; err.status = status;
        throw err;
      }
    }
    async function fetchToTmp(url, name, extra, onProgress) {
      const dest = TMP + "/" + name;
      await deleteSd([dest]); // never parse a stale copy if this download fails
      const headers = Object.assign({}, HEADERS, extra || {});
      for (let attempt = 1; ; attempt++) {
        try { await deviceFetch(url, dest, headers, onProgress); return dest; }
        catch (e) {
          if (!e.retry || attempt >= 3 || stopRequested) throw new Error(e.message + " \u2014 " + url);
          const secs = Math.round((e.wait || 5000) * attempt * RETRY_SCALE / 1000);
          log(e.message + "; waiting " + secs + " s and trying again\u2026");
          setStatus("Waiting " + secs + " s (" + e.message + ")\u2026");
          for (let t = 0; t < secs && !stopRequested; t++) await sleep(1000);
        }
      }
    }
    async function fetchDoc(url, extra) {
      if (!extra && sourceOf(url) === "sh") extra = shHeaders();
      const site = sourceOf(url);
      const withUa = () => (plainUa[site] ? Object.assign({}, extra || {}, { "User-Agent": PLAIN_UA }) : extra);
      let html = await readSd(await fetchToTmp(url, "page.html", withUa()));
      if (!html) throw new Error("Could not read the downloaded page \u2014 " + url);
      // "Making sure you're not a bot!" is Anubis, a proof-of-work check meant for browsers. It
      // normally only challenges browser-like user agents, so ask again once, honestly identified.
      const isBotCheck = (h) => /making sure you(?:'|&#39;|\u2019)?re not a bot/i.test(h) || /id=["']anubis_challenge["']|\/\.within\.website\//i.test(h);
      if (isBotCheck(html) && !plainUa[site]) {
        plainUa[site] = true;
        log(SOURCES[site].name + " asked for a \u201Cnot a bot\u201D check; asking again as the CrossPoint plugin\u2026");
        await sleep(SOURCES[site].delay);
        html = await readSd(await fetchToTmp(url, "page.html", withUa()));
        if (!html) throw new Error("Could not read the downloaded page \u2014 " + url);
      }
      if (isBotCheck(html)) {
        await saveDebug(html);
        throw new Error(SOURCES[site].name + " is showing a \u201Cmaking sure you're not a bot\u201D check that only a full web browser can pass, " +
          "so the reader can't get through right now. Try again later.");
      }
      const doc = new DOMParser().parseFromString(html, "text/html");
      // Normal Royal Road pages also load Cloudflare's challenge-platform script, so only a
      // real interstitial counts: its title, or its challenge form with none of the page content.
      const title = txt(doc.querySelector("title"));
      const hasContent = doc.querySelector(".fiction-list-item, .fic-title, .fic-header, .chapter-content, div.chapter-inner, .fiction-title, #chapters, " +
        ".fic_title, #chp_raw, a.toc_a, .search_main_box, .wi_fic_desc, div.chapter-title, " +
        "#chapters, #workskin, h2.title.heading, ol.chapter.index, li.work.blurb, ol.work.index") ||
        /window\.chapters\s*=/.test(html);
      if (/^(just a moment|attention required)/i.test(title) || (!hasContent && /_cf_chl_opt|cf-chl-widget/.test(html))) {
        await saveDebug(html);
        throw new Error(SOURCES[sourceOf(url)].name + " showed the reader a Cloudflare bot check (\"" + title + "\"). Saved it as " +
          ROOT + "/debug-last-page.html.");
      }
      if (!hasContent) await saveDebug(html);
      return doc;
    }
    // Keep a copy of a page we couldn't use, so it can be opened from the File Manager.
    async function saveDebug(html) {
      try { await uploadSd(ROOT, "debug-last-page.html", new Blob([html], { type: "text/html" })); } catch (e) { /* ignore */ }
    }
    // ---- reading position
    // The reader keeps your place in /.crosspoint/epub_<std::hash(book path)>/progress.bin and
    // deletes that folder whenever the book file is replaced. We read it before an update and
    // write it back afterwards. std::hash<std::string> on the 32-bit ESP32 is libstdc++'s
    // MurmurHash2 with seed 0xc70f6907; this port matches it byte for byte.
    function stdHash32(str) {
      const b = new TextEncoder().encode(str);
      const m = 0x5bd1e995;
      let len = b.length, h = (0xc70f6907 ^ len) >>> 0, i = 0;
      while (len >= 4) {
        let k = (b[i] | (b[i + 1] << 8) | (b[i + 2] << 16) | (b[i + 3] << 24)) >>> 0;
        k = Math.imul(k, m) >>> 0; k = (k ^ (k >>> 24)) >>> 0; k = Math.imul(k, m) >>> 0;
        h = Math.imul(h, m) >>> 0; h = (h ^ k) >>> 0;
        i += 4; len -= 4;
      }
      switch (len) {
        case 3: h = (h ^ (b[i + 2] << 16)) >>> 0; // fallthrough
        case 2: h = (h ^ (b[i + 1] << 8)) >>> 0;  // fallthrough
        case 1: h = (h ^ b[i]) >>> 0; h = Math.imul(h, m) >>> 0;
      }
      h = (h ^ (h >>> 13)) >>> 0; h = Math.imul(h, m) >>> 0; h = (h ^ (h >>> 15)) >>> 0;
      return h;
    }
    // The cache dir is built by Epub::makeCachePath in the CrossPoint source:
    //   /.crosspoint/epub_<std::hash(actual book path)>_<file size>_<packed FAT mtime>
    // Older firmware used only epub_<hash>. The plugin writes progress.bin into the dir the new
    // file will use; EpubReaderActivity::setupCacheDir() leaves an existing dir alone and then
    // reads progress.bin, so a pre-created dir with progress.bin is honoured.
    const UPLOAD_MTIME = 1545666560; // 2026-01-01 00:00, the FAT stamp the reader's uploads get
    async function listDir(path) {
      try {
        const r = await fetch("/api/files?path=" + encodeURIComponent(path), { cache: "no-store" });
        if (!r.ok) return [];
        const j = await r.json();
        return Array.isArray(j) ? j : [];
      } catch (e) { return []; }
    }
    // /api/files is case-insensitive but returns the names as stored; walk the path to get the
    // real spelling (e.g. the library says /Books while the card has /books).
    async function resolveActualPath(path) {
      let actual = "/";
      for (const part of String(path || "").split("/").filter(Boolean)) {
        const list = await listDir(actual);
        const hit = list.find((x) => x && x.name && x.name.toLowerCase() === part.toLowerCase());
        if (!hit) return null;
        actual = actual === "/" ? "/" + hit.name : actual + "/" + hit.name;
      }
      return actual;
    }
    async function resolveBookPath(dir, file) {
      const actualDir = await resolveActualPath(dir);
      if (!actualDir) return null;
      const list = await listDir(actualDir);
      const hit = list.find((x) => x && !x.isDirectory && x.name && x.name.toLowerCase() === String(file).toLowerCase());
      return hit ? actualDir + "/" + hit.name : null;
    }
    async function cacheDirsFor(bookPath, oldSize) {
      const hash = stdHash32(bookPath), prefix = "epub_" + hash;
      const list = await listDir("/.crosspoint");
      return list
        .filter((x) => x && x.isDirectory && x.name && (x.name === prefix || x.name.startsWith(prefix + "_")))
        .map((x) => {
          const p = x.name.split("_");
          return { name: x.name, path: "/.crosspoint/" + x.name, plain: x.name === prefix,
            size: p[2] != null ? parseInt(p[2], 10) : null, stamp: p[3] != null ? parseInt(p[3], 10) : null };
        })
        .sort((a, b) => (Number(b.size === oldSize) - Number(a.size === oldSize)) || (Number(b.plain) - Number(a.plain)));
    }
    // Highlights: /.crosspoint/clippings/epub_<same hash>.bin (+ a ".deleted" sync journal).
    const clippingsFile = (bookPath) => "/.crosspoint/clippings/epub_" + stdHash32(bookPath) + ".bin";
    async function readBytes(path) {
      const blob = await readSd(path, "blob");
      return blob ? new Uint8Array(await blob.arrayBuffer()) : null;
    }
    async function writeBytes(path, bytes) {
      let bin = "";
      for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
      const r = await api.writeFile(path, btoa(bin));
      if (r && r.error) throw new Error(r.error);
    }
    // Rewrite every highlight's chapter (spine index) with mapIdx. Layout (little-endian), from
    // the firmware's ClippingStore: u8 version, u16 count, 3 x (u32 len + bytes) header strings;
    // per record: u16 spineIndex, 7 x u16, u32 time, [v>=3] u32 layout, [v>=4] u32,u32,u64,u8,char[65],
    // char[48] chapter title, then text length (v1: u32, else u16) + text.
    function remapClippings(bytes, mapIdx) {
      const out = bytes.slice();
      const dv = new DataView(out.buffer, out.byteOffset, out.byteLength);
      let o = 0;
      const version = dv.getUint8(o); o += 1;
      if (version < 1 || version > 4) throw new Error("unknown highlights format v" + version);
      const count = dv.getUint16(o, true); o += 2;
      for (let i = 0; i < 3; i++) o += 4 + dv.getUint32(o, true);
      for (let i = 0; i < count; i++) {
        dv.setUint16(o, mapIdx(dv.getUint16(o, true)), true);
        o += 20 + (version >= 3 ? 4 : 0) + (version >= 4 ? 82 : 0) + 48;
        if (version === 1) { o += 4 + dv.getUint32(o, true); } else { o += 2 + dv.getUint16(o, true); }
        if (o > out.length) throw new Error("highlights file looks truncated");
      }
      return out;
    }

    // Everything the reader would lose when the book file is replaced
    async function readReaderState(actualPath, storedPath, oldSize) {
      const st = {};
      const paths = [...new Set([actualPath, storedPath].filter(Boolean))];
      for (const p of paths) {
        for (const d of await cacheDirsFor(p, oldSize)) {
          const b = await readBytes(d.path + "/progress.bin");
          if (b && [4, 6, 10].includes(b.length)) { st.progress = b; st.cache = d; break; }
        }
        if (st.progress) break;
      }
      if (!st.progress) {
        // The listing can be unavailable; try the plain legacy dir directly
        for (const p of paths) {
          const name = "epub_" + stdHash32(p);
          const b = await readBytes("/.crosspoint/" + name + "/progress.bin");
          if (b && [4, 6, 10].includes(b.length)) {
            st.progress = b;
            st.cache = { name, path: "/.crosspoint/" + name, plain: true, size: null, stamp: null };
            break;
          }
        }
      }
      for (const p of paths) {
        const clip = clippingsFile(p);
        const c = (await readBytes(clip)) || (await readBytes(clip + ".bak"));
        if (c) { st.clippings = c; st.clipPath = clip; break; }
      }
      if (st.clipPath) st.deleted = await readBytes(st.clipPath + ".deleted");
      return st;
    }
    async function restoreReaderState(actualPath, st, mapIdx, describe, newSize) {
      if (st.progress) {
        const out = st.progress.slice();
        const idx = mapIdx(out[0] | (out[1] << 8));
        out[0] = idx & 0xff; out[1] = (idx >> 8) & 0xff;
        const hash = stdHash32(actualPath);
        const stamps = new Set([UPLOAD_MTIME]);
        if (st.cache && st.cache.stamp) stamps.add(st.cache.stamp);
        const targets = [...stamps].map((s) => "/.crosspoint/epub_" + hash + "_" + newSize + "_" + s);
        if (st.cache && st.cache.plain) targets.push(st.cache.path);
        let wrote = false, lastErr = null;
        for (const target of new Set(targets)) {
          try { await writeBytes(target + "/progress.bin", out); wrote = true; }
          catch (e) { lastErr = e; }
        }
        if (wrote) log("Kept your reading position" + describe(idx) + ".");
        else log("Couldn't restore your reading position (" + (lastErr ? lastErr.message : "no cache dir") + ").");
      } else {
        log("No saved reading position found for this book.");
      }
      if (st.clippings && st.clippings.length > 3) {
        const clips = new Set([clippingsFile(actualPath)]);
        if (st.clipPath) clips.add(st.clipPath);
        try {
          let bytes = st.clippings;
          try { bytes = remapClippings(st.clippings, mapIdx); }
          catch (e) { log("Highlights kept as they were (" + e.message + ")."); }
          for (const clip of clips) await writeBytes(clip, bytes);
          if (st.deleted && st.deleted.length) {
            for (const clip of clips) await writeBytes(clip + ".deleted", st.deleted);
          }
          const n = st.clippings[1] | (st.clippings[2] << 8);
          log("Kept your " + n + " highlight" + (n === 1 ? "" : "s") + ".");
        } catch (e) { log("Couldn't restore your highlights (" + e.message + ")."); }
      }
    }

    // Spine of a built book: [cover], title page, then the chapters in order
    const spineOf = (hasCover, chapterIds) => (hasCover ? ["#cover"] : []).concat(["#title"], chapterIds);

    async function fetchBlob(url, name) {
      if (url.startsWith("data:")) return (await fetch(url)).blob();
      return readSd(await fetchToTmp(url, name || "file.bin", sourceOf(url) === "sh" ? shHeaders() : null), "blob");
    }

    // Any image \u2192 small grayscale JPEG (bytes) sized for the X4 screen
    async function toJpeg(blob, maxW, maxH, quality, color) {
      if (!blob || !blob.size) return null;
      const bmp = await createImageBitmap(blob);
      const scale = Math.min(1, maxW / bmp.width, maxH / bmp.height);
      const c = document.createElement("canvas");
      c.width = Math.max(1, Math.round(bmp.width * scale));
      c.height = Math.max(1, Math.round(bmp.height * scale));
      const g = c.getContext("2d");
      g.fillStyle = "#fff";
      g.fillRect(0, 0, c.width, c.height); // transparent PNGs get a white background
      if (!color) g.filter = "grayscale(1)"; // chapter images stay e-ink gray; covers may stay color
      g.drawImage(bmp, 0, 0, c.width, c.height);
      const out = await new Promise((r) => c.toBlob(r, "image/jpeg", quality));
      return out ? new Uint8Array(await out.arrayBuffer()) : null;
    }

    // A small card thumbnail: exactly 128x192 JPEG, cropped to fill, white behind transparency
    async function toThumb(blob) {
      if (!blob || !blob.size) return null;
      const bmp = await createImageBitmap(blob);
      const W = 128, H = 192;
      const c = document.createElement("canvas");
      c.width = W; c.height = H;
      const g = c.getContext("2d");
      g.fillStyle = "#fff";
      g.fillRect(0, 0, W, H);
      const scale = Math.max(W / bmp.width, H / bmp.height);
      const dw = bmp.width * scale, dh = bmp.height * scale;
      g.drawImage(bmp, (W - dw) / 2, (H - dh) / 2, dw, dh);
      const out = await new Promise((r) => c.toBlob(r, "image/jpeg", 0.8));
      return out ? new Uint8Array(await out.arrayBuffer()) : null;
    }

    // ---- parsing (selectors cover both the old and the redesigned Royal Road pages)
    const metaContent = (doc, names) => {
      for (const n of names) {
        const el = doc.querySelector('meta[property="' + n + '"], meta[name="' + n + '"]');
        const v = el && el.getAttribute("content");
        if (v) return v.trim();
      }
      return "";
    };
    function bookJsonLd(doc) {
      for (const s of doc.querySelectorAll('script[type="application/ld+json"]')) {
        try {
          const d = JSON.parse(s.textContent.trim());
          for (const x of Array.isArray(d) ? d : [d]) if (x && x["@type"] === "Book") return x;
        } catch (e) { /* ignore malformed block */ }
      }
      return null;
    }
    const uniq = (arr) => [...new Set(arr.map((s) => s.trim()).filter(Boolean))];
    const tagsIn = (el) => uniq([...el.querySelectorAll("a.fiction-tag, a[href*='tagsAdd=']")].map(txt));

    async function parseSearch(url) {
      const doc = await fetchDoc(url);
      return [...doc.querySelectorAll(".fiction-list-item")]
        .map((el) => {
          const a = el.querySelector(".fiction-title a") || el.querySelector("h2 a");
          if (!a) return null;
          const t = txt(el);
          const desc = el.querySelector('[id^="description"]');
          const img = el.querySelector("img");
          const coverSrc = img ? (img.getAttribute("data-src") || img.getAttribute("src") || "") : "";
          return {
            id: fictionId(a.getAttribute("href")),
            title: txt(a),
            url: abs(a.getAttribute("href")),
            status: pickStatus([...el.querySelectorAll(".label")].map((l) => txt(l).toUpperCase())),
            chapters: num(t.match(/([\d,]+)\s+Chapters?/i)),
            pages: num(t.match(/([\d,]+)\s+Pages?/i)),
            genres: tagsIn(el),
            coverUrl: coverSrc && !/nocover|^data:/i.test(coverSrc) ? abs(coverSrc) : "",
            blurb: txt(desc).slice(0, 400),
          };
        })
        .filter(Boolean);
    }

    function parseChapterList(doc) {
      for (const s of doc.querySelectorAll("script")) {
        const m = s.textContent.match(/window\.chapters\s*=\s*(\[[\s\S]*?\])\s*;/);
        if (!m) continue;
        try {
          const list = JSON.parse(m[1]);
          if (list.length && list[0].order != null) list.sort((a, b) => a.order - b.order);
          return list.filter((c) => c && c.id != null).map((c) => ({
            id: String(c.id), title: String(c.title || "Chapter").trim(), url: abs(c.url || ""),
          }));
        } catch (e) { /* fall through to the table */ }
      }
      return [...doc.querySelectorAll("#chapters tbody tr, table tbody tr")]
        .map((tr) => {
          const a = tr.querySelector("a[href*='/chapter/']");
          const href = tr.getAttribute("data-url") || (a && a.getAttribute("href"));
          const id = ((href || "").match(/\/chapter\/(\d+)/) || [])[1];
          return id ? { id, title: txt(a) || "Chapter", url: abs(href) } : null;
        })
        .filter(Boolean);
    }

    function parseFiction(doc, url) {
      const ld = bookJsonLd(doc) || {};
      const header = doc.querySelector(".fic-header") || doc;

      const ogTitle = metaContent(doc, ["og:title"]).replace(/\s*\|\s*Royal Road\s*$/i, "");
      const title = txt(doc.querySelector(".fic-header h1")) || txt(doc.querySelector(".fic-title h1")) ||
        (ld.name || "").trim() || ogTitle || txt(doc.querySelector("h1")) || "Untitled";

      const ldAuthor = ld.author && (Array.isArray(ld.author) ? ld.author[0] : ld.author);
      const author = txt(header.querySelector("a[href^='/profile/']")) || metaContent(doc, ["books:author"]) ||
        ((ldAuthor && ldAuthor.name) || "").trim() || txt(doc.querySelector(".fic-title h4 a")) || "Unknown";

      // Status: labels first, then any short leaf element whose whole text is a status word
      let status = pickStatus([...doc.querySelectorAll(".fiction-info .label, .fic-header .label, span.label")]
        .map((l) => txt(l).toUpperCase()));
      if (status === "UNKNOWN") {
        // A badge's own text (ignoring icons inside it), e.g. <span><i class="fa"></i> ONGOING</span>
        const ownText = (e) => [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.nodeValue).join(" ").replace(/\s+/g, " ").trim().toUpperCase();
        for (const scope of [header, doc]) {
          const hit = [...scope.querySelectorAll("span, a, div, p, li, label")].find((e) => STATUSES.includes(ownText(e)));
          if (hit) { status = ownText(hit); break; }
        }
      }

      const coverEl = doc.querySelector(".cover-art-container img, img.thumbnail, img[data-type='cover']");
      const coverUrl = abs(metaContent(doc, ["og:image", "twitter:image"]) || (coverEl && coverEl.getAttribute("src")) || "");

      // Full description: page element, else JSON-LD (HTML fragment), else the og: summary
      let descEl = doc.querySelector(".description .hidden-content, .fiction-info .description, div.description");
      if (!descEl && ld.description) descEl = new DOMParser().parseFromString(ld.description, "text/html").body;
      const og = metaContent(doc, ["og:description", "description"]);
      const descriptionX = descEl ? toXhtml(descEl) : og ? "<p>" + esc(og) + "</p>" : "";

      let genres = tagsIn(doc);
      if (!genres.length && Array.isArray(ld.genre)) {
        genres = uniq(ld.genre.map((g) => { const m = String(g).match(/genre=([^&]+)/); return m ? decodeURIComponent(m[1]).replace(/_/g, " ") : String(g); }));
      }

      return {
        id: fictionId(url),
        url: url.split("?")[0],
        title, author, status, coverUrl, genres, descriptionX,
        descriptionText: descEl ? ([...descEl.querySelectorAll("p")].map(txt).filter(Boolean).join(" ") || txt(descEl)) : og,
        chapters: parseChapterList(doc),
      };
    }

    // ---- Scribble Hub (selectors follow WebToEpub's ScribblehubParser, plus tolerant fallbacks)
    const shSeriesUrl = (url) => {
      const m = (url || "").match(/\/series\/(\d+)(?:\/([^/?#]+))?/);
      return m ? SH + "/series/" + m[1] + "/" + (m[2] ? m[2] + "/" : "") : url;
    };
    const SH_STATUS = /\b(ongoing|completed|hiatus|dropped)\b/i;
    // Text with a space between elements, so "<b>Ongoing</b><a>Fantasy</a>" doesn't read as one word
    const spacedText = (el) => {
      const parts = [];
      const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
      for (let n = walk.nextNode(); n; n = walk.nextNode()) parts.push(n.nodeValue);
      return parts.join(" ").replace(/\s+/g, " ").trim();
    };
    function shStatus(doc) {
      for (const el of doc.querySelectorAll(".widget_fic_similar li, .fic_stats span, .rnd_stats, .copyright, [class*='status']")) {
        const m = spacedText(el).match(SH_STATUS);
        if (m) return m[1].toUpperCase();
      }
      const m = (doc.body ? doc.body.textContent : "").match(/Status\s*:?\s*(Ongoing|Completed|Hiatus|Dropped)/i);
      return m ? m[1].toUpperCase() : "UNKNOWN";
    }
    function shTocPage(doc) {
      return [...doc.querySelectorAll("a.toc_a")].map((a) => {
        const href = absFor(SH, a.getAttribute("href"));
        const id = (href.match(/\/chapter\/(\d+)/) || [])[1];
        return id ? { id: "sh" + id, title: txt(a) || "Chapter", url: href } : null;
      }).filter(Boolean);
    }
    function shParseFiction(doc, url) {
      const desc = doc.querySelector(".wi_fic_desc");
      if (desc) desc.querySelectorAll(".dots, .morelink").forEach((e) => e.remove());
      const coverEl = doc.querySelector("div.fic_image img");
      const total = parseInt(txt(doc.querySelector("span.cnt_toc")).replace(/,/g, ""), 10);
      return {
        id: fictionId(url), url: shSeriesUrl(url), source: "sh",
        title: txt(doc.querySelector("div.fic_title")) || metaContent(doc, ["og:title"]) || "Untitled",
        author: txt(doc.querySelector("span.auth_name_fic")) || "Unknown",
        status: shStatus(doc),
        coverUrl: absFor(SH, (coverEl && (coverEl.getAttribute("data-src") || coverEl.getAttribute("src"))) || metaContent(doc, ["og:image"])),
        genres: uniq([...doc.querySelectorAll("a.fic_genre, [property='genre']")].map(txt)),
        descriptionX: desc ? toXhtml(desc) : "",
        descriptionText: desc ? ([...desc.querySelectorAll("p")].map(txt).filter(Boolean).join(" ") || txt(desc)) : "",
        total: total > 0 ? total : null,
        firstPage: shTocPage(doc), // newest chapters first
      };
    }
    // Series page only: title, status, chapter total and the newest chapters
    async function shPeek(url) {
      const f = shParseFiction(await fetchDoc(shSeriesUrl(url), shHeaders(SH + "/")), url);
      if (!f.id) throw new Error("Not a Scribble Hub series link: " + url);
      return f;
    }
    // Full (or, with `known`, just-the-new-part) chapter list, oldest first. The list is paged
    // newest-first, so an update can stop at the first page that reaches a chapter it already has.
    async function shFiction(url, known) {
      const f = await shPeek(url);
      const seen = new Set(), newestFirst = [];
      const add = (list) => list.filter((c) => !seen.has(c.id)).map((c) => { seen.add(c.id); newestFirst.push(c); return c; }).length;
      // Newest first, so the first page that holds a chapter we already have ends the new part
      const reachedKnown = (list) => !!known && list.some((c) => known.has(c.id));
      add(f.firstPage);
      let partial = reachedKnown(f.firstPage), referer = f.url, page = 1;
      const perPage = Math.max(1, f.firstPage.length);
      while (!partial && f.firstPage.length && (f.total == null || newestFirst.length < f.total)) {
        if (stopRequested) throw new Error("Stopped.");
        page++;
        setStatus("Reading the chapter list, page " + page + (f.total ? " of " + Math.ceil(f.total / perPage) : "") + "\u2026");
        await sleep(SH_DELAY_MS);
        const u = f.url + "?toc=" + page;
        const list = shTocPage(await fetchDoc(u, shHeaders(referer)));
        referer = u;
        if (!add(list)) break; // past the end (the site sometimes returns an empty page)
        if (reachedKnown(list)) partial = true;
      }
      f.partial = !!partial;
      f.chapters = newestFirst.reverse();
      if (!f.total) f.total = f.chapters.length;
      return f;
    }
    async function shParseSearch(url) {
      const doc = await fetchDoc(url);
      let boxes = [...doc.querySelectorAll(".search_main_box")];
      if (!boxes.length) {
        // Fallback: one block per distinct series link
        const byId = new Map();
        for (const a of doc.querySelectorAll('a[href*="/series/"]')) {
          const id = fictionId(absFor(SH, a.getAttribute("href")));
          if (id && !byId.has(id)) byId.set(id, a.closest("li, article, div") || a);
        }
        boxes = [...byId.values()];
      }
      return boxes.map((box) => {
        const a = box.querySelector(".search_title a") || box.querySelector('a[href*="/series/"]');
        if (!a) return null;
        const url = shSeriesUrl(absFor(SH, a.getAttribute("href")));
        const id = fictionId(url);
        if (!id) return null;
        const img = box.querySelector("img");
        const t = spacedText(box);
        const genres = uniq([...box.querySelectorAll("a.fic_genre")].map(txt));
        const clone = box.cloneNode(true);
        clone.querySelectorAll(".search_title, .search_stats, [class*='stat'], .fdi, a.fic_genre, .search_genre, img").forEach((e) => e.remove());
        const st = t.match(SH_STATUS);
        const coverSrc = img ? img.getAttribute("data-src") || img.getAttribute("src") || "" : "";
        return {
          id, url, source: "sh", title: txt(a),
          status: st ? st[1].toUpperCase() : "UNKNOWN",
          chapters: num(t.match(/([\d,]+)\s+Chapters?/i)),
          genres,
          coverUrl: coverSrc && !/noimage|nocover|^data:/i.test(coverSrc) ? absFor(SH, coverSrc) : "",
          blurb: txt(clone).replace(txt(a), "").trim().slice(0, 400),
        };
      }).filter(Boolean);
    }

    // ---- Archive of Our Own (selectors follow WebToEpub's ArchiveOfOurOwnParser)
    const aoWorkId = (url) => ((url || "").match(/\/works\/(\d+)/) || [])[1] || null;
    const aoAdult = (u) => u + (u.includes("?") ? "&" : "?") + "view_adult=true";
    const aoWorkUrl = (url) => AO + "/works/" + aoWorkId(url);
    // "Chapters: 3/5" or "3/?" -> counts and status
    function aoChapters(text) {
      const m = (text || "").match(/(\d[\d,]*)\s*\/\s*(\d[\d,]*|\?)/);
      if (!m) return { done: null, planned: null, status: "UNKNOWN" };
      const done = parseInt(m[1].replace(/,/g, ""), 10);
      const planned = m[2] === "?" ? null : parseInt(m[2].replace(/,/g, ""), 10);
      return { done, planned, status: planned != null && done >= planned ? "COMPLETED" : "ONGOING" };
    }
    function aoCheckOpen(doc, url) {
      if (doc.querySelector("#chapters, h2.title.heading, ol.chapter.index, li.work.blurb, #workskin")) return;
      const t = txt(doc.body);
      if (/registered users|log in|sign in/i.test(t)) throw new Error("This AO3 work is only for logged-in AO3 users, so it can't be downloaded here.");
      throw new Error("AO3 page didn't load as expected (see " + ROOT + "/debug-last-page.html) \u2014 " + url);
    }
    function aoMeta(doc, url) {
      const meta = doc.querySelector("dl.work.meta, dl.meta");
      const tags = (sel) => uniq([...(meta || doc).querySelectorAll(sel)].map(txt));
      const ch = aoChapters(txt(doc.querySelector("dd.chapters")));
      const summary = doc.querySelector("div.summary blockquote, .summary .userstuff");
      return {
        id: "ao-" + aoWorkId(url), url: aoWorkUrl(url), source: "ao",
        title: txt(doc.querySelector("h2.title.heading, h2.heading")) || "Untitled",
        author: uniq([...doc.querySelectorAll("a[rel='author']")].map(txt)).join(", ") || "Anonymous",
        status: ch.status, coverUrl: "",
        genres: tags("dd.fandom a").concat(tags("dd.freeform a").slice(0, 6)),
        descriptionX: summary ? toXhtml(summary) : "",
        descriptionText: summary ? ([...summary.querySelectorAll("p")].map(txt).filter(Boolean).join(" ") || txt(summary)) : "",
        total: ch.done,
      };
    }
    // AO3 chapter text, wrapped so parseChapter can clean it like the other sites
    function aoBodyDoc(userstuff) {
      const d = new DOMParser().parseFromString("<div id=\"ao3body\"></div>", "text/html");
      const box = d.getElementById("ao3body");
      box.innerHTML = userstuff ? userstuff.innerHTML : "";
      box.querySelectorAll("h3.landmark").forEach((e) => e.remove());
      return d;
    }
    const aoTitle = (n, name) => {
      const rest = (name || "").replace(/^\s*\d+\.\s*/, "").trim();
      return "Chapter " + n + (rest && !new RegExp("^chapter\\s+" + n + "$", "i").test(rest) ? ": " + rest : "");
    };
    // Full work on one page: metadata plus every chapter's text in a single request
    async function aoFullWork(url) {
      const u = aoAdult(aoWorkUrl(url) + "?view_full_work=true");
      const doc = await fetchDoc(u);
      aoCheckOpen(doc, u);
      const f = aoMeta(doc, url);
      const blocks = [...doc.querySelectorAll("#chapters > div.chapter")];
      if (!blocks.length) {
        // One-shot work: no chapter list, the text sits straight in #chapters
        const body = doc.querySelector("#chapters .userstuff") || doc.querySelector("#chapters");
        f.chapters = [{ id: "ao-w" + aoWorkId(url), title: f.title, url: aoAdult(aoWorkUrl(url)), doc: aoBodyDoc(body) }];
      } else {
        f.chapters = blocks.map((b, i) => {
          const a = b.querySelector("h3.title a");
          const cid = ((a && a.getAttribute("href")) || "").match(/\/chapters\/(\d+)/);
          const head = txt(b.querySelector("h3.title"));
          const name = head.replace(/^Chapter\s+\d+\s*:?\s*/i, "");
          return {
            id: cid ? "ao" + cid[1] : "ao-" + aoWorkId(url) + "-" + (i + 1),
            title: aoTitle(i + 1, name),
            url: cid ? aoAdult(AO + "/works/" + aoWorkId(url) + "/chapters/" + cid[1]) : null,
            doc: aoBodyDoc(b.querySelector("div.userstuff[role='article'], div.userstuff")),
          };
        });
      }
      f.total = Math.max(f.total || 0, f.chapters.length);
      return f;
    }
    // Light chapter list (no text): /works/<id>/navigate
    async function aoChapterList(url) {
      const u = aoAdult(aoWorkUrl(url) + "/navigate");
      const doc = await fetchDoc(u);
      aoCheckOpen(doc, u);
      const list = [...doc.querySelectorAll("ol.chapter.index a, ol.index a")].map((a, i) => {
        const cid = (a.getAttribute("href") || "").match(/\/chapters\/(\d+)/);
        return cid ? { id: "ao" + cid[1], title: aoTitle(i + 1, txt(a)), url: aoAdult(AO + "/works/" + aoWorkId(url) + "/chapters/" + cid[1]) } : null;
      }).filter(Boolean);
      return { doc, list };
    }
    // For an update: metadata from the work page + the light list; text is fetched per new chapter
    async function aoFiction(url, known) {
      if (!known) return aoFullWork(url);
      const wu = aoAdult(aoWorkUrl(url));
      const wdoc = await fetchDoc(wu);
      aoCheckOpen(wdoc, wu);
      const f = aoMeta(wdoc, url);
      if (!wdoc.querySelector("li.chapter, #chapter_index, ul#chapter_index")) {
        // Still a one-shot: nothing new can appear except as a new chapter list
        f.chapters = [{ id: "ao-w" + aoWorkId(url), title: f.title, url: wu, doc: aoBodyDoc(wdoc.querySelector("#chapters .userstuff") || wdoc.querySelector("#chapters")) }];
        return f;
      }
      await sleep(AO_DELAY_MS);
      f.chapters = aoKeepOneShotId((await aoChapterList(url)).list, url, known);
      f.total = Math.max(f.total || 0, f.chapters.length);
      return f;
    }
    // A one-shot was saved as "ao-w<work>"; if it grew more chapters, that text is chapter 1
    function aoKeepOneShotId(list, url, known) {
      const w = "ao-w" + aoWorkId(url);
      if (known && known.has(w) && list.length && !known.has(list[0].id)) list[0] = Object.assign({}, list[0], { id: w });
      return list;
    }
    async function aoChapterDoc(c) {
      const doc = await fetchDoc(c.url);
      aoCheckOpen(doc, c.url);
      return aoBodyDoc(doc.querySelector("#chapters div.userstuff[role='article']") || doc.querySelector("#chapters .userstuff"));
    }
    async function aoParseSearch(url) {
      const doc = await fetchDoc(url);
      return [...doc.querySelectorAll("li.work.blurb, li.blurb.work")].map((li) => {
        const a = [...li.querySelectorAll("h4.heading a")].find((x) => /\/works\/\d+/.test(x.getAttribute("href") || ""));
        if (!a) return null;
        const url = aoWorkUrl(absFor(AO, a.getAttribute("href")));
        const ch = aoChapters(txt(li.querySelector("dd.chapters")));
        let status = ch.status;
        if (li.querySelector(".complete-yes")) status = "COMPLETED";
        else if (li.querySelector(".complete-no") && status === "UNKNOWN") status = "ONGOING";
        const summary = li.querySelector("blockquote.summary, .summary");
        return {
          id: "ao-" + aoWorkId(url), url, source: "ao", title: txt(a),
          author: uniq([...li.querySelectorAll("a[rel='author']")].map(txt)).join(", "),
          status, chapters: ch.done,
          genres: uniq([...li.querySelectorAll("h5.fandoms a")].map(txt)).concat(uniq([...li.querySelectorAll("li.freeforms a")].map(txt)).slice(0, 4)),
          coverUrl: "",
          blurb: txt(summary).slice(0, 400),
        };
      }).filter(Boolean);
    }

    // ---- Pawchive (a public archive of Patreon, Pixiv Fanbox and Discord posts)
    // A book here is one series of posts by one creator: the posts are its chapters, and the
    // series name comes from the post titles ("My Novel — Chapter 12" -> "My Novel").
    const PW_PAGE = 50;                    // posts per API page
    // The post excerpt is HTML: read it as text, so entities (&amp;, &#x27;) don't show as code
    const pwExcerpt = (html) => txt(new DOMParser().parseFromString(String(html || ""), "text/html").body).slice(0, 400);
    // One API call at a time: every answer is written to the same scratch file on the reader
    let pwChain = Promise.resolve();
    let pwLast = 0;
    const pwJsonHeaders = () => Object.assign({ Accept: "application/json" }, CAN_GZIP ? { "Accept-Encoding": "gzip" } : {});
    function pwGet(url) {
      const run = pwChain.then(async () => {
        const wait = PW_API_DELAY_MS - (Date.now() - pwLast);
        if (pwLast && wait > 0) await sleep(wait);
        pwLast = Date.now();
        const dest = await fetchToTmp(url, "api.json", pwJsonHeaders());
        const t = await readMaybeGzip(dest);
        deleteSd([dest]);   // a name can arrive after the job's cleanup: don't leave it behind
        if (!t) throw new Error("Could not read Pawchive's answer — " + url);
        let j;
        try { j = JSON.parse(t); }
        catch (e) { throw new Error("Pawchive's answer wasn't JSON — " + url); }
        if (j && j.error) throw new Error("Pawchive said: " + j.error);
        return j;
      });
      pwChain = run.then(() => {}, () => {});
      return run;
    }
    const pwNames = new Map(), pwNameJobs = new Map();
    // The creator's display name, fetched once and remembered
    function pwCreatorName(service, creator) {
      const key = service + "/" + creator;
      if (pwNames.has(key)) return Promise.resolve(pwNames.get(key));
      if (!pwNameJobs.has(key)) {
        pwNameJobs.set(key, pwGet(PW_API + "/" + service + "/user/" + creator + "/profile")
          .then((p) => (p && p.name) || creator, () => creator)
          .then((name) => { pwNames.set(key, name); pwNameJobs.delete(key); return name; }));
      }
      return pwNameJobs.get(key);
    }
    // The post text, ready for the usual chapter cleanup
    function pwBodyDoc(post) {
      const d = new DOMParser().parseFromString('<div id="pwbody"></div>', "text/html");
      const box = d.getElementById("pwbody");
      box.innerHTML = post.content || "";
      if (!box.textContent.trim() && !box.querySelector("img")) {
        const f = post.file || {};  // a post that is only a picture: keep the picture
        if (f.server && f.path) {
          const img = d.createElement("img");
          img.setAttribute("src", f.server + f.path);
          img.setAttribute("alt", f.name || "");
          box.appendChild(img);
        }
      }
      return d;
    }
    // Every post of one series, newest first. With `known`, stop at the first post the book
    // already has: everything older is in the book too. A series without a name (the creator
    // writes "Chapter 12 : The End") is every post whose title has no series name.
    async function pwSeriesPosts(service, creator, series, known, range) {
      const unnamed = !series;
      const out = [], seen = new Set();
      let partial = false;
      for (let page = 1; !partial; page++) {
        const o = (page - 1) * PW_PAGE;
        const params = [];
        if (!unnamed) params.push("q=" + encodeURIComponent(series));
        if (o) params.push("o=" + o);
        if (page > 1) setStatus("Reading the creator's posts, page " + page + "\u2026");
        const posts = await pwGet(PW_API + "/" + service + "/user/" + creator + (params.length ? "?" + params.join("&") : ""));
        if (!Array.isArray(posts) || !posts.length) break;
        let fresh = 0;
        for (const p of posts) {
          if (seen.has(p.id)) continue;
          seen.add(p.id);
          fresh++;
          const name = pwSeriesOf(p.title);
          if (unnamed ? name !== "" : !pwSameSeries(name, series)) continue;
          if (known && known.has("pw" + p.id)) { partial = true; break; }
          out.push(p);
        }
        if (stopRequested) throw new Error("Stopped.");   // a half-read list would reorder the book
        if (!fresh || posts.length < PW_PAGE) break;
      }
      // A post whose title has a typo ("Runebond" for "Runebound") is not found by the search,
      // so ask for the chapter numbers missing from the list, one at a time.
      if (!unnamed && out.length) {
        const have = new Set(out.map((p) => chapterNum(pwChapterTitle(p.title))).filter((n) => n != null));
        const nums = [...have].sort((a, b) => a - b);
        const lo = range && range.from ? Math.max(nums[0], range.from) : nums[0];
        const hi = range && range.to ? Math.min(nums[nums.length - 1], range.to) : nums[nums.length - 1];
        const gaps = [];
        for (let n = lo; n <= hi && gaps.length < 40; n++) if (!have.has(n)) gaps.push(n);
        for (const n of gaps) {
          const found = await pwGet(PW_API + "/" + service + "/user/" + creator + "?q=" + encodeURIComponent("Chapter " + n));
          for (const p of Array.isArray(found) ? found : []) {
            if (seen.has(p.id) || chapterNum(pwChapterTitle(p.title)) !== n) continue;
            if (!pwSameSeries(pwSeriesOf(p.title), series)) continue;
            seen.add(p.id);
            out.push(p);
          }
        }
      }
      return { posts: out, partial };
    }
    // The series a creator's posts belong to, newest post first
    async function pwCards(groups) {
      const out = [];
      // The series with the most matching posts first: the search matches post text too
      for (const g of groups.slice().sort((a, b) => b.posts.length - a.posts.length)) {
        const name = pwNames.get(g.service + "/" + g.creator);   // known already: no wait
        out.push({
          id: "pw-" + g.service + "-" + g.creator + "-" + hash(pwNorm(g.series)),
          // No series name in the titles: the creator's posts are the book, titled by their name
          title: g.series || name || g.creator,
          author: g.series ? name || g.creator : "",
          nameFor: name ? null : { service: g.service, creator: g.creator },
          titleFromName: !g.series && !name,
          source: "pw",
          url: pwBookUrl(g.service, g.creator, g.series),
          status: "ONGOING", chapters: g.posts.length, genres: [], coverUrl: "",
          blurb: g.posts.length ? pwExcerpt(g.posts[0].substring || g.posts[0].content || "") : "",
        });
      }
      return out;
    }
    async function pwFiction(url, known, range) {
      const p = pwParts(url);
      if (!p) throw new Error("Not a Pawchive series link: " + url);
      if (!p.series) log("This creator doesn't name their series, so every post of theirs is the book.");
      const r = await pwSeriesPosts(p.service, p.creator, p.series, known, range);
      const author = await pwCreatorName(p.service, p.creator);
      const chapters = r.posts.slice()
        .sort((a, b) => String(a.published || "").localeCompare(String(b.published || "")))  // oldest first
        .map((post) => ({
          id: "pw" + post.id,
          title: pwChapterTitle(post.title),
          url: PW_API + "/" + p.service + "/user/" + p.creator + "/post/" + post.id,
          doc: pwBodyDoc(post),
        }));
      return {
        id: fictionId(url), url, source: "pw",
        title: p.series || author,
        author,
        status: "ONGOING", coverUrl: "", genres: [],
        descriptionX: "", descriptionText: "Collected from Pawchive (" + p.service + ").",
        total: chapters.length + (r.partial && known ? known.size : 0),
        chapters, partial: r.partial,
      };
    }

    // One series, from its link: every page of its posts, so the card's chapter count is the
    // series' real total (a 72-post book does not fit in the API's 50-post page).
    async function pwSeriesCard(service, creator, series) {
      const unnamed = !series;
      const mine = [], seen = new Set();
      for (let page = 1; ; page++) {
        const o = (page - 1) * PW_PAGE;
        const params = [];
        if (!unnamed) params.push("q=" + encodeURIComponent(series));
        if (o) params.push("o=" + o);
        const posts = await pwGet(PW_API + "/" + service + "/user/" + creator + (params.length ? "?" + params.join("&") : ""));
        if (!Array.isArray(posts) || !posts.length) break;
        let fresh = 0;
        for (const p of posts) {
          if (seen.has(p.id)) continue;
          seen.add(p.id);
          fresh++;
          if (unnamed ? pwSeriesOf(p.title) === "" : pwSameSeries(pwSeriesOf(p.title), series)) mine.push(p);
        }
        if (!fresh || posts.length < PW_PAGE) break;
      }
      return (await pwCards([{ service, creator, series, posts: mine }]))[0];
    }

    // Pawchive search: posts that match the words, grouped into the series they belong to
    async function pwParseSearch(url) {
      const json = await pwGet(url);
      const posts = Array.isArray(json) ? json : [];
      const cards = await pwCards(pwGroups(posts));
      cards.more = posts.length >= PW_PAGE;   // a full page: there may be more posts after it
      return cards;
    }

    // One entry point for every site. `known`: chapter ids already in the book (lets Scribble Hub stop early).
    async function getFiction(url, known, range) {
      if (sourceOf(url) === "sh") return shFiction(url, known);
      if (sourceOf(url) === "ao") return aoFiction(url, known);
      if (sourceOf(url) === "pw") return pwFiction(url, known, range);
      const f = parseFiction(await fetchDoc(url), url);
      f.source = "rr";
      f.total = f.chapters.length;
      return f;
    }

    // imgCtx: { images: Map(name -> jpeg bytes), failed: Set } to keep chapter images, or null to drop them
    async function parseChapter(doc, imgCtx, site) {
      const body = site === "ao" ? doc.querySelector("#ao3body") : site === "pw" ? doc.querySelector("#pwbody") : site === "sh"
        ? doc.querySelector("#chp_raw") || doc.querySelector("div.fic_row")
        : doc.querySelector(".chapter-inner.chapter-content") || doc.querySelector("div.chapter-inner") || doc.querySelector(".chapter-content");
      if (!body) throw new Error("Chapter text not found on the page (see " + ROOT + "/debug-last-page.html)");
      // Royal Road hides anti-piracy lines with random classes set to display:none.
      const hidden = new Set();
      doc.querySelectorAll("style").forEach((s) => {
        for (const m of s.textContent.matchAll(/\.([A-Za-z0-9_-]+)\s*\{[^}]*display\s*:\s*none/gi)) hidden.add(m[1]);
      });
      body.querySelectorAll("[class], [style]").forEach((e) => {
        if ([...e.classList].some((c) => hidden.has(c))) e.remove();
        else if (/display\s*:\s*none/i.test(e.getAttribute("style") || "")) e.remove();
      });
      // Scribble Hub: author notes, news boxes, avatars, spoiler toggles
      body.querySelectorAll(".wi_authornotes, .wi_news, .p-avatar-wrap, .sp-body > .spdiv").forEach((e) => e.remove());
      // Remove old "<-->" next/previous separators
      [...body.querySelectorAll("p")].forEach((p) => { if (txt(p) === "<-->") p.remove(); });

      if (imgCtx) {
        let pwImages = 0;
        for (const img of [...body.querySelectorAll("img")]) {
          const src = img.getAttribute("src") || img.getAttribute("data-src") || "";
          if (!src) { img.remove(); continue; }
          let url;
          try { url = src.startsWith("data:") ? src : new URL(src, { sh: SH, ao: AO, pw: PW }[site] || RR).href; } catch (e) { img.remove(); continue; }
          const name = "img-" + hash(url) + ".jpg";
          if (imgCtx.failed.has(name)) { img.remove(); continue; }
          if (!imgCtx.images.has(name)) {
            try {
              if (site === "pw" && pwImages++ > 0) await sleep(PW_IMAGE_DELAY_MS);
              const bytes = await toJpeg(await fetchBlob(url, "img.bin"), 480, 800, 0.75);
              if (!bytes) throw new Error("empty image");
              imgCtx.images.set(name, bytes);
            } catch (e) {
              log("Image skipped (" + e.message + ")");
              imgCtx.failed.add(name);
              img.remove();
              continue;
            }
          }
          img.setAttribute("data-epub", "images/" + name);
        }
      }
      return toXhtml(body);
    }

    // HTML \u2192 clean XHTML (allow-list of tags, no attributes except centring and kept images)
    const KEEP = new Set(["p", "div", "br", "hr", "em", "i", "strong", "b", "u", "s", "del", "sup", "sub",
      "blockquote", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "table", "thead", "tbody", "tr",
      "td", "th", "pre", "code"]);
    const DROP = new Set(["script", "style", "iframe", "noscript", "svg", "button", "form", "input",
      "select", "textarea", "video", "audio", "object", "embed"]);
    function toXhtml(node) {
      let out = "";
      for (const n of node.childNodes) {
        if (n.nodeType === 3) { out += esc(n.nodeValue); continue; }
        if (n.nodeType !== 1) continue;
        const tag = n.tagName.toLowerCase();
        if (DROP.has(tag)) continue;
        if (tag === "img") {
          const p = n.getAttribute("data-epub");
          if (p) out += '<img src="' + esc(p) + '" alt="' + esc(n.getAttribute("alt") || "") + '"/>';
          continue;
        }
        const inner = toXhtml(n);
        if (!KEEP.has(tag)) { out += inner; continue; }
        if (tag === "br" || tag === "hr") { out += "<" + tag + "/>"; continue; }
        const center = /text-align\s*:\s*center/i.test(n.getAttribute("style") || "") || n.getAttribute("align") === "center";
        out += "<" + tag + (center ? ' class="center"' : "") + ">" + inner + "</" + tag + ">";
      }
      return out;
    }

    // ---- EPUB building
    const CSS_TEXT =
      "body{margin:0 4%;line-height:1.45}h1,h2{text-align:center;margin:1em 0 .8em}p{margin:0 0 .7em}" +
      ".center{text-align:center}table{border-collapse:collapse}td,th{border:1px solid #888;padding:.2em .4em}" +
      ".meta{text-align:center;font-size:.9em}img{max-width:100%;height:auto}img.cover{max-height:100%}";

    function page(title, bodyX, extraHead) {
      return '<?xml version="1.0" encoding="utf-8"?>\n<!DOCTYPE html>\n' +
        '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en" xml:lang="en">\n' +
        "<head><meta charset=\"utf-8\"/><title>" + esc(title) + "</title>" +
        '<link rel="stylesheet" type="text/css" href="style.css"/>' + (extraHead || "") + "</head>\n" +
        "<body>\n" + bodyX + "\n</body>\n</html>\n";
    }
    const chapterPage = (c, bodyX) =>
      page(c.title, '<section epub:type="chapter"><h2>' + esc(c.title) + "</h2>\n" + bodyX + "\n</section>");

    async function buildEpub(meta, chapters, coverBytes, images) {
      const JSZip = await loadJSZip();
      const zip = new JSZip();
      const uid = "royalroad-" + meta.id;
      zip.file("mimetype", "application/epub+zip", { compression: "STORE" });
      zip.file("META-INF/container.xml",
        '<?xml version="1.0" encoding="utf-8"?>\n<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">' +
        '<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>\n');
      zip.file("META-INF/royalroad.json", JSON.stringify({
        fictionId: meta.id, url: meta.url, title: meta.title, author: meta.author, status: meta.status,
        updated: meta.updated, genres: meta.genres || [], range: meta.range || null, customCover: !!meta.customCover,
        series: String(meta.series || "").trim(), seriesNumber: seriesNumberText(meta.seriesNumber) || "",
        chapters: chapters.map((c) => ({ id: c.id, title: c.title, file: c.file })),
      }));
      zip.file("OEBPS/style.css", CSS_TEXT);

      const items = ['<item id="css" href="style.css" media-type="text/css"/>',
        '<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>',
        '<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>'];
      const spine = [];
      if (coverBytes) {
        zip.file("OEBPS/cover.jpg", coverBytes);
        zip.file("OEBPS/cover.xhtml", page("Cover", '<div class="center"><img class="cover" src="cover.jpg" alt="Cover"/></div>'));
        items.push('<item id="cover-img" href="cover.jpg" media-type="image/jpeg" properties="cover-image"/>',
          '<item id="cover" href="cover.xhtml" media-type="application/xhtml+xml"/>');
        spine.push('<itemref idref="cover"/>');
      }
      zip.file("OEBPS/title.xhtml", page(meta.title,
        "<h1>" + esc(meta.title) + "</h1>" +
        '<p class="meta">by ' + esc(meta.author) + "</p>" +
        '<p class="meta">' + esc(meta.status) + " \u00B7 " + chapters.length + " chapters \u00B7 updated " +
        esc(meta.updated.slice(0, 10)) + "</p>" +
        (meta.genres && meta.genres.length ? '<p class="meta">Genres: ' + esc(meta.genres.join(", ")) + "</p>" : "") +
        '<p class="meta">' + esc(meta.url) + "</p><hr/>" + (meta.descriptionX || "")));
      items.push('<item id="title" href="title.xhtml" media-type="application/xhtml+xml"/>');
      spine.push('<itemref idref="title"/>');

      chapters.forEach((c, i) => {
        zip.file("OEBPS/" + c.file, c.xhtml);
        items.push('<item id="c' + i + '" href="' + c.file + '" media-type="application/xhtml+xml"/>');
        spine.push('<itemref idref="c' + i + '"/>');
      });
      // Chapter images (only those a chapter still references)
      const used = new Set();
      for (const c of chapters) for (const m of c.xhtml.matchAll(/src="images\/([^"]+)"/g)) used.add(m[1]);
      let n = 0;
      for (const [name, bytes] of images || []) {
        if (!used.has(name)) continue;
        zip.file("OEBPS/images/" + name, bytes);
        items.push('<item id="i' + (n++) + '" href="images/' + name + '" media-type="image/jpeg"/>');
      }

      zip.file("OEBPS/content.opf",
        '<?xml version="1.0" encoding="utf-8"?>\n<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">\n' +
        '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">' +
        '<dc:identifier id="uid">' + esc(uid) + "</dc:identifier>" +
        "<dc:title>" + esc(meta.title) + "</dc:title><dc:creator>" + esc(meta.author) + "</dc:creator>" +
        (meta.genres || []).map((g) => "<dc:subject>" + esc(g) + "</dc:subject>").join("") +
        "<dc:language>en</dc:language><dc:publisher>" + esc(meta.publisher || "Royal Road") + "</dc:publisher><dc:source>" + esc(meta.url) + "</dc:source>" +
        (meta.descriptionText ? "<dc:description>" + esc(meta.descriptionText) + "</dc:description>" : "") +
        '<meta property="dcterms:modified">' + nowIso() + "</meta>" +
        (coverBytes ? '<meta name="cover" content="cover-img"/>' : "") +
        seriesMetaTags(meta.series, meta.seriesNumber) +
        "</metadata>\n<manifest>" + items.join("") + '</manifest>\n<spine toc="ncx">' + spine.join("") +
        "</spine>\n</package>\n");

      zip.file("OEBPS/nav.xhtml", page("Contents",
        '<nav epub:type="toc" id="toc"><h2>Contents</h2><ol>' +
        chapters.map((c) => '<li><a href="' + c.file + '">' + esc(c.title) + "</a></li>").join("") + "</ol></nav>"));
      zip.file("OEBPS/toc.ncx",
        '<?xml version="1.0" encoding="utf-8"?>\n<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">' +
        '<head><meta name="dtb:uid" content="' + esc(uid) + '"/></head><docTitle><text>' + esc(meta.title) +
        "</text></docTitle><navMap>" +
        chapters.map((c, i) => '<navPoint id="n' + i + '" playOrder="' + (i + 1) + '"><navLabel><text>' + esc(c.title) +
          '</text></navLabel><content src="' + c.file + '"/></navPoint>').join("") +
        "</navMap></ncx>\n");

      return zip.generateAsync({ type: "blob", mimeType: "application/epub+zip", compression: "DEFLATE",
        compressionOptions: { level: 6 } });
    }

    // Cover: small grayscale JPEG sized for the X4 screen
    async function makeCover(url) {
      if (!url || /nocover/i.test(url)) return null;
      try { return await toJpeg(await fetchBlob(url, "cover.bin"), 1200, 1800, 0.85, true); }
      catch (e) { log("Cover skipped (" + e.message + ")"); return null; }
    }

    // Generated cover for books without one (all AO3 works, placeholder covers elsewhere):
    // 480x800 grayscale, high contrast for e-ink, with a pattern seeded by the title so
    // books are easy to tell apart in the library.
    async function generateCover(meta) {
      try {
        const W = 480, H = 800, M = 28;
        const c = document.createElement("canvas");
        c.width = W; c.height = H;
        const g = c.getContext("2d");
        let seed = stdHash32(meta.title + "|" + meta.author) || 1;
        const rnd = () => { seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5; return (seed >>> 0) / 4294967296; };
        const SERIF = "Georgia, 'Noto Serif', 'Times New Roman', serif";

        g.fillStyle = "#fff"; g.fillRect(0, 0, W, H);
        // Pattern band at the top: one of three motifs
        const bandH = 300;
        g.save();
        g.beginPath(); g.rect(M, M, W - 2 * M, bandH); g.clip();
        g.fillStyle = "#1a1a1a"; g.fillRect(M, M, W - 2 * M, bandH);
        const motif = Math.floor(rnd() * 3);
        g.strokeStyle = "#fff"; g.fillStyle = "#fff";
        if (motif === 0) {            // concentric rings
          const cx = M + rnd() * (W - 2 * M), cy = M + rnd() * bandH;
          for (let r = 18; r < 700; r += 14 + rnd() * 16) { g.lineWidth = 1 + rnd() * 3; g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.stroke(); }
        } else if (motif === 1) {     // diagonal bars
          const step = 22 + rnd() * 20, ang = rnd() > 0.5 ? 1 : -1;
          for (let x = -bandH; x < W + bandH; x += step) {
            g.lineWidth = 2 + rnd() * 8; g.beginPath(); g.moveTo(x, M); g.lineTo(x + ang * bandH, M + bandH); g.stroke();
          }
        } else {                      // field of dots
          for (let i = 0; i < 90; i++) {
            g.globalAlpha = 0.35 + rnd() * 0.65;
            g.beginPath(); g.arc(M + rnd() * (W - 2 * M), M + rnd() * bandH, 2 + rnd() * 16, 0, Math.PI * 2); g.fill();
          }
          g.globalAlpha = 1;
        }
        g.restore();

        // Frame
        g.strokeStyle = "#000"; g.lineWidth = 4; g.strokeRect(M / 2, M / 2, W - M, H - M);

        // Text layout: measure everything first, then shrink the title (and the pattern band)
        // until title + author fit above the tags and site name at the bottom.
        const maxW = W - 2 * M - 24;
        const wrap = (text, font) => {
          g.font = font;
          const words = String(text).split(/\s+/).filter(Boolean), lines = [];
          let line = "";
          for (let w of words) {
            while (g.measureText(w).width > maxW && w.length > 1) { // break very long words
              let k = w.length - 1;
              while (k > 1 && g.measureText(w.slice(0, k) + "-").width > maxW) k--;
              if (line) { lines.push(line); line = ""; }
              lines.push(w.slice(0, k) + "-"); w = w.slice(k);
            }
            const t = line ? line + " " + w : w;
            if (g.measureText(t).width > maxW && line) { lines.push(line); line = w; } else line = t;
          }
          if (line) lines.push(line);
          return lines;
        };
        const tags = (meta.genres || []).slice(0, 3).join(" \u00B7 ");
        const tagLines = tags ? wrap(tags.toUpperCase(), "15px " + SERIF).slice(0, 2) : [];
        const authorLines = wrap(meta.author || "", "italic 26px " + SERIF).slice(0, 2);
        const bottomTop = H - M - 40 - (tagLines.length ? 18 + tagLines.length * 20 : 0); // text must end above this
        // From the top of the title to the bottom of the last author line (as drawn below)
        const blockH = (n, sz) => sz + (n - 1) * sz * 1.18 + sz + 10 + 40 + (authorLines.length - 1) * 32 + 8;
        let size = 52, lines, top = M + bandH + 40;
        for (; size >= 20; size -= 2) {
          lines = wrap(meta.title, "bold " + size + "px " + SERIF);
          if (lines.length > 6) continue;
          const need = blockH(lines.length, size) + 6;
          if (top + need <= bottomTop) break;
          // Give the title room by trimming the pattern band (down to 140px)
          const spare = bottomTop - need - (M + 140 + 40);
          if (spare >= 0) { top = bottomTop - need; break; }
        }
        if (lines.length > 6) { lines = lines.slice(0, 6); lines[5] = lines[5].replace(/.{0,2}$/, "\u2026"); }
        if (top < M + bandH + 40) { g.fillStyle = "#fff"; g.fillRect(M, top - 40, W - 2 * M, M + bandH - (top - 40)); }

        g.fillStyle = "#000"; g.textAlign = "center"; g.textBaseline = "alphabetic";
        g.font = "bold " + size + "px " + SERIF;
        let y = top + size;
        for (const l of lines) { g.fillText(l, W / 2, y); y += size * 1.18; }
        // Rule + author
        y += 10 - size * 0.18;
        g.lineWidth = 2; g.beginPath(); g.moveTo(W / 2 - 60, y); g.lineTo(W / 2 + 60, y); g.stroke();
        y += 40;
        g.font = "italic 26px " + SERIF;
        for (const l of authorLines) { g.fillText(l, W / 2, y); y += 32; }
        // Fandom / genres and the site at the bottom
        if (tagLines.length) {
          g.font = "15px " + SERIF;
          let ty = H - M - 52 - (tagLines.length - 1) * 20;
          for (const l of tagLines) { g.fillText(l, W / 2, ty); ty += 20; }
        }
        g.font = "bold 14px " + SERIF;
        g.fillText(({ ao: "ARCHIVE OF OUR OWN", sh: "SCRIBBLE HUB", rr: "ROYAL ROAD", pw: "PAWCHIVE" })[meta.source] || "", W / 2, H - M - 14);

        const out = await new Promise((r) => c.toBlob(r, "image/jpeg", 0.85));
        return out ? new Uint8Array(await out.arrayBuffer()) : null;
      } catch (e) {
        log("Couldn't draw a cover (" + e.message + ")");
        return null;
      }
    }

    // ---- library and device settings (/.webnovels/)
    async function loadLibrary() {
      await ensureRoot();
      const t = await readSd(ROOT + "/" + LIB_FILE);
      if (t == null) return {};                       // a new install starts empty; old folders are not touched
      try { return JSON.parse(t); } catch (e) { return {}; }
    }
    async function saveLibrary(lib) {
      await ensureRoot();
      await uploadSd(ROOT, LIB_FILE, new Blob([JSON.stringify(lib, null, 1)], { type: "application/json" }));
    }
    async function loadConfig() {
      await ensureRoot();
      const t = await readSd(ROOT + "/" + CONFIG_FILE);
      let cfg = {};
      try { cfg = t ? JSON.parse(t) : {}; } catch (e) { cfg = {}; }
      const dir = validDownloadDir(cfg.downloadDir);
      cfg.downloadDir = dir || DEFAULT_DOWNLOAD_DIR;
      if (!t || dir !== cfg.downloadDir) await saveConfig(cfg);
      return cfg;
    }
    async function saveConfig(cfg) {
      await ensureRoot();
      await uploadSd(ROOT, CONFIG_FILE, new Blob([JSON.stringify(cfg, null, 1)], { type: "application/json" }));
    }

    // ---- the main job: download a fiction, or add its new chapters
    // opts: { fresh: re-download everything, range: {from, to} or null, images: keep chapter images,
    //         rebuild: rebuild the EPUB even when no chapter is missing (after a title/cover change),
    //         newCoverBytes: a re-encoded JPEG the user just picked (goes into the EPUB),
    //         newThumbBytes: the colour 128x192 thumbnail made from the same original image }
    async function sync(url, opts) {
      opts = opts || {};
      const site = sourceOf(url);
      const SRC = SOURCES[site];
      if (site === "sh") url = shSeriesUrl(url);
      if (site === "ao") url = aoWorkUrl(url);
      const id = fictionId(url);
      if (!id) throw new Error("Not a novel link: " + url);
      const lib = await loadLibrary();
      const prev = lib[id] || {};
      const wantedDir = opts.dir !== undefined ? opts.dir : readDownloadDir();
      const newBookDir = wantedDir || deviceConfig.downloadDir || DEFAULT_DOWNLOAD_DIR;
      if (!prev.file && wantedDir === null) {
        log("Download folder must start with / and use plain path characters; using " + newBookDir + ".");
      }
      const bookDir = prev.dir || (prev.file ? SRC.dir : newBookDir);
      await ensureRoot(bookDir);
      const range = opts.range || prev.range || null;

      // A fast update needs only the saved chapter ids/numbers. The EPUB itself is read only
      // when something must be rebuilt (new chapters, title/cover, fresh download).
      const hasMeta = Array.isArray(prev.ids) && Array.isArray(prev.chNums) &&
        prev.chNums.length === prev.ids.length && typeof prev.hasCover === "boolean" && Number.isFinite(prev.size);
      const have = new Map();
      const images = new Map();
      let coverBytes = null;
      let coverIsCustom = false;      // the bytes about to be built in came from the user's pick
      let thumbReady = false;         // /.webnovels/covers/<id>.jpg exists for this cover
      let oldTitle = null;            // the title inside the old EPUB, to notice a changed display title
      let oldCoverWasCustom = false; // the old EPUB's cover came from the user, not the site
      let oldCoverBytes = null;       // the old EPUB is the only copy of a picked cover
      let customSeries = String(prev.customSeries || "").trim();
      let customSeriesNumber = seriesNumberText(prev.customSeriesNumber) || "";
      let oldSize = hasMeta ? prev.size : 0; // its size is part of the firmware's cache dir name
      let oldSpine = hasMeta ? spineOf(!!prev.hasCover, prev.ids) : null; // saved list, no EPUB read
      if (hasMeta) {
        prev.ids.forEach((cid, i) => {
          const n = prev.chNums[i];
          have.set(cid, { id: cid, num: n, title: n != null ? "Chapter " + n : "Chapter", fast: true });
        });
      }
      const readEpub = async () => {
        if (!prev.file) return;
        have.clear();
        images.clear();
        // A save interrupted between delete and rename leaves only "<file>.new"
        const old = (await readSd(bookDir + "/" + prev.file, "blob")) || (await readSd(bookDir + "/" + prev.file + ".new", "blob"));
        if (!old) return;
        oldSize = old.size;
        try {
          const JSZip = await loadJSZip();
          const z = await JSZip.loadAsync(old);
          const info = JSON.parse(await z.file("META-INF/royalroad.json").async("string"));
          const cov = z.file("OEBPS/cover.jpg");
          oldTitle = info.title || null;
          oldCoverWasCustom = !!info.customCover;
          if (!hasMeta && !customSeries) {
            customSeries = String(info.series || "").trim();
            customSeriesNumber = seriesNumberText(info.seriesNumber) || "";
          }
          if (cov) oldCoverBytes = await cov.async("uint8array");
          if (!oldSpine) oldSpine = spineOf(!!cov, info.chapters.map((c) => c.id));
          if (!opts.fresh) {
            for (const c of info.chapters) {
              const f = z.file("OEBPS/" + c.file);
              if (f) have.set(c.id, { id: c.id, title: c.title, file: c.file, xhtml: await f.async("string") });
            }
            for (const f of z.file(/^OEBPS\/images\/[^/]+$/)) images.set(f.name.split("/").pop(), await f.async("uint8array"));
            // A cover the user cleared must not come back from the old EPUB
            if (oldCoverBytes && !prev.customCover && !oldCoverWasCustom) coverBytes = oldCoverBytes;
            log("Existing EPUB has " + have.size + " chapters.");
          }
        } catch (e) {
          log("Existing EPUB could not be read, rebuilding it (" + e.message + ")");
          have.clear();
          images.clear();
        }
      };
      // Entries saved before 0.7.10 have no chNums/hasCover/size: read the EPUB once, then save them.
      if (!hasMeta) await readEpub();

      log("Reading " + SRC.name + (site === "pw" ? " posts\u2026" : " novel page\u2026"));
      // A full chapter list is needed for a new book, or when the book doesn't cover its range yet
      // (a lowered range or a hole below the first chapter has to be read back to). Otherwise the
      // site can stop as soon as it reaches a chapter the book already has.
      const known = opts.fresh || !have.size || !updateCanStop(have, range) ? null : new Set(have.keys());
      const fic = await getFiction(url, known, range);
      if (fic.partial) {
        // Only the newest part of the list was read: keep the book's order, then add what's new
        const knownChapters = [...have.values()].map((c) => ({ id: c.id, title: c.title, url: null }));
        fic.chapters = knownChapters.concat(fic.chapters.filter((c) => !have.has(c.id)));
      }
      if (!fic.chapters.length) throw new Error("No chapters found on " + url + " (see " + ROOT + "/debug-last-page.html)");
      // The user's display title is only a label: the id, URL and chapter matching all stay the site's
      const displayTitle = prev.customTitle || fic.title;
      setStatus(displayTitle + " \u2014 " + fic.status + ", " + fic.total + " chapters online");

      // Chapter range: one given now wins, else the one remembered for this novel, else all.
      // The numbers are the chapter numbers the site shows, not positions in the list: a novel
      // whose earlier books were stubbed starts further in and its numbers have gaps.
      // "to" left empty means "up to the latest", so later updates keep adding new chapters.
      const from = range ? Math.max(1, range.from || 1) : 1;
      const wanted = chaptersInRange(fic.chapters, range);
      if (range && !wanted.length) {
        throw new Error("No chapter in the range " + from + "\u2013" + (range.to || "latest") +
          " \u2014 this novel lists " + fic.chapters.length + " chapters.");
      }
      if (range) log("Chapter range: " + from + "\u2013" + (range.to || "latest") + " (" + wanted.length + " chapters)");

      // File name: keep the existing one, avoid clashing with another novel of the same title
      let file = prev.file;
      if (!file) {
        file = safeName(fic.title) + ".epub";
        if (Object.keys(lib).some((k) => k !== id && lib[k].file === file && (lib[k].dir || DEFAULT_DOWNLOAD_DIR) === bookDir)) {
          file = safeName(fic.title) + " (" + id + ").epub";
        }
      }
      // The fast path needs no EPUB: ids and numbers come from the library. Only a missing
      // chapter list, new chapters, a title/cover/thumb rebuild or fresh download reads the book.
      const entry = (count, ids, nums, hasCover, size, custom, thumb) => ({
        title: displayTitle, siteTitle: fic.title, author: fic.author, url: fic.url, file, dir: bookDir, source: site,
        status: fic.status, chapters: count, online: fic.total, genres: fic.genres, coverUrl: fic.coverUrl, range,
        customTitle: prev.customTitle || null, customCover: custom, thumb: thumb || false,
        customSeries: customSeries || null, customSeriesNumber: customSeriesNumber || null,
        checked: nowIso(), ids, chNums: nums, hasCover: !!hasCover, size: size || 0,
        newCount: wanted.filter((c) => !have.has(c.id)).length,
      });
      let missing = wanted.filter((c) => !have.has(c.id));
      let force = opts.fresh || opts.rebuild || opts.newCoverBytes || opts.newThumbBytes ||
        (prev.customCover && prev.thumb !== 2) ||
        (!hasMeta && !!oldTitle && (oldTitle !== displayTitle || oldCoverWasCustom !== !!prev.customCover));
      if (hasMeta && (missing.length || force)) await readEpub();
      missing = wanted.filter((c) => !have.has(c.id));
      if (!missing.length && !force) {
        log("Up to date \u2014 " + have.size + " chapters in the book.");
        const ids = hasMeta ? prev.ids : [...have.keys()];
        const nums = hasMeta ? prev.chNums : ids.map((cid) => chapterNum(have.get(cid).title));
        lib[id] = entry(have.size, ids, nums, hasMeta ? prev.hasCover : (oldSpine && oldSpine[0] === "#cover"),
          hasMeta ? prev.size : oldSize, !!prev.customCover, prev.thumb);
        await saveLibrary(lib);
        return { added: 0, total: have.size };
      }

      // Cover order: the new pick from this page, the old EPUB's cover when it was the user's,
      // then the site's, then a drawn one. A cleared pick is skipped, so the site's cover returns.
      if (opts.newCoverBytes) { coverBytes = opts.newCoverBytes; coverIsCustom = true; }
      else if (prev.customCover && oldCoverBytes) { coverBytes = oldCoverBytes; coverIsCustom = true; }
      else if (prev.customCover) log("Your custom cover is missing from the old EPUB; using the site's.");
      if (!coverBytes) coverBytes = await makeCover(fic.coverUrl);
      if (!coverBytes) {
        coverBytes = await generateCover(Object.assign({}, fic, { source: site, title: displayTitle }));
        if (coverBytes) log("No cover on " + SRC.name + ", so one was drawn for this book.");
      }
      thumbReady = coverIsCustom && !opts.newCoverBytes && prev.thumb === 2;

      // A saved display title or cover that the old EPUB doesn't carry yet is applied even when
      // there is no new chapter, so an Update never looks like it ignored the change.
      if (missing.length) log(missing.length + " chapter(s) " + (missing[0].doc ? "to add." : "to download.") +
        (site === "sh" ? " Scribble Hub asks for a few seconds between pages, so this takes a while." : ""));
      else log("Rebuilding the EPUB with your title and cover\u2026");

      const save = async (final) => {
        const ordered = bookOrder(fic.chapters, have);
        const meta = Object.assign({}, fic, { title: displayTitle, updated: nowIso(), range, publisher: SRC.name, customCover: coverIsCustom,
          series: customSeries, seriesNumber: customSeriesNumber });
        log((final ? "Building" : "Saving progress:") + " EPUB with " + ordered.length + " chapters\u2026");
        const blob = await buildEpub(meta, ordered, coverBytes, images);
        const storedBookPath = bookDir + "/" + file;
        const actualBookPath = (await resolveBookPath(bookDir, file)) || storedBookPath;
        const state = oldSpine ? await readReaderState(actualBookPath, storedBookPath, oldSize) : null;
        log("Sending " + Math.round(blob.size / 1024) + " KB to the reader\u2026");
        await uploadSd(bookDir, file, blob);
        if (coverIsCustom && !thumbReady) {
          try {
            const thumb = opts.newThumbBytes || await toThumb(new Blob([coverBytes], { type: "image/jpeg" }));
            if (thumb) {
              if (!opts.newThumbBytes) log("Card thumbnail rebuilt from the EPUB cover; re-pick the cover if you want it in colour.");
              await ensureRoot(COVERS_DIR);
              await uploadSd(COVERS_DIR, thumbName(id), new Blob([thumb], { type: "image/jpeg" }));
              thumbReady = true;
            }
          } catch (e) { log("Cover thumbnail skipped (" + e.message + ")"); }
        }
        if (!coverIsCustom) thumbReady = false;
        const newSpine = spineOf(!!coverBytes, ordered.map((c) => c.id));
        if (state) {
          // Same chapter, found by id, even if chapters were inserted or a cover appeared
          const fromSpine = oldSpine;
          const mapIdx = (i) => { const at = newSpine.indexOf(fromSpine[i]); return at >= 0 ? at : Math.min(i, newSpine.length - 1); };
          const describe = (idx) => { const ch = ordered[idx - (newSpine.length - ordered.length)]; return ch ? " (" + ch.title + ")" : ""; };
          await restoreReaderState(actualBookPath, state, mapIdx, describe, blob.size);
        }
        oldSpine = newSpine; // a later checkpoint replaces this version
        lib[id] = entry(ordered.length, ordered.map((c) => c.id), ordered.map((c) => chapterNum(c.title)),
          !!coverBytes, blob.size, coverIsCustom, coverIsCustom && thumbReady ? 2 : false);
        await saveLibrary(lib);
      };

      const imgCtx = opts.images === false ? null : { images, failed: new Set() };
      const chapterHeaders = site === "sh" ? shHeaders(fic.url) : null;
      let added = 0;
      for (let i = 0; i < missing.length; i++) {
        const c = missing[i];
        if (stopRequested) { log("Stopped."); break; }
        setStatus("Chapter " + (i + 1) + "/" + missing.length + ": " + c.title);
        let bodyX = null;
        const fetched = !c.doc; // AO3's full-work page already brought every chapter's text
        for (let attempt = 1; attempt <= 3 && bodyX == null; attempt++) {
          try {
            const doc = c.doc || (site === "ao" ? await aoChapterDoc(c) : await fetchDoc(c.url, chapterHeaders));
            bodyX = await parseChapter(doc, imgCtx, site);
          }
          catch (e) {
            if (attempt === 3) throw new Error("Chapter \"" + c.title + "\": " + e.message);
            log("Retrying \"" + c.title + "\" (" + e.message + ")");
            await sleep(SRC.delay * 3 * attempt);
          }
        }
        delete c.doc;
        const fileName = "ch-" + c.id + ".xhtml";
        have.set(c.id, { id: c.id, title: c.title, file: fileName, xhtml: chapterPage(c, bodyX) });
        added++;
        if (added % CHECKPOINT_EVERY === 0 && i < missing.length - 1) await save(false);
        if (fetched && i < missing.length - 1) await sleep(SRC.delay);
      }
      if (added || force) await save(true);
      log("Done: " + added + " new chapter(s), " + have.size + " in the book \u2192 " + bookDir + "/" + file);
      return { added, total: have.size };
    }

    // ------------------------------------------------------------ UI
    const LISTS = [["trending", "Trending"], ["best-rated", "Best Rated"], ["rising-stars", "Rising Stars"],
      ["weekly-popular", "Popular This Week"], ["latest-updates", "Latest Updates"],
      ["active-popular", "Popular Ongoing"], ["complete", "Popular Completed"]];
    const GENRES = [["", "All genres"], ["action", "Action"], ["adventure", "Adventure"], ["comedy", "Comedy"],
      ["contemporary", "Contemporary"], ["drama", "Drama"], ["fantasy", "Fantasy"], ["historical", "Historical"],
      ["horror", "Horror"], ["mystery", "Mystery"], ["psychological", "Psychological"], ["romance", "Romance"],
      ["satire", "Satire"], ["sci_fi", "Sci-fi"], ["tragedy", "Tragedy"], ["litrpg", "LitRPG"],
      ["progression", "Progression"], ["gamelit", "GameLit"]];
    const opt = (pairs) => pairs.map(([v, t]) => '<option value="' + v + '">' + t + "</option>").join("");

    container.innerHTML =
      '<div class="rr">' +
      "<style>.rr input{width:100%;box-sizing:border-box;padding:8px;margin:4px 0}.rr button{padding:6px 10px;margin:2px 4px 2px 0}" +
      ".rr .card{border:1px solid #8884;border-radius:6px;padding:8px;margin:8px 0}.rr .muted{opacity:.7;font-size:.9em}" +
      ".rr pre{white-space:pre-wrap;max-height:160px;overflow:auto;font-size:.85em;background:#8881;padding:6px;margin:4px 0}" +
      ".rr .blurb{display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden;cursor:pointer}" +
      ".rr .opts input[type=number]{width:5.5em;display:inline-block;margin:4px 2px}.rr .opts label{display:block;margin:4px 0}" +
      ".rr .opts input[type=checkbox]{width:auto;display:inline;margin:0 4px 0 0}.rr .tags{font-size:.85em;opacity:.8}" +
      ".rr select{padding:6px;margin:3px 4px 3px 0;max-width:100%}.rr .browse{margin:6px 0}" +
      ".rr .card::after{content:'';display:block;clear:both}" +
      ".rr img.cover{float:left;width:64px;height:96px;object-fit:cover;border-radius:4px;margin:0 10px 4px 0;background:#8882}" +
      ".rr .new{font-weight:bold;opacity:1}.rr #rr-linkbox{margin:6px 0}" +
      ".rr .edit{margin-top:6px;border-top:1px solid #8884;padding-top:6px}" +
      ".rr .edit .custom-title{width:60%;display:inline-block}.rr .edit input[type=file]{width:auto;padding:0;margin:4px 0}" +
      ".rr .edit .cover-url{width:60%;display:inline-block}" +
      ".rr .edit .muted{font-size:.85em}.rr .edit br{line-height:2}" +
      ".rr .blurb.open{display:block;-webkit-line-clamp:unset;overflow:visible}.rr #rr-status{font-weight:bold;opacity:1}" +
      ".rr .author-name{text-transform:capitalize}</style>" +
      "<h2>Web Novel Reloaded</h2>" +
      '<select id="rr-src"><option value="rr">Royal Road</option><option value="sh">Scribble Hub</option><option value="ao">AO3</option>' +
      '<option value="pw">Pawchive</option></select>' +
      '<input id="rr-q" placeholder="Search a title, or paste a novel link"/>' +
      '<div id="rr-pwbox" style="display:none">' +
      '<input id="rr-author" placeholder="Author: name, creator id, or creator link"/>' +
      '<input id="rr-filter" placeholder="Filter: series title (optional)"/>' +
      '<div class="muted" style="margin:4px 0">A name in Author searches Pawchive\'s creator list, saved on the reader at /.webnovels/authors.json. The first name search downloads it once (~16 MB) if that file is missing; later searches use the saved copy. ' +
      '<span id="rr-author-info">not downloaded yet</span> <button id="rr-author-refresh">Refresh authors</button></div></div>' +
      '<button id="rr-go">Search</button><button id="rr-stop">Stop</button>' +
      '<div class="browse" id="rr-browsebox">Browse <select id="rr-list">' + opt(LISTS) + '</select><select id="rr-genre">' + opt(GENRES) +
      '</select><select id="rr-st">' + opt([["", "Any status"], ["ONGOING", "Ongoing"], ["COMPLETED", "Completed"]]) +
      '</select><button id="rr-browse">Browse</button></div>' +
      '<div class="opts">Chapters <input id="rr-from" type="number" min="1" placeholder="from"/>' +
      ' to <input id="rr-to" type="number" min="1" placeholder="latest"/>' +
      '<label>Download folder <input id="rr-dir" placeholder="/Books"/></label>' +
      '<div class="muted">Only new downloads use this folder; existing books stay where they are. ' +
      "Stored in /.webnovels/config.json, default /Books.</div>" +
      '<label><input id="rr-img" type="checkbox"/> Include chapter images</label>' +
      '<div class="muted">Leave the range empty for the whole novel, or what you set before. Empty "to" keeps adding new chapters. ' +
      "The status filter applies to search and browse results.</div></div>" +
      '<p id="rr-status" class="muted"></p><pre id="rr-log"></pre>' +
      '<div id="rr-res"></div><button id="rr-more" style="display:none">Show more</button>' +
      '<h3>My novels</h3><div id="rr-lib" class="muted">Loading\u2026</div>' +
      '<button id="rr-check">Check all</button><button id="rr-all">Update all</button><button id="rr-link">Update link</button>' +
      '<div id="rr-linkbox" style="display:none"></div>' +
      '<p class="muted">Keep this page open and the reader awake while it works.</p></div>';

    const $ = (id) => container.querySelector("#" + id);
    const log = (m) => { const el = $("rr-log"); el.textContent += m + "\n"; el.scrollTop = el.scrollHeight; };
    const setStatus = (m) => { $("rr-status").textContent = m; };
    let busy = false;
    let stopRequested = false;

    // Options from the controls under the search box
    const imagesOn = () => $("rr-img").checked;
    try { $("rr-img").checked = localStorage.getItem("rr-images") !== "0"; } catch (e) { $("rr-img").checked = true; }
    $("rr-img").onchange = () => { try { localStorage.setItem("rr-images", imagesOn() ? "1" : "0"); } catch (e) { /* ignore */ } };
    function readRange() {
      const f = parseInt($("rr-from").value, 10), t = parseInt($("rr-to").value, 10);
      if (!f && !t) return null;
      return { from: f > 0 ? f : 1, to: t > 0 ? t : null };
    }
    function readDownloadDir() { return validDownloadDir($("rr-dir").value); }
    let deviceConfig = { downloadDir: DEFAULT_DOWNLOAD_DIR };
    async function initConfig() {
      try { deviceConfig = await loadConfig(); } catch (e) { log("Couldn't read the device settings: " + e.message); }
      $("rr-dir").value = deviceConfig.downloadDir;
    }
    $("rr-dir").onchange = async () => {
      const dir = readDownloadDir();
      if (!dir) {
        log("Download folder must start with / and use plain path characters; keeping " + deviceConfig.downloadDir + ".");
        $("rr-dir").value = deviceConfig.downloadDir;
        return;
      }
      $("rr-dir").value = dir;
      deviceConfig = Object.assign({}, deviceConfig, { downloadDir: dir });
      try { await saveConfig(deviceConfig); log("Download folder saved: " + dir); }
      catch (e) { log("Couldn't save the download folder: " + e.message); }
    };
    const options = () => ({ range: readRange(), images: imagesOn(), dir: readDownloadDir() });
    const site = () => $("rr-src").value;
    try { const v = localStorage.getItem("rr-src"); if (v === "sh" || v === "ao" || v === "pw") $("rr-src").value = v; } catch (e) { /* ignore */ }

    // ---- author search: a compact creator index on the card (/.webnovels/authors.json)
    // It is read once per page load and kept in memory for the session. A missing file is built
    // from /api/v1/creators once, saved back to the card, and the 16 MB temp file is deleted.
    let authorIndex = null;         // { built, list: [{ name (lowercase), service, id, updated, favorited }] }
    let authorBuilding = null;
    function renderAuthorInfo() {
      const el = $("rr-author-info");
      if (!el) return;
      el.textContent = authorIndex
        ? authorIndex.list.length.toLocaleString() + " names, built " +
          String(authorIndex.built || "").slice(0, 16).replace("T", " ") + " UTC"
        : "not downloaded yet";
    }
    async function loadAuthorFile() {
      if (authorIndex) return authorIndex;
      const t = await readSd(ROOT + "/" + AUTHORS_FILE);
      if (t) {
        try {
          const data = JSON.parse(t);
          const list = authorsFromFile(data);
          if (list.length) { authorIndex = { built: data.built || "", list }; renderAuthorInfo(); return authorIndex; }
        } catch (e) { log("The saved author list is unreadable; downloading it again."); }
      }
      return null;
    }
    async function ensureAuthorIndex(force) {
      if (!force && (await loadAuthorFile())) return authorIndex;
      if (authorBuilding) return authorBuilding;
      authorBuilding = (async () => {
        log("Downloading Pawchive's author list (one time, ~16 MB); it is saved on the reader after this.");
        setStatus("Downloading the author list (one time, ~16 MB)\u2026");
        let dest = null;
        try {
          dest = await fetchToTmp(PW_API + "/creators", "creators.json", pwJsonHeaders(),
            (bytes) => setStatus("Downloading the author list\u2026 " + Math.round(bytes / 1048576) + " MB of ~16 MB"));
          const text = await readMaybeGzip(dest);
          if (!text) throw new Error("could not read the downloaded author list");
          const list = authorsFromCreators(JSON.parse(text));
          if (!list.length) throw new Error("the author list came back empty");
          const built = nowIso();
          await uploadSd(ROOT, AUTHORS_FILE, new Blob([JSON.stringify(authorsToFile(list, built))], { type: "application/json" }));
          authorIndex = { built, list };
          renderAuthorInfo();
          log("Author list ready: " + list.length.toLocaleString() + " names, saved on the reader.");
          return authorIndex;
        } finally {
          if (dest) await deleteSd([dest]); // the 16 MB JSON is only a temp file
          authorBuilding = null;
        }
      })();
      return authorBuilding;
    }
    function updateSource() {
      const pw = site() === "pw";
      $("rr-q").style.display = pw ? "none" : "";
      $("rr-pwbox").style.display = pw ? "" : "none";
      $("rr-browsebox").style.display = site() === "rr" ? "" : "none";
      if (pw) renderAuthorInfo();
    }
    $("rr-src").onchange = () => { updateSource(); try { localStorage.setItem("rr-src", site()); } catch (e) { /* ignore */ } };
    updateSource();
    initConfig();

    async function job(fn) {
      if (busy) return log("Already working \u2014 wait or press Stop.");
      busy = true; stopRequested = false;
      let lock = null;
      try { lock = navigator.wakeLock ? await navigator.wakeLock.request("screen") : null; } catch (e) { /* optional */ }
      try { await fn(); }
      catch (e) { log("Error: " + e.message); setStatus("Failed \u2014 see log."); }
      finally {
        await deleteSd([TMP + "/page.html", TMP + "/cover.bin", TMP + "/img.bin", TMP + "/api.json", TMP]);
        if (lock) lock.release().catch(() => {});
        busy = false;
        renderLibrary();
      }
    }

    function card(f, inLib) {
      const d = document.createElement("div");
      d.className = "card";
      const coverUrl = f.coverUrl || (inLib && inLib.coverUrl) || "";
      // A saved custom cover has a small card thumbnail in the hidden internal folder
      const coverSrc = inLib && inLib.customCover && inLib.thumb
        ? "/download?path=" + encodeURIComponent(COVERS_DIR + "/" + thumbName(f.id))
        : coverUrl;
      const badge = inLib && inLib.newCount != null
        ? (inLib.newCount > 0 ? ' \u00B7 <span class="new">' + inLib.newCount + " new</span>" : " \u00B7 up to date") : "";
      d.innerHTML =
        (coverSrc && !/nocover/i.test(coverSrc)
          ? '<img class="cover" loading="lazy" referrerpolicy="no-referrer" alt="" src="' + esc(coverSrc) + '"/>' : "") +
        '<b class="title">' + esc(f.title) + "</b>" + (f.author ? ' <span class="muted author">by ' + esc(f.author) + "</span>" : "") +
        '<div class="muted">' + ({ sh: "Scribble Hub \u00B7 ", ao: "AO3 \u00B7 ", pw: "Pawchive \u00B7 " }[f.source || (inLib && inLib.source)] || "") + esc(f.status || "UNKNOWN") +
        (f.chapters != null ? " \u00B7 " + f.chapters + " " + ((f.source || (inLib && inLib.source)) === "pw" ? "posts" : "chapters") : "") +
        (f.pages ? " \u00B7 " + f.pages + " pages" : "") +
        (inLib && inLib.chapters != null ? " \u00B7 you have " + inLib.chapters + (inLib.online ? " of " + inLib.online : "") : "") +
        (inLib && inLib.range ? " \u00B7 range " + (inLib.range.from || 1) + "\u2013" + (inLib.range.to || "latest") : "") +
        badge + "</div>" +
        (f.genres && f.genres.length ? '<div class="tags">' + esc(f.genres.join(" \u00B7 ")) + "</div>" : "") +
        (f.blurb ? '<div class="blurb" title="Tap to expand">' + esc(f.blurb) + (f.blurb.length >= 400 ? "\u2026" : "") + "</div>" : "");
      const cv = d.querySelector("img.cover");
      if (cv) cv.onerror = () => cv.remove(); // no cover, or no internet on this phone
      if (f.nameFor) {
        // Pawchive: the creator's name comes from a second request, so fill it in when it arrives
        pwCreatorName(f.nameFor.service, f.nameFor.creator).then((name) => {
          const a = d.querySelector(".author");
          if (a) a.textContent = "by " + name;
          if (f.titleFromName) { const t = d.querySelector(".title"); if (t) t.textContent = name; }
        }).catch(() => { /* keep the number */ });
      }
      const bl = d.querySelector(".blurb");
      if (bl) bl.onclick = () => bl.classList.toggle("open");
      const b = document.createElement("button");
      b.textContent = inLib ? "Update" : "Download";
      b.onclick = () => { showProgress(); job(() => sync(f.url, options())); };
      d.appendChild(b);
      if (inLib) {
        const r = document.createElement("button");
        r.textContent = "Re-download all";
        r.onclick = () => { if (confirm("Download every chapter again?")) job(() => sync(f.url, Object.assign(options(), { fresh: true }))); };
        d.appendChild(r);

        // Per-book display title, cover, and series metadata. The title and cover are labels only:
        // the book's id, URL, file name and chapter ids stay the site's. Series overrides are
        // written to the EPUB (calibre:series / calibre:series_index) and cached in library.json.
        const ed = document.createElement("div");
        ed.className = "edit";
        ed.innerHTML =
          '<input class="custom-title" placeholder="' + esc(inLib.siteTitle || f.title) + '" value="' + esc(inLib.customTitle || "") + '"/>' +
          '<button class="save-title">Save title</button><button class="site-title">Use site title</button><br/>' +
          '<input class="custom-series" placeholder="Series (optional)" value="' + esc(inLib.customSeries || "") + '"/>' +
          '<input class="custom-series-number" inputmode="decimal" placeholder="Series number (e.g. 2 or 2.5)" value="' + esc(inLib.customSeriesNumber || "") + '"/>' +
          '<button class="save-series">Save series</button><button class="clear-series">Clear series</button><br/>' +
          '<label class="muted">Cover image <input class="cover-file" type="file" accept="image/*"/></label>' +
          '<input class="cover-url" placeholder="or paste an image URL"/>' +
          '<button class="cover-url-save">Use image URL</button>' +
          '<button class="site-cover">Use site cover</button>' +
          '<div class="muted">Saving rebuilds this EPUB. Series is written as the reader\'s series metadata (calibre:series / calibre:series_index). ' +
          "The title, cover and series are labels for your library; the book keeps its id, URL and chapters. Clearing title or cover brings the site's back.</div>";
        d.appendChild(ed);
        const saveLib = async (mutate) => {
          const all = await loadLibrary();
          const e = all[f.id];
          if (!e) return null;
          mutate(e);
          await saveLibrary(all);
          return e;
        };
        const rebuild = () => { showProgress(); job(() => sync(f.url, Object.assign(options(), { rebuild: true }))); };
        const rebuildWithCover = (bytes, thumbBytes) => {
          log("Cover ready; rebuilding the EPUB\u2026");
          showProgress();
          job(() => sync(f.url, Object.assign(options(), { rebuild: true, newCoverBytes: bytes, newThumbBytes: thumbBytes })));
        };
        ed.querySelector(".save-title").onclick = async () => {
          const v = ed.querySelector(".custom-title").value.trim();
          if (!v) return log("Type a display title first, or tap Use site title.");
          const e = await saveLib((x) => { x.customTitle = v; x.title = v; });
          if (!e) return;
          const t = d.querySelector(".title");
          if (t) t.textContent = v;
          log("Display title saved.");
          rebuild();
        };
        ed.querySelector(".site-title").onclick = async () => {
          const e = await saveLib((x) => { delete x.customTitle; if (x.siteTitle) x.title = x.siteTitle; });
          if (!e) return;
          const t = d.querySelector(".title");
          if (t) t.textContent = e.siteTitle || e.title;
          log("Using the site's title again.");
          rebuild();
        };
        ed.querySelector(".save-series").onclick = async () => {
          const name = ed.querySelector(".custom-series").value.trim();
          const rawNum = ed.querySelector(".custom-series-number").value.trim();
          if (!name) return log("Type a series name first, or tap Clear series.");
          const num = rawNum ? seriesNumberText(rawNum) : null;
          if (rawNum && num == null) return log("Series number must be a number such as 2 or 2.5.");
          const e = await saveLib((x) => {
            x.customSeries = name;
            if (num == null) delete x.customSeriesNumber; else x.customSeriesNumber = num;
          });
          if (!e) return;
          log("Series metadata saved.");
          rebuild();
        };
        ed.querySelector(".clear-series").onclick = async () => {
          const e = await saveLib((x) => { delete x.customSeries; delete x.customSeriesNumber; });
          if (!e) return;
          log("Series metadata cleared.");
          rebuild();
        };
        ed.querySelector(".cover-file").onchange = async (ev) => {
          const file = ev.target.files && ev.target.files[0];
          if (!file) return;
          setStatus("Preparing your cover\u2026");
          try {
            // A real JPEG for the EPUB (grayscale) and a colour card thumbnail from the original
            const bytes = await toJpeg(file, 1200, 1800, 0.85, true);
            const thumb = await toThumb(file);
            if (!bytes || !thumb) throw new Error("couldn't read that image");
            rebuildWithCover(bytes, thumb);
          } catch (err) { log("Cover not saved: " + err.message); }
        };
        ed.querySelector(".cover-url-save").onclick = async () => {
          const url = ed.querySelector(".cover-url").value.trim();
          if (!url) return log("Paste an image URL first.");
          setStatus("Fetching your cover image\u2026");
          try {
            // The browser can't fetch other sites (CORS), so the reader downloads it to the card.
            const blob = await fetchBlob(url, "cover.bin");
            if (!blob || !blob.size) throw new Error("the URL returned no image");
            if (blob.size > 8 * 1024 * 1024) throw new Error("the image is larger than 8 MB"); // cap the decode
            const bytes = await toJpeg(blob, 1200, 1800, 0.85, true);
            const thumb = await toThumb(blob);
            if (!bytes || !thumb) throw new Error("couldn't read that image");
            ed.querySelector(".cover-url").value = "";
            rebuildWithCover(bytes, thumb);
          } catch (err) { log("Cover not saved: " + err.message); }
        };
        ed.querySelector(".site-cover").onclick = async () => {
          const e = await saveLib((x) => { delete x.customCover; delete x.thumb; });
          if (!e) return;
          await deleteSd([COVERS_DIR + "/" + thumbName(f.id)]);
          log("Using the site's cover again.");
          rebuild();
        };
      }
      return d;
    }

    async function renderLibrary() {
      const lib = await loadLibrary();
      const box = $("rr-lib");
      box.innerHTML = "";
      const ids = Object.keys(lib);
      if (!ids.length) { box.textContent = "Nothing downloaded yet."; return; }
      ids.sort((a, b) => lib[a].title.localeCompare(lib[b].title))
        .forEach((id) => box.appendChild(card(Object.assign({ id }, lib[id], { chapters: null }), lib[id])));
    }

    // ---- results (search or browse): 5 at a time, fetching the next Royal Road page when needed
    const PAGE = 5;
    let src = null, results = [], seen = new Set(), resultsLib = {}, shown = 0;
    const statusWanted = () => $("rr-st").value;

    async function startResults(pageUrl, label, parser) {
      const want = statusWanted();
      src = { pageUrl, parser: parser || parseSearch, page: 0, done: false, filter: (f) => !want || f.status === want };
      results = []; seen = new Set(); shown = 0;
      resultsLib = await loadLibrary();
      $("rr-res").innerHTML = "";
      $("rr-more").style.display = "none";
      setStatus(label + "\u2026");
      await fillResults();
      setStatus(results.length ? label + (want ? " (" + want.toLowerCase() + ")" : "")
        : "Nothing found" + (want ? " with that status" : "") + ".");
    }
    async function fillResults() {
      // Pages can be filtered down to few or no matches, so read up to 3 pages per tap.
      for (let reads = 0; results.length < shown + PAGE && !src.done && reads < 3 && !stopRequested; reads++) {
        src.page++;
        const list = await src.parser(src.pageUrl(src.page));
        const fresh = list.filter((f) => f.id && !seen.has(f.id));
        fresh.forEach((f) => seen.add(f.id));
        // Pawchive says whether more posts exist; a page can repeat series already shown
        if (!fresh.length && list.more !== true) src.done = true;
        results.push(...fresh.filter(src.filter));
      }
      const res = $("rr-res");
      results.slice(shown, shown + PAGE).forEach((f) => res.appendChild(card(f, resultsLib[f.id])));
      shown = Math.min(results.length, shown + PAGE);
      const more = $("rr-more");
      more.style.display = shown < results.length || !src.done ? "" : "none";
      more.textContent = shown < results.length ? "Show more (" + (results.length - shown) + " ready)" : "Show more";
    }
    $("rr-more").onclick = () => job(fillResults);

    // The existing creator-link path: one posts request, then one card per series. A filter is the
    // server-side series query, so it never reads the whole feed.
    async function openPawchiveCreator(service, creator, filter) {
      const lib = await loadLibrary();
      $("rr-res").innerHTML = "";
      $("rr-more").style.display = "none";
      setStatus(filter ? "Filtering the creator's series\u2026" : "Opening the creator's series\u2026");
      const q = filter ? "?q=" + encodeURIComponent(filter) : "";
      const posts = await pwGet(PW_API + "/" + service + "/user/" + creator + q);
      const list = await pwCards(pwGroups(Array.isArray(posts) ? posts : []));
      list.forEach((f) => $("rr-res").appendChild(card(f, lib[f.id])));
      setStatus(list.length ? "" : filter ? "No series of that creator matches \u201C" + filter + "\u201D." : "No series found for that creator.");
    }

    // A pasted Pawchive link from another source's search box: one series or the creator's series
    async function openPawchiveLink(q) {
      $("rr-more").style.display = "none";
      const url = q.startsWith("http") ? q : "https://" + q.replace(/^\/+/, "");
      setStatus("Opening link\u2026");
      const series = pwParts(url);
      if (series) {
        const lib = await loadLibrary();
        $("rr-res").innerHTML = "";
        const list = [await pwSeriesCard(series.service, series.creator, series.series)];
        list.forEach((f) => $("rr-res").appendChild(card(f, lib[f.id])));
        setStatus("");
      } else {
        const c = pwCreator(url);
        if (!c) throw new Error("Not a Pawchive link: " + url);
        await openPawchiveCreator(c.service, c.creator);
      }
    }

    async function pawchivePostSearch(q) {
      const base = PW_API + "/posts?q=" + encodeURIComponent(q);
      await startResults((n) => base + (n > 1 ? "&o=" + (n - 1) * PW_PAGE : ""),
        "Pawchive results for \u201C" + q + "\u201D", pwParseSearch);
    }

    const updatedDate = (a) => (a.updated ? new Date(a.updated * 1000).toISOString().slice(0, 10) : "");
    function authorCard(a, filter) {
      const d = document.createElement("div");
      d.className = "card";
      const facts = [];
      if (a.updated) facts.push("updated " + updatedDate(a));
      if (a.favorited != null) facts.push(Number(a.favorited).toLocaleString() + " favorites");
      d.innerHTML = '<b class="title author-name">' + esc(a.name) + "</b>" +
        '<div class="muted">Pawchive \u00B7 ' + esc(a.service) + "</div>" +
        (facts.length ? '<div class="muted">' + esc(facts.join(" \u00B7 ")) + "</div>" : "");
      const b = document.createElement("button");
      b.textContent = "Open";
      b.onclick = () => job(() => openPawchiveCreator(a.service, a.id, filter));
      d.appendChild(b);
      return d;
    }

    function showAuthorChoices(matches, filter, total, label) {
      $("rr-res").innerHTML = "";
      $("rr-more").style.display = "none";
      const shown = matches.slice(0, 10);
      shown.forEach((a) => $("rr-res").appendChild(authorCard(a, filter)));
      setStatus(label + (total > shown.length ? " \u2014 showing the first " + shown.length : "") +
        " \u2014 pick one" + (filter ? " (filter: \u201C" + filter + "\u201D)" : "") + ".");
    }

    async function lookupAuthorId(id, filter) {
      setStatus("Looking up creator id " + id + "\u2026");
      const found = [];
      for (const service of ["patreon", "fanbox"]) {
        try {
          const p = await pwGet(PW_API + "/" + service + "/user/" + id + "/profile");
          if (p && (p.id != null || p.name)) {
            found.push({ name: String(p.name || p.public_id || id), service, id: String(p.id != null ? p.id : id) });
          }
        } catch (e) { log("No " + service + " profile for id " + id + " (" + e.message + ")."); }
      }
      if (!found.length) { setStatus("No creator with id " + id + " on patreon or fanbox."); return; }
      if (found.length === 1) { await openPawchiveCreator(found[0].service, found[0].id, filter); return; }
      showAuthorChoices(found, filter, found.length, "Same id on patreon and fanbox");
    }

    async function lookupAuthorName(name, filter) {
      let idx = null;
      try { idx = await ensureAuthorIndex(false); }
      catch (e) {
        log("Author search isn't available (" + e.message + "). Searching Pawchive posts for \u201C" + (filter || name) + "\u201D instead.");
        await pawchivePostSearch(filter || name);
        return;
      }
      const matches = authorMatches(idx.list, name, "any", 0);
      if (!matches.length) {
        setStatus("No creator named \u201C" + name + "\u201D in the saved list. Paste the creator link or type the id.");
        return;
      }
      if (matches.length === 1) { await openPawchiveCreator(matches[0].service, matches[0].id, filter); return; }
      showAuthorChoices(authorCandidates(matches, name, 10), filter, matches.length, matches.length + " matching creators");
    }

    async function pawchiveSearch(author, filter) {
      if (!author && filter) { await pawchivePostSearch(filter); return; } // no author: the post search
      const link = pwCreator(author);
      if (link) {
        // A pasted series link still opens that series; a creator link opens the feed (or q=filter)
        if (!filter && pwParts(author)) { await openPawchiveLink(author); return; }
        await openPawchiveCreator(link.service, link.creator, filter);
        return;
      }
      if (/^\d+$/.test(author)) { await lookupAuthorId(author, filter); return; }
      await lookupAuthorName(author, filter);
    }

    $("rr-author-refresh").onclick = () => job(async () => {
      const data = await ensureAuthorIndex(true);
      log("Author list refreshed: " + data.list.length.toLocaleString() + " names.");
      setStatus("Author list refreshed (" + data.list.length.toLocaleString() + " names).");
      if (site() === "pw") {
        const author = $("rr-author").value.trim(), filter = $("rr-filter").value.trim();
        if (author || filter) await pawchiveSearch(author, filter);
      }
    });

    $("rr-go").onclick = () => job(async () => {
      if (site() === "pw") {
        const author = $("rr-author").value.trim(), filter = $("rr-filter").value.trim();
        if (!author && !filter) { setStatus("Enter an author, a filter, or both."); return; }
        await pawchiveSearch(author, filter);
        return;
      }
      const q = $("rr-q").value.trim();
      if (!q) return;
      if (/pawchive\.pw\//i.test(q)) { await openPawchiveLink(q); return; }
      if (/scribblehub\.com\/(series|read)\//i.test(q)) {
        const lib = await loadLibrary();
        $("rr-res").innerHTML = "";
        $("rr-more").style.display = "none";
        let url = q.startsWith("http") ? q : "https://" + q.replace(/^\/+/, "");
        const rm = url.match(/\/read\/(\d+)-([^/]+)/); // a chapter link: go to its series
        if (rm) url = SH + "/series/" + rm[1] + "/" + rm[2] + "/";
        setStatus("Opening link\u2026");
        const f = await shPeek(url);
        $("rr-res").appendChild(card({ id: f.id, source: "sh", title: f.title, author: f.author, url: f.url, status: f.status,
          chapters: f.total, genres: f.genres, coverUrl: f.coverUrl, blurb: f.descriptionText.slice(0, 400) }, lib[f.id]));
        setStatus("");
        return;
      }
      if (/(archiveofourown\.org|ao3\.org)\/works\/\d+/i.test(q)) {
        const lib = await loadLibrary();
        $("rr-res").innerHTML = "";
        $("rr-more").style.display = "none";
        const url = aoWorkUrl(q);
        setStatus("Opening link\u2026");
        const wu = aoAdult(url);
        const doc = await fetchDoc(wu);
        aoCheckOpen(doc, wu);
        const f = aoMeta(doc, url);
        $("rr-res").appendChild(card({ id: f.id, source: "ao", title: f.title, author: f.author, url: f.url, status: f.status,
          chapters: f.total, genres: f.genres, blurb: f.descriptionText.slice(0, 400) }, lib[f.id]));
        setStatus("");
        return;
      }
      if (/royalroad\.com\/fiction\/\d+/.test(q)) {
        const lib = await loadLibrary();
        $("rr-res").innerHTML = "";
        $("rr-more").style.display = "none";
        const m = q.match(/royalroad\.com\/fiction\/(\d+)(?:\/([^/?#\s]+))?/i);
        const url = RR + "/fiction/" + m[1] + (m[2] ? "/" + m[2] : "");
        setStatus("Opening link\u2026");
        const f = parseFiction(await fetchDoc(url), url);
        if (!f.chapters.length) throw new Error("That page didn't look like a Royal Road fiction (no chapter list). Saved it as " + ROOT + "/debug-last-page.html.");
        $("rr-res").appendChild(card({ id: f.id, title: f.title, author: f.author, url: f.url, status: f.status,
          chapters: f.chapters.length, genres: f.genres, coverUrl: f.coverUrl, blurb: f.descriptionText.slice(0, 400) }, lib[f.id]));
        setStatus("");
        return;
      }
      if (site() === "ao") {
        const base = AO + "/works/search?work_search%5Bquery%5D=" + encodeURIComponent(q);
        await startResults((n) => base + (n > 1 ? "&page=" + n : ""), "AO3 results for \u201C" + q + "\u201D", aoParseSearch);
        return;
      }
      if (site() === "sh") {
        // Scribble Hub's search is its Series Finder (the old /?s= search now answers 410)
        const base = SH + "/series-finder/?sf=1&sh=" + encodeURIComponent(q);
        await startResults((n) => base + (n > 1 ? "&pg=" + n : ""), "Scribble Hub results for \u201C" + q + "\u201D", shParseSearch);
        return;
      }
      if (site() === "pw") {
        // Pawchive searches its posts; the series they belong to are the books
        await pawchivePostSearch(q);
        return;
      }
      const base = RR + "/fictions/search?title=" + encodeURIComponent(q);
      await startResults((n) => base + (n > 1 ? "&page=" + n : ""), "Results for \u201C" + q + "\u201D");
    });
    ["rr-q", "rr-author", "rr-filter"].forEach((id) =>
      $(id).addEventListener("keydown", (e) => { if (e.key === "Enter") $("rr-go").click(); }));

    $("rr-browse").onclick = () => job(async () => {
      const list = $("rr-list").value, genre = $("rr-genre").value;
      const base = RR + "/fictions/" + list + (genre ? "?genre=" + encodeURIComponent(genre) : "");
      const name = LISTS.find((l) => l[0] === list)[1] + (genre ? " \u00B7 " + GENRES.find((g) => g[0] === genre)[1] : "");
      await startResults((n) => base + (n > 1 ? (genre ? "&" : "?") + "page=" + n : ""), name);
    });

    // Bring the progress area into view when a download starts
    function showProgress() {
      try { $("rr-status").scrollIntoView({ behavior: "smooth", block: "start" }); } catch (e) { /* ignore */ }
    }

    // ---- check for new chapters without downloading anything
    async function checkAll() {
      const lib = await loadLibrary();
      const ids = Object.keys(lib);
      if (!ids.length) return log("Nothing to check.");
      let total = 0, withNew = 0;
      for (const id of ids) {
        if (stopRequested) { log("Stopped."); break; }
        const e = lib[id];
        setStatus("Checking " + e.title + "\u2026");
        try {
          const have = Array.isArray(e.ids) ? new Set(e.ids) : null;
          let n, status, online;
          if (sourceOf(e.url) === "ao") {
            // The light chapter list only; a range end, if set, isn't applied here
            const list = aoKeepOneShotId((await aoChapterList(e.url)).list, e.url, have);
            n = have ? list.filter((c) => !have.has(c.id)).length : Math.max(0, list.length - (e.chapters || 0));
            status = e.status; online = list.length;
          } else if (sourceOf(e.url) === "sh") {
            // Series page only: newest chapters plus the total (a range end, if set, isn't applied here)
            const f = await shPeek(e.url);
            const fresh = have ? f.firstPage.filter((c) => !have.has(c.id)).length : 0;
            n = have && fresh < f.firstPage.length ? fresh : Math.max(fresh, (f.total || 0) - (e.chapters || 0));
            status = f.status; online = f.total;
          } else if (sourceOf(e.url) === "pw") {
            // Check all verifies everything: it reads the creator's whole series (and runs the
            // number-gap probe) so a typo'd post below the newest chapter is still found. That
            // costs one request per 50 posts; Update is the fast path.
            const p = pwParts(e.url);
            if (!p) throw new Error("Not a Pawchive series link: " + e.url);
            const r = await pwSeriesPosts(p.service, p.creator, p.series, null, e.range);
            const wanted = chaptersInRange(r.posts, e.range);
            n = have ? wanted.filter((post) => !have.has("pw" + post.id)).length : Math.max(0, wanted.length - (e.chapters || 0));
            status = "ONGOING";
            // Only the part after the newest post the book has was read: keep the count from before
            online = r.partial ? Math.max(e.online || 0, (e.chapters || 0) + n) : r.posts.length;
          } else {
            const fic = parseFiction(await fetchDoc(e.url), e.url);
            const wanted = chaptersInRange(fic.chapters, e.range);
            n = have ? wanted.filter((c) => !have.has(c.id)).length : Math.max(0, wanted.length - (e.chapters || 0));
            status = fic.status; online = fic.chapters.length;
          }
          Object.assign(e, { status, online, newCount: n, checked: nowIso() });
          total += n; if (n) withNew++;
          log(e.title + ": " + (n ? n + " new" : "up to date"));
        } catch (err) { log(e.title + ": " + err.message); }
        await sleep(SOURCES[sourceOf(e.url)].delay);
      }
      await saveLibrary(lib);
      setStatus("Check finished: " + total + " new chapter(s) in " + withNew + " novel(s).");
      return { total, withNew };
    }
    $("rr-check").onclick = () => showProgress() || job(checkAll);

    async function updateAll() {
      const lib = await loadLibrary();
      const ids = Object.keys(lib);
      if (!ids.length) return log("Nothing to update.");
      let total = 0;
      for (const id of ids) {
        if (stopRequested) break;
        const e = lib[id];
        // Just checked and nothing new: skip the extra page load
        if (e.newCount === 0 && e.checked && Date.now() - Date.parse(e.checked) < 10 * 60 * 1000) {
          log("\u2014 " + e.title + ": up to date (checked just now)");
          continue;
        }
        log("\u2014 " + e.title);
        try { total += (await sync(e.url, { images: imagesOn() })).added; }
        catch (err) { log("Error: " + err.message); }
      }
      setStatus("Update all finished: " + total + " new chapter(s).");
    }
    $("rr-all").onclick = () => showProgress() || job(updateAll);
    $("rr-stop").onclick = () => { if (busy) { stopRequested = true; log("Stopping\u2026"); } };

    // ---- one-tap links: open the page with #rr-update-all (or #rr-check-all) to start right away
    const linkFor = (hash) => location.origin + location.pathname + hash;
    $("rr-link").onclick = async () => {
      const box = $("rr-linkbox");
      if (box.style.display !== "none") { box.style.display = "none"; return; }
      const up = linkFor("#rr-update-all"), ck = linkFor("#rr-check-all");
      box.innerHTML = '<div class="muted">Bookmark one of these (or add it to your home screen). Opening it starts right away.</div>' +
        '<a href="' + esc(up) + '">Update all</a> \u00B7 <a href="' + esc(ck) + '">Check all</a>' +
        '<input id="rr-linktext" readonly value="' + esc(up) + '"/>';
      box.style.display = "";
      const input = $("rr-linktext");
      input.onclick = () => input.select();
      try { await navigator.clipboard.writeText(up); log("Update link copied."); }
      catch (e) { input.select(); } // clipboard needs https; the link is selected for copying instead
    };

    function runFromLink() {
      const h = location.hash;
      if (h !== "#rr-update-all" && h !== "#rr-check-all") return;
      try { history.replaceState(null, "", location.pathname + location.search); } catch (e) { /* ignore */ }
      showProgress();
      log(h === "#rr-update-all" ? "Started from your update link." : "Started from your check link.");
      job(h === "#rr-update-all" ? updateAll : checkAll);
    }
    window.addEventListener("hashchange", runFromLink); // link tapped while the page is already open
    renderLibrary().then(runFromLink);
  });

  // The pure helpers are also exported for the checks in test_pawchive.js (node only)
  if (typeof module !== "undefined" && module.exports) {
    module.exports = { pwSeriesOf, pwChapterTitle, pwSameSeries, chapterNum, chaptersInRange, updateCanStop, bookOrder, pwGroups,
      authorsFromCreators, authorMatches, authorCandidates, authorsToFile, authorsFromFile, validDownloadDir,
      seriesNumberText, seriesMetaTags, pwNorm, pwParts, pwCreator, pwBookUrl, hash, fictionId, sourceOf };
  }
})();

#!/usr/bin/env node
'use strict';
/*
 * Plugin demo-video renderer — dessen plugins.
 * Composes 1920x1080 @ 30 fps frames on a canvas from real eink-qemu
 * 480x800 captures and pipes raw RGBA frames to ffmpeg (H.264 / yuv420p).
 *
 * Usage:
 *   node render-demo.js --scenes scenes.js --work /tmp/opencode/demo-video/<plugin> --check
 *   node render-demo.js --scenes scenes.js --work ... --preview 1.2,6.5,13.0
 *   node render-demo.js --scenes scenes.js --work ... --out /path/to/video.mp4 [--start 0 --end 10]
 *
 * The scenes module exports { meta, assets, intro, end, scenes }; see
 * ../examples/library.scenes.js and ../SKILL.md.
 */
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { once } = require('events');
const { createRequire } = require('module');

const ARGS = process.argv.slice(2);
function argValue(name, fallback) {
  const i = ARGS.indexOf(name);
  return i >= 0 && ARGS[i + 1] !== undefined ? ARGS[i + 1] : fallback;
}
const SCENES_ARG = argValue('--scenes', null);
if (!SCENES_ARG) {
  console.error('usage: node render-demo.js --scenes <scenes.js> --work <dir> [--check | --preview t1,t2 | --out <mp4>]');
  process.exit(2);
}
const SCENES_PATH = path.resolve(SCENES_ARG);
const CONFIG_DIR = path.dirname(SCENES_PATH);
const WORK = path.resolve(argValue('--work', process.env.DEMO_WORK || path.join('/tmp/opencode/demo-video', 'work')));

function loadCanvas() {
  try {
    return createRequire(path.join(WORK, 'package.json'))('@napi-rs/canvas');
  } catch (e) {
    try {
      return require('@napi-rs/canvas');
    } catch (e2) {
      throw new Error(
        `missing @napi-rs/canvas — run: mkdir -p "${WORK}" && cd "${WORK}" && npm install @napi-rs/canvas@^0.1.80 (${e2.message})`,
      );
    }
  }
}
const { createCanvas, GlobalFonts, loadImage } = loadCanvas();

const cfg = require(SCENES_PATH);
const META = cfg.meta || {};
const ASSETS = cfg.assets || {};

function resolveAsset(ref) {
  if (ref === undefined || ref === null || ref === '') {
    throw new Error('missing image reference in scenes config');
  }
  const value = Object.prototype.hasOwnProperty.call(ASSETS, ref) ? ASSETS[ref] : ref;
  return path.isAbsolute(value) ? value : path.resolve(CONFIG_DIR, value);
}

const W = 1920, H = 1080, FPS = 30;

// ---------- fonts ----------
const FONTS = [
  ['LatoReg', '/usr/share/fonts/lato-fonts/Lato-Regular.ttf'],
  ['LatoMed', '/usr/share/fonts/lato-fonts/Lato-Medium.ttf'],
  ['LatoSemi', '/usr/share/fonts/lato-fonts/Lato-Semibold.ttf'],
  ['LatoBold', '/usr/share/fonts/lato-fonts/Lato-Bold.ttf'],
  ['LatoHeavy', '/usr/share/fonts/lato-fonts/Lato-Heavy.ttf'],
  ['LatoBlack', '/usr/share/fonts/lato-fonts/Lato-Black.ttf'],
  ['FiraMono', '/usr/share/fonts/fira-code/FiraCode-Medium.ttf'],
  ['FiraMonoBold', '/usr/share/fonts/fira-code/FiraCode-SemiBold.ttf'],
];
for (const [alias, file] of FONTS) {
  if (!fs.existsSync(file)) throw new Error('missing font ' + file);
  if (!GlobalFonts.registerFromPath(file, alias)) throw new Error('font registration failed ' + file);
}

// ---------- palette ----------
const C = {
  bg0: '#0b1014',
  bg1: '#11181d',
  ink: '#f4f2ec',
  body: '#e8ebe7',
  muted: '#aab6be',
  dim: '#7d8b94',
  faint: '#5e6c75',
  accent: '#ff6b3d',
  accentSoft: 'rgba(255,107,61,0.13)',
  accentLine: 'rgba(255,107,61,0.55)',
  mint: '#7ee0c3',
  mintDim: 'rgba(126,224,195,0.13)',
  mintLine: 'rgba(126,224,195,0.42)',
  card: 'rgba(255,255,255,0.05)',
  cardLine: 'rgba(255,255,255,0.09)',
  bezel0: '#2a3239',
  bezel1: '#171d22',
  screenBg: '#efefef',
};

// ---------- device geometry ----------
const DEV = { x: 84, y: 36, w: 624, h: 1010, ox: 27, oy: 26, sw: 570, sh: 950 };
const COL = { x: 780, w: 1068, r: 1848 };

// ---------- scene data ----------
if (!cfg.intro || !cfg.end || !Array.isArray(cfg.scenes) || !cfg.scenes.length) {
  throw new Error('scenes config needs intro, end and at least one scene');
}
const scenes = [
  {
    kind: 'intro',
    id: 'intro',
    beats: [{ image: resolveAsset(cfg.intro.image), dur: cfg.intro.dur ?? 5.0 }],
  },
  ...cfg.scenes.map((raw, i) => {
    const s = Object.assign({ kind: 'scene' }, raw);
    if (!Array.isArray(s.beats) || !s.beats.length) throw new Error(`scene ${s.num ?? i + 1} has no beats`);
    s.beats = s.beats.map((b) => Object.assign({}, b, { image: resolveAsset(b.image) }));
    return s;
  }),
  {
    kind: 'end',
    id: 'end',
    beats: [{ image: resolveAsset(cfg.end.image), dur: cfg.end.dur ?? 6.0 }],
  },
];

// flatten beats + compute times
let total = 0;
const flat = [];
for (let si = 0; si < scenes.length; si++) {
  const s = scenes[si];
  s.index = si;
  s.start = total;
  s.dur = 0;
  for (let bi = 0; bi < s.beats.length; bi++) {
    const b = s.beats[bi];
    b.scene = s;
    b.beatIndex = bi;
    b.start = total;
    b.prevImage = flat.length ? flat[flat.length - 1].image : null;
    flat.push(b);
    total += b.dur;
    s.dur += b.dur;
  }
}
const TOTAL = total;
const TOTAL_FRAMES = Math.round(TOTAL * FPS);

function validateConfig() {
  for (const s of scenes) {
    for (const b of s.beats) {
      if (!Number.isFinite(b.dur) || b.dur <= 0) {
        throw new Error(`bad beat duration in scene ${s.num ?? s.kind}: ${b.dur}`);
      }
    }
  }
  for (const s of scenes) {
    if (s.kind !== 'scene') continue;
    if (!Array.isArray(s.steps) || s.steps.length < 1 || s.steps.length > 5) {
      throw new Error(`scene ${s.num}: steps must contain 1..5 entries`);
    }
    let prev = -1;
    for (const b of s.beats) {
      if (b.step == null || b.step < 0 || b.step >= s.steps.length) {
        throw new Error(`bad step in scene ${s.num}: ${b.action}`);
      }
      if (b.step < prev) {
        throw new Error(`non-monotonic step in scene ${s.num} at ${b.action}: ${b.step} < ${prev}`);
      }
      prev = b.step;
    }
  }
  if ((cfg.intro.items || []).length > 8) throw new Error('intro.items supports up to 8 cards');
  if ((cfg.end.items || []).length > 8) throw new Error('end.items supports up to 8 checklist rows');
  if ((cfg.end.method || []).length > 4) throw new Error('end.method supports up to 4 rows');
}

// ---------- math helpers ----------
const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v));
const lerp = (a, b, t) => a + (b - a) * t;
const smooth = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
const easeOut = (t) => 1 - Math.pow(1 - clamp(t), 3);
const easeInOut = (t) => { t = clamp(t); return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2; };
const fmtTime = (s) => { s = Math.max(0, Math.floor(s)); return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`; };

// ---------- canvas helpers ----------
function rr(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}
function fillRR(ctx, x, y, w, h, r, fill, stroke, lw = 1.5) {
  rr(ctx, x, y, w, h, r);
  if (fill) { ctx.fillStyle = fill; ctx.fill(); }
  if (stroke) { ctx.strokeStyle = stroke; ctx.lineWidth = lw; ctx.stroke(); }
}
function tracked(ctx, text, x, y, px, align = 'left') {
  ctx.letterSpacing = `${px}px`;
  ctx.textAlign = align;
  ctx.fillText(text, x, y);
  ctx.letterSpacing = '0px';
  ctx.textAlign = 'left';
}
function fitSize(ctx, text, maxW, family, start, min = 13) {
  let s = start;
  while (s > min) {
    ctx.font = `${s}px ${family}`;
    if (ctx.measureText(text).width <= maxW) break;
    s -= 1;
  }
  ctx.font = `${s}px ${family}`;
  return s;
}
function wrapLines(ctx, text, maxW, maxLines = 2) {
  const out = [];
  for (const para of String(text).split('\n')) {
    const words = para.split(' ');
    let line = '';
    for (const word of words) {
      const tryLine = line ? `${line} ${word}` : word;
      if (ctx.measureText(tryLine).width <= maxW || !line) line = tryLine;
      else { out.push(line); line = word; }
    }
    if (line) out.push(line);
  }
  if (out.length > maxLines) {
    out.length = maxLines;
    out[maxLines - 1] = out[maxLines - 1].replace(/\s+\S*$/, '') + '…';
  }
  return out;
}

// ---------- assets ----------
const imagePaths = new Set();
for (const s of scenes) for (const b of s.beats) imagePaths.add(b.image);
const imgs = new Map();
async function loadAssets() {
  const missing = [];
  for (const p of imagePaths) {
    if (!fs.existsSync(p)) { missing.push(p); continue; }
    try {
      const im = await loadImage(p);
      if (im.width !== 480 || im.height !== 800) throw new Error(`unexpected ${im.width}x${im.height}`);
      imgs.set(p, im);
    } catch (e) { missing.push(p + ' (' + e.message + ')'); }
  }
  if (missing.length) throw new Error('bad/missing images:\n' + missing.join('\n'));
}

// ---------- background ----------
function makeBackground() {
  const c = createCanvas(W, H), ctx = c.getContext('2d');
  const g = ctx.createLinearGradient(0, 0, W, H);
  g.addColorStop(0, '#12191f');
  g.addColorStop(0.48, '#0d1318');
  g.addColorStop(1, '#0a0f13');
  ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);

  let rad = ctx.createRadialGradient(320, 170, 0, 320, 170, 700);
  rad.addColorStop(0, 'rgba(255,118,68,0.085)'); rad.addColorStop(1, 'rgba(255,118,68,0)');
  ctx.fillStyle = rad; ctx.fillRect(0, 0, W, H);

  rad = ctx.createRadialGradient(1670, 980, 0, 1670, 980, 760);
  rad.addColorStop(0, 'rgba(62,150,158,0.075)'); rad.addColorStop(1, 'rgba(62,150,158,0)');
  ctx.fillStyle = rad; ctx.fillRect(0, 0, W, H);

  // fine dot grid
  ctx.fillStyle = 'rgba(255,255,255,0.050)';
  for (let y = 24; y < H; y += 48) {
    for (let x = 24; x < W; x += 48) {
      ctx.beginPath(); ctx.arc(x, y, 1.15, 0, Math.PI * 2); ctx.fill();
    }
  }
  // vignette
  rad = ctx.createRadialGradient(W / 2, H / 2, 280, W / 2, H / 2, 1180);
  rad.addColorStop(0, 'rgba(0,0,0,0)'); rad.addColorStop(1, 'rgba(0,0,0,0.42)');
  ctx.fillStyle = rad; ctx.fillRect(0, 0, W, H);
  return c;
}

// ---------- device shell ----------
function makeShell(x, y) {
  const c = createCanvas(W, H), ctx = c.getContext('2d');
  const { w, h } = DEV, r = 52;
  // drop shadow
  ctx.save();
  ctx.shadowColor = 'rgba(0,0,0,0.68)';
  ctx.shadowBlur = 64; ctx.shadowOffsetY = 28;
  fillRR(ctx, x, y, w, h, r, '#1c2328');
  ctx.restore();
  // body
  const g = ctx.createLinearGradient(x, y, x + w, y + h);
  g.addColorStop(0, '#303941'); g.addColorStop(0.22, C.bezel0); g.addColorStop(0.72, '#1b2228'); g.addColorStop(1, C.bezel1);
  fillRR(ctx, x, y, w, h, r, g);
  // rim highlight
  ctx.save();
  fillRR(ctx, x + 1, y + 1, w - 2, h - 2, r - 1, null, 'rgba(255,255,255,0.17)', 2);
  fillRR(ctx, x + 6.5, y + 6.5, w - 13, h - 13, r - 6, null, 'rgba(0,0,0,0.42)', 1.5);
  ctx.restore();
  // side power key
  fillRR(ctx, x + w - 2.5, y + 222, 5, 86, 2.5, '#48545d');
  // bottom bezel caption
  ctx.fillStyle = '#73808a';
  ctx.font = '12px LatoBold';
  ctx.textBaseline = 'alphabetic';
  tracked(ctx, META.deviceLabel || 'X4 PRO  ·  E-INK', x + w / 2, y + h - 10, 2.4, 'center');
  return c;
}

// ---------- draw screen image / wipe ----------
function drawScreenImage(ctx, rect, imgPath) {
  const im = imgs.get(imgPath);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(im, rect.x, rect.y, rect.w, rect.h);
}

function drawScreenContent(ctx, rect, currentPath, prevPath, wipeP, t) {
  ctx.save();
  rr(ctx, rect.x, rect.y, rect.w, rect.h, 9); ctx.clip();
  if (!prevPath || prevPath === currentPath || wipeP >= 1) {
    drawScreenImage(ctx, rect, currentPath);
  } else {
    drawScreenImage(ctx, rect, prevPath);
    const e = easeInOut(wipeP);
    const edgeY = rect.y + e * rect.h;
    const revealH = edgeY - rect.y;
    if (revealH > 0.5) {
      ctx.save(); ctx.beginPath(); ctx.rect(rect.x, rect.y, rect.w, revealH); ctx.clip();
      drawScreenImage(ctx, rect, currentPath);
      ctx.restore();
    }
    if (revealH > 1 && revealH < rect.h) {
      const bandH = 58;
      const g = ctx.createLinearGradient(0, edgeY - bandH, 0, edgeY);
      g.addColorStop(0, 'rgba(255,107,61,0)');
      g.addColorStop(0.72, 'rgba(255,107,61,0.20)');
      g.addColorStop(1, 'rgba(255,107,61,0.92)');
      ctx.fillStyle = g; ctx.fillRect(rect.x, Math.max(rect.y, edgeY - bandH), rect.w, Math.min(bandH, revealH));
      ctx.fillStyle = 'rgba(255,107,61,0.95)'; ctx.fillRect(rect.x, edgeY - 2, rect.w, 3);
      ctx.fillStyle = 'rgba(255,255,255,0.20)'; ctx.fillRect(rect.x, edgeY + 1, rect.w, 1.5);
    }
  }
  // gentle inner edge frame
  ctx.strokeStyle = 'rgba(0,0,0,0.55)'; ctx.lineWidth = 2;
  rr(ctx, rect.x, rect.y, rect.w, rect.h, 9); ctx.stroke();
  ctx.restore();
}

// ---------- overlays on screen ----------
function drawBoxes(ctx, rect, boxes, localT, baseDelay) {
  if (!boxes || !boxes.length) return;
  const sc = rect.w / 480;
  const startAt = baseDelay ?? 0.30;
  for (let i = 0; i < boxes.length; i++) {
    const b = boxes[i];
    const t0 = startAt + i * 0.11;
    const a = smooth(t0, t0 + 0.24, localT);
    if (a <= 0.001) continue;
    const pulse = 1 + 0.010 * Math.sin((localT - t0) * 3.1);
    const cx = rect.x + (b.x + b.w / 2) * sc, cy = rect.y + (b.y + b.h / 2) * sc;
    const bw = b.w * sc * pulse, bh = b.h * sc * pulse;
    const x = cx - bw / 2, y = cy - bh / 2, r = 9;
    ctx.save();
    ctx.globalAlpha *= a;
    fillRR(ctx, x, y, bw, bh, r, 'rgba(255,107,61,0.065)');
    fillRR(ctx, x, y, bw, bh, r, null, 'rgba(255,255,255,0.86)', 6.5);
    fillRR(ctx, x, y, bw, bh, r, null, C.accent, 3.2);
    ctx.restore();
  }
}

function drawTap(ctx, rect, tap, localT, holdMode = false) {
  if (!tap) return;
  const start = tap.at ?? 0.15;
  const tt = localT - start;
  if (tt < 0) return;
  const isHold = holdMode || tap.hold;
  const dur = isHold ? (tap.dur ?? 0.82) : (tap.dur ?? 0.72);
  const fade = isHold ? 0.18 : 0.0;
  if (tt > dur + fade + 0.05) return;
  const sc = rect.w / 480;
  const px = rect.x + tap.x * sc, py = rect.y + tap.y * sc;
  const p = clamp(tt / dur);
  const fadeA = tt > dur ? 1 - clamp((tt - dur) / (fade + 0.01)) : 1;

  ctx.save();
  rr(ctx, rect.x, rect.y, rect.w, rect.h, 9); ctx.clip();

  if (!isHold) {
    const e = easeOut(p);
    const rad = 9 + 43 * e;
    const alpha = (1 - p) * 0.95 * fadeA;
    ctx.save();
    ctx.globalAlpha *= alpha;
    ctx.beginPath(); ctx.arc(px, py, rad, 0, Math.PI * 2);
    ctx.strokeStyle = 'rgba(255,255,255,0.8)'; ctx.lineWidth = 8; ctx.stroke();
    ctx.beginPath(); ctx.arc(px, py, rad, 0, Math.PI * 2);
    ctx.strokeStyle = C.accent; ctx.lineWidth = 4.4; ctx.stroke();
    ctx.beginPath(); ctx.arc(px, py, 7, 0, Math.PI * 2);
    ctx.fillStyle = C.accent; ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,0.92)'; ctx.lineWidth = 2; ctx.stroke();
    ctx.restore();
    labelTap(ctx, rect, px, py, tap.label || 'Tap', fadeA, tt);
  } else {
    const ringR = 26;
    const sweep = Math.min(1, tt / dur);
    const baseA = (tt > dur ? fadeA : 1);
    ctx.save();
    ctx.globalAlpha *= baseA;
    // inner tint
    ctx.beginPath(); ctx.arc(px, py, ringR - 4, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(255,107,61,0.24)'; ctx.fill();
    // white halo track
    ctx.beginPath(); ctx.arc(px, py, ringR, 0, Math.PI * 2);
    ctx.strokeStyle = 'rgba(255,255,255,0.88)'; ctx.lineWidth = 9; ctx.stroke();
    // dark track
    ctx.beginPath(); ctx.arc(px, py, ringR, 0, Math.PI * 2);
    ctx.strokeStyle = 'rgba(20,27,32,0.78)'; ctx.lineWidth = 5.5; ctx.stroke();
    // accent progress arc
    ctx.beginPath(); ctx.arc(px, py, ringR, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * sweep);
    ctx.strokeStyle = C.accent; ctx.lineWidth = 5.6; ctx.lineCap = 'round'; ctx.stroke();
    // center dot
    ctx.beginPath(); ctx.arc(px, py, 6.2, 0, Math.PI * 2);
    ctx.fillStyle = C.accent; ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,0.92)'; ctx.lineWidth = 2; ctx.stroke();
    // finish pulse
    if (tt > dur) {
      const q = clamp((tt - dur) / (fade + 0.01));
      ctx.globalAlpha *= (1 - q) * 0.85;
      ctx.beginPath(); ctx.arc(px, py, ringR + 12 * easeOut(q), 0, Math.PI * 2);
      ctx.strokeStyle = C.accent; ctx.lineWidth = 4; ctx.stroke();
    }
    ctx.restore();
    labelTap(ctx, rect, px, py, tap.label || 'Hold', fadeA, tt);
  }
  ctx.restore();
}

function labelTap(ctx, rect, px, py, label, alpha, tt) {
  const txt = String(label).toUpperCase();
  ctx.font = '14px LatoBlack';
  ctx.letterSpacing = '1.2px';
  const tw = ctx.measureText(txt).width;
  ctx.letterSpacing = '0px';
  const pillW = tw + 22, pillH = 28;
  let lx = px + 27;
  let ly = py - 46;
  if (lx + pillW > rect.x + rect.w - 12) lx = px - pillW - 27;
  if (ly < rect.y + 12) ly = py + 24;
  lx = clamp(lx, rect.x + 12, rect.x + rect.w - pillW - 12);
  ly = clamp(ly, rect.y + 12, rect.y + rect.h - pillH - 12);
  const pop = easeOut(clamp(tt / 0.18));
  ctx.save();
  ctx.globalAlpha *= alpha * (0.4 + 0.6 * pop);
  ctx.shadowColor = 'rgba(0,0,0,0.4)'; ctx.shadowBlur = 10; ctx.shadowOffsetY = 3;
  fillRR(ctx, lx, ly, pillW, pillH, 9, C.accent);
  ctx.shadowColor = 'transparent';
  ctx.fillStyle = '#10161a'; ctx.textBaseline = 'middle'; ctx.textAlign = 'center';
  tracked(ctx, txt, lx + pillW / 2 + 0.6, ly + pillH / 2 + 0.5, 1.2, 'center');
  ctx.restore();
}

function drawBadge(ctx, dev, text, localT) {
  const a = smooth(0.25, 0.5, localT);
  if (a <= 0.001) return;
  ctx.save();
  ctx.globalAlpha *= a;
  ctx.font = '13px LatoBlack';
  ctx.letterSpacing = '2.0px';
  const tw = ctx.measureText(text).width;
  ctx.letterSpacing = '0px';
  const pw = tw + 38, ph = 32;
  const x = dev.x + dev.w / 2 - pw / 2, y = dev.y - 14;
  ctx.shadowColor = 'rgba(0,0,0,0.55)'; ctx.shadowBlur = 14; ctx.shadowOffsetY = 5;
  fillRR(ctx, x, y, pw, ph, 16, C.mint);
  ctx.shadowColor = 'transparent';
  ctx.fillStyle = '#0d1418'; ctx.textBaseline = 'middle';
  tracked(ctx, text, x + pw / 2 + 1, y + ph / 2 + 0.5, 2.0, 'center');
  ctx.restore();
}

// ---------- header / footer / right-panel chrome ----------
function drawHeader(ctx) {
  fillRR(ctx, COL.x, 54, 10, 10, 2.5, C.accent);
  ctx.textBaseline = 'alphabetic';
  ctx.font = '20px LatoBold'; ctx.fillStyle = C.ink;
  tracked(ctx, META.header || `${META.name || ''} ${META.version || ''}`.trim(), COL.x + 22, 67, 2.2, 'left');
  ctx.font = '14px LatoBold'; ctx.fillStyle = '#72818a';
  tracked(ctx, META.headerRight || 'REAL EINK-QEMU CAPTURES  ·  XTEINK X4 PRO  ·  480×800', COL.r, 66, 1.9, 'right');
  ctx.fillStyle = 'rgba(255,255,255,0.11)';
  ctx.fillRect(COL.x, 101, COL.w, 1.5);
}

function drawFooter(ctx, t) {
  ctx.save();
  ctx.font = '15px LatoMed'; ctx.fillStyle = '#66757e'; ctx.textBaseline = 'alphabetic';
  ctx.fillText(META.footer || `${META.name || ''} ${META.version || ''}  ·  use-case demo  ·  real eink-qemu frames`, COL.x, 1034);
  ctx.font = '15px FiraMono'; ctx.fillStyle = '#7e8c95'; ctx.textAlign = 'right';
  ctx.fillText(`${fmtTime(t)} / ${fmtTime(TOTAL)}`, COL.r, 1034);
  ctx.restore();

  // global progress bar
  const barY = 1072, barH = 8;
  ctx.fillStyle = 'rgba(255,255,255,0.075)'; ctx.fillRect(0, barY, W, barH);
  const pg = ctx.createLinearGradient(0, 0, W, 0);
  pg.addColorStop(0, '#ff7a4d'); pg.addColorStop(1, '#ffb07a');
  ctx.fillStyle = pg; ctx.fillRect(0, barY, W * clamp(t / TOTAL), barH);
  // chapter ticks
  ctx.fillStyle = '#0b1014';
  for (const s of scenes) {
    if (s.start > 0.1) ctx.fillRect(Math.round((s.start / TOTAL) * W) - 1, barY, 2, barH);
  }
  // playhead dot
  const px = W * clamp(t / TOTAL);
  ctx.beginPath(); ctx.arc(px, barY + barH / 2, 5.5, 0, Math.PI * 2);
  ctx.fillStyle = '#fff5ec'; ctx.fill();
}

// ---------- right panel: scene content ----------
function drawKicker(ctx, numText, category) {
  ctx.save();
  ctx.font = '21px LatoBlack'; ctx.letterSpacing = '2.2px';
  const tw = ctx.measureText(numText).width - 2.2;
  ctx.letterSpacing = '0px';
  const pw = tw + 34, ph = 38, x = COL.x, y = 128;
  fillRR(ctx, x, y, pw, ph, 19, C.accentSoft, C.accentLine, 1.5);
  ctx.fillStyle = C.accent; ctx.textBaseline = 'middle';
  tracked(ctx, numText, x + pw / 2 + 1, y + ph / 2 + 0.5, 2.2, 'center');
  ctx.font = '19px LatoBold'; ctx.fillStyle = '#8e9ca5';
  tracked(ctx, category, x + pw + 18, y + ph / 2 + 1, 2.6, 'left');
  ctx.restore();
}

function drawTitleAndLead(ctx, title, lead) {
  ctx.save();
  ctx.textBaseline = 'alphabetic'; ctx.textAlign = 'left';
  ctx.font = '56px LatoBlack'; ctx.fillStyle = C.ink;
  const tl = wrapLines(ctx, title, COL.w, 2);
  const titleYs = [222, 285];
  tl.forEach((line, i) => ctx.fillText(line, COL.x, titleYs[i]));
  // lead
  ctx.font = '24px LatoReg'; ctx.fillStyle = C.muted;
  const ll = wrapLines(ctx, lead, COL.w, 2);
  const leadYs = [344, 376];
  ll.forEach((line, i) => ctx.fillText(line, COL.x, leadYs[i]));
  ctx.restore();
}

function drawTapIcon(ctx, cx, cy, accent) {
  ctx.save();
  ctx.beginPath(); ctx.arc(cx, cy, 7.5, 0, Math.PI * 2);
  ctx.strokeStyle = accent; ctx.lineWidth = 2.6; ctx.stroke();
  ctx.beginPath(); ctx.arc(cx, cy, 2.8, 0, Math.PI * 2);
  ctx.fillStyle = accent; ctx.fill();
  for (let i = 0; i < 4; i++) {
    const a = i * Math.PI / 2 + Math.PI / 4;
    ctx.beginPath();
    ctx.moveTo(cx + Math.cos(a) * 11.5, cy + Math.sin(a) * 11.5);
    ctx.lineTo(cx + Math.cos(a) * 15.5, cy + Math.sin(a) * 15.5);
    ctx.strokeStyle = accent; ctx.lineWidth = 2.2; ctx.lineCap = 'round'; ctx.stroke();
  }
  ctx.restore();
}

function drawActionStrip(ctx, beat) {
  const x = COL.x, y = 408, w = COL.w, h = 98;
  fillRR(ctx, x, y, w, h, 20, 'rgba(255,255,255,0.052)', C.cardLine, 1.5);
  // accent hairline at left
  fillRR(ctx, x, y + 18, 4, h - 36, 2, C.accent);

  const ix = x + 54, iy = y + h / 2;
  ctx.beginPath(); ctx.arc(ix, iy, 25, 0, Math.PI * 2);
  ctx.fillStyle = 'rgba(255,107,61,0.14)'; ctx.fill();
  ctx.strokeStyle = 'rgba(255,107,61,0.45)'; ctx.lineWidth = 1.5; ctx.stroke();
  drawTapIcon(ctx, ix, iy, C.accent);

  ctx.save();
  ctx.textBaseline = 'alphabetic';
  const tx = x + 94;
  ctx.font = '12.5px LatoBlack'; ctx.fillStyle = '#7f8e97';
  tracked(ctx, 'ON SCREEN', tx, y + 31, 2.2, 'left');

  let rightReserve = 0;
  if (beat.timing) rightReserve = 244;
  const availW = w - (tx - x) - 26 - rightReserve;
  const actionSize = fitSize(ctx, beat.action, availW, 'LatoBold', 29, 21);
  ctx.font = `${actionSize}px LatoBold`; ctx.fillStyle = C.ink;
  ctx.fillText(beat.action, tx, y + 71);
  ctx.restore();

  if (beat.timing) {
    const pw = 220, ph = 68, px = x + w - 22 - pw, py = y + (h - ph) / 2;
    fillRR(ctx, px, py, pw, ph, 18, C.mintDim, C.mintLine, 1.5);
    ctx.save();
    ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
    ctx.font = '23px FiraMonoBold'; ctx.fillStyle = '#93efd4';
    ctx.fillText(beat.timing.value, px + pw / 2, py + 30);
    const lab = beat.timing.label.toUpperCase();
    const lsize = fitSize(ctx, lab, pw - 24, 'LatoBold', 11.2, 8.5);
    ctx.font = `${lsize}px LatoBold`; ctx.fillStyle = '#82b7a7';
    ctx.letterSpacing = '1.25px';
    const lw = ctx.measureText(lab).width - 1.25;
    ctx.letterSpacing = '0px';
    ctx.textAlign = 'left';
    tracked(ctx, lab, px + pw / 2 - lw / 2, py + 54, 1.25, 'left');
    ctx.restore();
  }
}

function stepCenters(n) {
  if (n <= 3) return Array.from({ length: n }, (_, i) => 590 + i * 96);
  if (n === 4) return Array.from({ length: n }, (_, i) => 570 + i * 80);
  return Array.from({ length: n }, (_, i) => 562 + i * 66);
}

function drawSteps(ctx, scene, beat, beatLocal) {
  const steps = scene.steps;
  const n = steps.length;
  const centers = stepCenters(n);
  const cur = beat.step;
  const cx = COL.x + 28, tx = COL.x + 66;

  // connector lines first
  for (let i = 0; i < n - 1; i++) {
    ctx.beginPath();
    ctx.moveTo(cx, centers[i] + 18);
    ctx.lineTo(cx, centers[i + 1] - 18);
    ctx.strokeStyle = i < cur ? 'rgba(126,224,195,0.55)' : 'rgba(255,255,255,0.11)';
    ctx.lineWidth = 2; ctx.stroke();
  }

  for (let i = 0; i < n; i++) {
    const cy = centers[i];
    const done = i < cur, active = i === cur;
    if (active) {
      ctx.beginPath(); ctx.arc(cx, cy, 24, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(255,107,61,0.15)'; ctx.fill();
    }
    ctx.beginPath(); ctx.arc(cx, cy, 16, 0, Math.PI * 2);
    if (done) {
      ctx.fillStyle = C.mint; ctx.fill();
      // check
      ctx.beginPath(); ctx.moveTo(cx - 7, cy + 0.5); ctx.lineTo(cx - 2, cy + 5.5); ctx.lineTo(cx + 7.5, cy - 5);
      ctx.strokeStyle = '#0e1519'; ctx.lineWidth = 3.2; ctx.lineCap = 'round'; ctx.lineJoin = 'round'; ctx.stroke();
    } else if (active) {
      ctx.fillStyle = C.accent; ctx.fill();
      ctx.save();
      ctx.font = '15px FiraMonoBold'; ctx.fillStyle = '#12181c';
      ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
      ctx.fillText(String(i + 1), cx, cy + 1);
      ctx.restore();
    } else {
      ctx.fillStyle = '#182128'; ctx.fill();
      ctx.strokeStyle = 'rgba(255,255,255,0.14)'; ctx.lineWidth = 1.5; ctx.stroke();
      ctx.save();
      ctx.font = '14px FiraMonoBold'; ctx.fillStyle = '#6c7a83';
      ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
      ctx.fillText(String(i + 1), cx, cy + 1);
      ctx.restore();
    }

    ctx.save();
    ctx.textBaseline = 'middle'; ctx.textAlign = 'left';
    const titleY = active ? cy - 1 : cy;
    ctx.font = active ? '25px LatoBold' : '24px LatoMed';
    ctx.fillStyle = active ? C.ink : done ? '#aebac2' : '#5f6d76';
    ctx.fillText(steps[i], tx, titleY);
    if (active && beat.detail) {
      const da = 0.45 + 0.55 * smooth(0, 0.26, beatLocal);
      ctx.globalAlpha *= da;
      const dsize = fitSize(ctx, beat.detail, COL.r - tx, 'LatoReg', 18.5, 15);
      ctx.font = `${dsize}px LatoReg`; ctx.fillStyle = '#93a2ab';
      ctx.fillText(beat.detail, tx, cy + 21);
    }
    ctx.restore();
  }
}

function drawSource(ctx, text) {
  ctx.save();
  ctx.fillStyle = 'rgba(255,255,255,0.09)';
  ctx.fillRect(COL.x, 912, COL.w, 1.2);
  ctx.textBaseline = 'alphabetic';
  ctx.font = '11.5px LatoBlack'; ctx.fillStyle = '#61707a';
  tracked(ctx, 'SOURCE', COL.x, 946, 2.1, 'left');
  const tx = COL.x + 82, avail = COL.r - tx;
  const s = fitSize(ctx, text, avail, 'FiraMono', 14.5, 11.5);
  ctx.font = `${s}px FiraMono`; ctx.fillStyle = '#93a1aa';
  ctx.fillText(text, tx, 947);
  ctx.restore();
}

// ---------- scenes ----------
function drawIntro(ctx, scene, localT, t, bg) {
  const intro = cfg.intro || {};
  const dur = scene.dur;
  const fin = smooth(0, 0.65, localT);
  const fout = 1 - smooth(dur - 0.45, dur, localT);
  const alpha = fin * fout;
  if (alpha <= 0.001) return;

  // hero device on the right
  const heroX = 1216, heroY = 36;
  const devA = smooth(0, 0.55, localT) * fout;
  if (devA > 0.001) {
    // soft accent glow behind the device
    const cx = heroX + DEV.w / 2, cy = heroY + DEV.h / 2;
    const glow = ctx.createRadialGradient(cx, cy, 120, cx, cy, 620);
    glow.addColorStop(0, 'rgba(255,110,62,0.16)');
    glow.addColorStop(0.55, 'rgba(255,110,62,0.05)');
    glow.addColorStop(1, 'rgba(255,110,62,0)');
    ctx.save(); ctx.globalAlpha = devA; ctx.fillStyle = glow;
    ctx.fillRect(cx - 680, 0, 1360, H); ctx.restore();

    const slide = (1 - easeOut(clamp(localT / 0.75))) * 58;
    ctx.save(); ctx.globalAlpha = devA; ctx.translate(slide, 0);
    ctx.drawImage(shellIntro, 0, 0);
    const sr = { x: heroX + DEV.ox, y: heroY + DEV.oy, w: DEV.sw, h: DEV.sh };
    drawScreenContent(ctx, sr, scene.beats[0].image, null, 1, t);
    ctx.restore();
  }

  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.translate(0, (1 - easeOut(clamp(localT / 0.7))) * 18);
  const X = 104;

  // kicker pill
  ctx.font = '21px LatoBlack'; ctx.letterSpacing = '2.2px';
  const ktxt = intro.kicker || 'PRODUCT DEMO  ·  REAL EINK-QEMU CAPTURES';
  const kw = ctx.measureText(ktxt).width - 2.2;
  ctx.letterSpacing = '0px';
  const kx = X, ky = 148, kh = 42, kwp = kw + 38;
  fillRR(ctx, kx, ky, kwp, kh, 21, C.accentSoft, C.accentLine, 1.5);
  ctx.fillStyle = C.accent; ctx.textBaseline = 'middle';
  tracked(ctx, ktxt, kx + kwp / 2 + 1, ky + kh / 2 + 1, 2.2, 'center');

  // title
  ctx.textBaseline = 'alphabetic'; ctx.textAlign = 'left';
  const titleName = intro.title ?? META.name ?? '';
  const titleVer = intro.version ?? META.version ?? '';
  const titleSize = fitSize(ctx, `${titleName} ${titleVer}`.trim(), 1080, 'LatoBlack', 128, 72);
  ctx.font = `${titleSize}px LatoBlack`;
  const nameW = ctx.measureText(`${titleName} `).width;
  ctx.fillStyle = C.ink; ctx.fillText(titleName, X, 340);
  if (titleVer) {
    ctx.fillStyle = C.accent; ctx.fillText(titleVer, X + nameW, 340);
  }

  // tagline
  const tagline = intro.tagline || '';
  if (tagline) {
    ctx.fillStyle = '#f5f3ed';
    fitSize(ctx, tagline, 1080, 'LatoBold', 45, 24);
    ctx.fillText(tagline, X, 434);
  }

  // description
  const description = intro.description || [];
  if (description.length) {
    ctx.fillStyle = C.muted;
    for (let i = 0; i < description.length && i < 3; i++) {
      fitSize(ctx, description[i], 1080, 'LatoReg', 24, 15);
      ctx.fillText(description[i], X, 498 + i * 36);
    }
  }

  // use-case cards
  const rawItems = intro.items || [];
  const items = rawItems.map((it, i) => (Array.isArray(it) ? it : [String(i + 1).padStart(2, '0'), it]));
  const cols = intro.columns || (items.length >= 7 ? 4 : items.length >= 5 ? 3 : 2);
  const gridW = 1074, ch = 64, gapX = 14, gapY = 12, gy = 606;
  const cw = (gridW - (cols - 1) * gapX) / cols;
  for (let i = 0; i < items.length; i++) {
    const col = i % cols, row = Math.floor(i / cols);
    const ca = smooth(0.22 + i * 0.055, 0.52 + i * 0.055, localT);
    if (ca <= 0.001) continue;
    const cx = X + col * (cw + gapX);
    const cy = gy + row * (ch + gapY) + (1 - easeOut(ca)) * 12;
    ctx.save(); ctx.globalAlpha *= ca;
    fillRR(ctx, cx, cy, cw, ch, 16, 'rgba(255,255,255,0.048)', C.cardLine, 1.3);
    ctx.textBaseline = 'middle';
    ctx.font = '14px FiraMonoBold'; ctx.fillStyle = C.accent; ctx.textAlign = 'left';
    ctx.fillText(items[i][0], cx + 20, cy + ch / 2 + 1);
    fitSize(ctx, items[i][1], cw - 74, 'LatoBold', 20.5, 13);
    ctx.fillStyle = '#efede7';
    ctx.fillText(items[i][1], cx + 54, cy + ch / 2 + 1);
    ctx.restore();
  }

  // footer line
  if (intro.footer) {
    ctx.font = '16px LatoMed'; ctx.fillStyle = '#697780';
    ctx.fillText(intro.footer, X, 1018);
  }
  ctx.restore();
}

function drawRegularScene(ctx, scene, beat, localT, beatLocal, t, deviceAlpha) {
  // device group
  const dev = DEV;
  ctx.save();
  ctx.globalAlpha *= deviceAlpha;
  ctx.drawImage(shellRegular, 0, 0);
  const sr = { x: dev.x + dev.ox, y: dev.y + dev.oy, w: dev.sw, h: dev.sh };
  const wipeDur = Math.min(beat.wipe ?? (beat.dur < 0.7 ? 0.19 : 0.34), beat.dur * 0.58);
  const wipeP = clamp(beatLocal / wipeDur);
  drawScreenContent(ctx, sr, beat.image, beat.prevImage, wipeP, t);
  drawBoxes(ctx, sr, beat.boxes, beatLocal, beat.boxesAt ?? 0.34);
  if (beat.tap) drawTap(ctx, sr, beat.tap, beatLocal, false);
  if (beat.hold) drawTap(ctx, sr, beat.hold, beatLocal, true);
  if (beat.badge) drawBadge(ctx, dev, beat.badge, beatLocal);
  ctx.restore();

  // right panel content
  const fin = easeOut(clamp(localT / 0.36));
  const fout = 1 - smooth(scene.dur - 0.24, scene.dur, localT);
  const ca = fin * fout;
  if (ca > 0.001) {
    ctx.save();
    ctx.globalAlpha = ca;
    ctx.translate(0, (1 - fin) * 16);
    drawKicker(ctx, `USE CASE ${String(scene.num).padStart(2, '0')}`, scene.category);
    drawTitleAndLead(ctx, scene.title, scene.lead);
    drawActionStrip(ctx, beat);
    drawSteps(ctx, scene, beat, beatLocal);
    drawSource(ctx, scene.source);
    ctx.restore();
  }
}

function drawEnd(ctx, scene, localT, t, bg) {
  const end = cfg.end || {};
  const beat = scene.beats[0];
  const dev = DEV;
  // device screen wipes from the previous beat into the closing capture
  ctx.drawImage(shellRegular, 0, 0);
  const sr = { x: dev.x + dev.ox, y: dev.y + dev.oy, w: dev.sw, h: dev.sh };
  const wipeDur = 0.42;
  const wipeP = clamp(localT / wipeDur);
  drawScreenContent(ctx, sr, beat.image, beat.prevImage, wipeP, t);
  // optional highlight boxes on the closing capture once the wipe finishes
  const highlightBoxes = end.highlightBoxes || [];
  const boxesAt = end.boxesAt ?? 0.7;
  if (highlightBoxes.length) {
    const boxA = smooth(boxesAt, boxesAt + 0.3, localT);
    if (boxA > 0.001) {
      ctx.save(); ctx.globalAlpha = boxA;
      drawBoxes(ctx, sr, highlightBoxes, localT, boxesAt);
      ctx.restore();
    }
  }

  const fin = easeOut(clamp(localT / 0.48));
  ctx.save();
  ctx.globalAlpha = fin;
  ctx.translate(0, (1 - fin) * 16);

  const items = end.items || [];
  drawKicker(ctx, end.kicker || 'DEMO COMPLETE', end.category || `${items.length} / ${items.length} USE CASES`);
  drawTitleAndLead(ctx, end.title || '', end.lead || '');

  // checklist grid
  const cw = 514, ch = 64, gx = 40, gy = 12, y0 = 412;
  for (let i = 0; i < items.length; i++) {
    const col = i % 2, row = Math.floor(i / 2);
    const ia = smooth(0.18 + i * 0.055, 0.42 + i * 0.055, localT);
    if (ia <= 0.001) continue;
    const x = COL.x + col * (cw + gx);
    const y = y0 + row * (ch + gy) + (1 - easeOut(ia)) * 10;
    ctx.save(); ctx.globalAlpha *= ia;
    fillRR(ctx, x, y, cw, ch, 14, 'rgba(255,255,255,0.042)', C.cardLine, 1.3);
    // green check disk
    const cx = x + 30, cy = y + ch / 2;
    ctx.beginPath(); ctx.arc(cx, cy, 12.5, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(126,224,195,0.16)'; ctx.fill();
    ctx.strokeStyle = 'rgba(126,224,195,0.55)'; ctx.lineWidth = 1.4; ctx.stroke();
    ctx.beginPath(); ctx.moveTo(cx - 5.5, cy + 0.3); ctx.lineTo(cx - 1.4, cy + 4.4); ctx.lineTo(cx + 5.8, cy - 4);
    ctx.strokeStyle = C.mint; ctx.lineWidth = 2.6; ctx.lineCap = 'round'; ctx.lineJoin = 'round'; ctx.stroke();
    fitSize(ctx, items[i], cw - 96, 'LatoSemi', 20, 13);
    ctx.fillStyle = '#e9ede8'; ctx.textBaseline = 'middle'; ctx.textAlign = 'left';
    ctx.fillText(items[i], x + 56, cy + 1);
    ctx.font = '12.5px FiraMonoBold'; ctx.fillStyle = 'rgba(255,107,61,0.85)'; ctx.textAlign = 'right';
    ctx.fillText(String(i + 1).padStart(2, '0'), x + cw - 18, cy + 1);
    ctx.restore();
  }

  // method card
  const lines = end.method || [];
  if (lines.length) {
    const my = 726, mh = 162;
    fillRR(ctx, COL.x, my, COL.w, mh, 18, 'rgba(255,255,255,0.038)', C.cardLine, 1.3);
    ctx.save();
    ctx.font = '12px LatoBlack'; ctx.fillStyle = C.accent; ctx.textBaseline = 'alphabetic';
    tracked(ctx, end.methodTitle || 'CAPTURED & VERIFIED', COL.x + 26, my + 31, 2.2, 'left');
    const lx = COL.x + 26, vx = COL.x + 156;
    lines.forEach((ln, i) => {
      const y = my + 60 + i * 26;
      ctx.font = '12.5px LatoBlack'; ctx.fillStyle = '#74828b';
      tracked(ctx, ln[0], lx, y, 1.6, 'left');
      fitSize(ctx, ln[1], COL.r - vx - 22, 'FiraMono', 14.5, 11.5);
      ctx.fillStyle = '#a7b4bc';
      ctx.fillText(ln[1], vx, y);
    });
    ctx.restore();
  }

  drawSource(ctx, end.source || '');
  ctx.restore();
}

// ---------- frame renderer ----------
let bgCanvas, shellRegular, shellIntro;

function drawFrame(ctx, t) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  ctx.fillStyle = '#0b1014'; ctx.fillRect(0, 0, W, H);
  ctx.drawImage(bgCanvas, 0, 0);

  // find scene + flat beat
  let scene = scenes[scenes.length - 1];
  for (const s of scenes) { if (t >= s.start && t < s.start + s.dur) { scene = s; break; } }
  const localT = t - scene.start;

  if (scene.kind === 'intro') {
    drawIntro(ctx, scene, localT, t, bgCanvas);
    return;
  }

  // find beat in scene
  let beat = scene.beats[scene.beats.length - 1];
  for (const b of scene.beats) { if (t >= b.start && t < b.start + b.dur) { beat = b; break; } }
  const beatLocal = t - beat.start;

  drawHeader(ctx);
  if (scene.kind === 'end') {
    drawEnd(ctx, scene, localT, t, bgCanvas);
  } else {
    const deviceAlpha = scene.index === 1 ? smooth(0, 0.35, localT) : 1;
    drawRegularScene(ctx, scene, beat, localT, beatLocal, t, deviceAlpha);
  }
  drawFooter(ctx, t);
}

// ---------- main ----------
async function main() {
  validateConfig();
  await loadAssets();
  bgCanvas = makeBackground();
  shellRegular = makeShell(DEV.x, DEV.y);
  shellIntro = makeShell(1216, 36);

  if (ARGS.includes('--check')) {
    console.log(`total ${TOTAL.toFixed(2)} s, ${TOTAL_FRAMES} frames @ ${FPS} fps, ${imgs.size} distinct real captures`);
    scenes.forEach((s, i) => {
      console.log(`${String(i).padStart(2)} ${(s.kind === 'scene' ? 'USE ' + String(s.num).padStart(2, '0') : s.kind.toUpperCase()).padEnd(8)} ` +
        `${s.start.toFixed(2).padStart(6)} → ${(s.start + s.dur).toFixed(2).padStart(6)}  (${s.dur.toFixed(2)} s, ${s.beats.length} beats)` +
        (s.title ? '  ' + s.title.replace(/\n/g, ' / ') : ''));
    });
    return;
  }

  const prevIdx = ARGS.indexOf('--preview');
  if (prevIdx >= 0) {
    const times = (ARGS[prevIdx + 1] || '').split(',').map(Number).filter(Number.isFinite);
    if (!times.length) throw new Error('--preview needs comma-separated times in seconds, e.g. --preview 2.5,14.2');
    const dir = path.join(WORK, 'preview');
    fs.mkdirSync(dir, { recursive: true });
    const c = createCanvas(W, H), ctx = c.getContext('2d');
    for (const tm of times) {
      drawFrame(ctx, clamp(tm, 0, TOTAL - 0.001));
      const name = `t${tm.toFixed(2).padStart(6, '0')}.png`;
      fs.writeFileSync(path.join(dir, name), c.toBuffer('image/png'));
      console.log('preview', tm.toFixed(2), path.join(dir, name));
    }
    return;
  }

  const out = argValue('--out', META.out || path.join(WORK, 'demo.mp4'));
  const startT = Number(argValue('--start', 0));
  const endT = Number(argValue('--end', TOTAL));
  const f0 = Math.max(0, Math.round(startT * FPS));
  const f1 = Math.min(TOTAL_FRAMES, Math.round(endT * FPS));
  if (!(f1 > f0)) throw new Error(`empty frame range ${startT}s..${endT}s (total ${TOTAL.toFixed(2)} s)`);

  const ffArgs = [
    '-y', '-hide_banner', '-loglevel', 'warning',
    '-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', `${W}x${H}`, '-r', String(FPS), '-i', '-',
    '-vf', 'format=yuv420p',
    '-c:v', 'libx264', '-preset', 'slow', '-crf', '18', '-profile:v', 'high', '-level', '4.2',
    '-pix_fmt', 'yuv420p', '-r', String(FPS), '-g', String(FPS * 2), '-keyint_min', String(FPS),
    '-movflags', '+faststart', '-an',
    '-metadata', `title=${META.videoTitle || `${META.name || 'Plugin'} ${META.version || ''}`.trim() + ' — Use-case demo'}`,
    '-metadata', `comment=${META.comment || 'Real eink-qemu X4 Pro 480x800 captures, composed at 1920x1080 @ 30 fps'}`,
    out,
  ];
  const ff = spawn('ffmpeg', ffArgs, { stdio: ['pipe', 'inherit', 'inherit'] });
  const c = createCanvas(W, H), ctx = c.getContext('2d');
  const t0 = Date.now();
  for (let f = f0; f < f1; f++) {
    drawFrame(ctx, f / FPS + 0.00001);
    const buf = c.data();
    if (!ff.stdin.write(buf)) await once(ff.stdin, 'drain');
    if ((f - f0) % 300 === 0) {
      const el = (Date.now() - t0) / 1000;
      process.stderr.write(`rendered ${f - f0 + 1}/${f1 - f0} frames (${(el).toFixed(1)} s)\n`);
    }
  }
  ff.stdin.end();
  const [code] = await once(ff, 'close');
  if (code !== 0) throw new Error('ffmpeg exited ' + code);
  console.log(`wrote ${out} (${f1 - f0} frames, ${(TOTAL).toFixed(2)} s) in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
}

main().catch((e) => { console.error(e.stack || e); process.exit(1); });

"use strict";

// [APP-277]
const scope = { bus: "B1", active: null, bands: [], spectrum: null, gonio: null, corr: null };
const SCOPE_FLOOR = -90;

function scopeWanted() {
  return moduleLoaded("moniteur-visuel") && document.visibilityState === "visible" && !!scope.spectrum && scope.spectrum.isConnected;
}

async function scopeSync() {
  const bus = scopeWanted() ? scope.bus : null;
  if (bus === scope.active) return;
  scope.active = bus;
  scope.bands = [];
  await call("audio_scope", { bus });
}

function scopeBlock() {
  if (!moduleLoaded("moniteur-visuel")) {
    scope.spectrum = null;
    queueMicrotask(scopeSync);
    return null;
  }
  const select = el("select", { "aria-label": "Bus analysé" }, ["A1", "A2", "B1", "B2"].map((b) => el("option", { value: b, text: b })));
  select.value = scope.bus;
  select.addEventListener("change", () => { scope.bus = select.value; scope.active = undefined; scopeSync(); });
  scope.spectrum = el("canvas", { class: "scope-spectrum", width: "210", height: "96", "aria-label": "Spectre" });
  scope.gonio = el("canvas", { class: "scope-gonio", width: "96", height: "96", "aria-label": "Goniomètre" });
  scope.corr = el("div", { class: "scope-corr", title: "Corrélation de phase : +1 mono, 0 très large, négatif = opposition de phase" }, [
    el("div", { class: "scope-corr-dot" }),
  ]);
  scope.active = undefined;
  queueMicrotask(scopeSync);
  return el("div", { class: "strip scope" }, [
    el("div", { class: "inline" }, [el("strong", { text: "Moniteur" }), select]),
    el("div", { class: "scope-row" }, [
      scope.spectrum,
      el("div", { class: "scope-side" }, [scope.gonio, scope.corr, el("div", { class: "scope-scale mono" }, [el("span", { text: "−1" }), el("span", { text: "0" }), el("span", { text: "+1" })])]),
    ]),
  ]);
}

// [APP-278]
function scopeDrawSpectrum(bands) {
  const c = scope.spectrum;
  if (!c) return;
  const ctx = c.getContext("2d");
  const { width: w, height: h } = c;
  if (scope.bands.length !== bands.length) scope.bands = bands.slice();
  ctx.clearRect(0, 0, w, h);
  ctx.strokeStyle = "rgba(255,255,255,0.07)";
  ctx.lineWidth = 1;
  for (let db = -12; db > SCOPE_FLOOR; db -= 12) {
    const y = Math.round(h * (db / SCOPE_FLOOR)) + 0.5;
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke();
  }
  const bw = w / bands.length;
  const grad = ctx.createLinearGradient(0, h, 0, 0);
  grad.addColorStop(0, "#3f63e8");
  grad.addColorStop(0.75, "#8fa8ff");
  grad.addColorStop(1, "#ff5d73");
  bands.forEach((db, i) => {
    const shown = Math.max(db, scope.bands[i] - 1.5);
    scope.bands[i] = shown;
    const level = Math.min(1, Math.max(0, 1 - shown / SCOPE_FLOOR));
    const bh = level * h;
    ctx.fillStyle = grad;
    ctx.fillRect(i * bw + 1, h - bh, Math.max(1, bw - 2), bh);
  });
  ctx.fillStyle = "rgba(163,169,189,0.8)";
  ctx.font = "9px sans-serif";
  [["100", 0.233], ["1k", 0.566], ["10k", 0.9]].forEach(([t, x]) => ctx.fillText(t, x * w - 8, h - 3));
}

function scopeDrawGonio(points, correlation) {
  const c = scope.gonio;
  if (!c) return;
  const ctx = c.getContext("2d");
  const { width: w, height: h } = c;
  const half = w / 2;
  ctx.clearRect(0, 0, w, h);
  ctx.strokeStyle = "rgba(255,255,255,0.1)";
  ctx.beginPath();
  ctx.moveTo(0, 0); ctx.lineTo(w, h);
  ctx.moveTo(w, 0); ctx.lineTo(0, h);
  ctx.moveTo(half, 0); ctx.lineTo(half, h);
  ctx.stroke();
  ctx.fillStyle = "rgba(163,169,189,0.8)";
  ctx.font = "9px sans-serif";
  ctx.fillText("L", 4, 11);
  ctx.fillText("R", w - 10, 11);
  ctx.fillStyle = "rgba(143,168,255,0.55)";
  for (const [x, y] of points) {
    ctx.fillRect(half + x * half - 0.75, half - y * half - 0.75, 1.5, 1.5);
  }
  const dot = scope.corr && scope.corr.firstChild;
  if (dot) {
    dot.style.left = `${((correlation + 1) / 2) * 100}%`;
    dot.classList.toggle("bad", correlation < 0);
  }
}

function initScope() {
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev) {
    ev.listen("lens://audio-scope", (msg) => {
      const s = msg.payload;
      if (!s || s.bus !== scope.active) return;
      scopeDrawSpectrum(s.bands);
      scopeDrawGonio(s.points, s.correlation);
    });
  }
  document.addEventListener("visibilitychange", scopeSync);
}

initScope();

"use strict";

// [APP-268]
const DRAW_TOOLS = [
  ["", "Déplacer"],
  ["pen", "Stylo"],
  ["highlighter", "Surligneur"],
  ["line", "Ligne"],
  ["arrow", "Flèche"],
  ["rect", "Rectangle"],
  ["text", "Texte"],
  ["eraser", "Gomme"],
];
const DRAW_W = 1920;
const DRAW_H = 1080;
const draw = { tool: "", color: "#ff3b5c", width: 6, strokes: [], loaded: false, live: null, canvas: null, input: null };

function drawHex(rgb) {
  return `#${rgb.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

function drawRgb(hex) {
  const m = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!m) return [255, 59, 92];
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function drawPoint(e) {
  const r = draw.canvas.getBoundingClientRect();
  return [((e.clientX - r.left) / r.width) * DRAW_W, ((e.clientY - r.top) / r.height) * DRAW_H];
}

// [APP-269]
function drawSegments(s) {
  const p = s.points;
  if (s.tool === "rect" && p.length >= 2) {
    const [a, b] = [p[0], p[p.length - 1]];
    const c = [b[0], a[1]];
    const d = [a[0], b[1]];
    return [[a, c, b, d, a]];
  }
  if (s.tool === "arrow" && p.length >= 2) {
    const [a, b] = [p[0], p[p.length - 1]];
    const len = Math.max(1e-3, Math.hypot(b[0] - a[0], b[1] - a[1]));
    const head = Math.min(Math.max(s.width * 4, 16), len * 0.6);
    const [ux, uy] = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    const side = (k) => [b[0] - head * (ux * 0.866 - k * uy * 0.5), b[1] - head * (uy * 0.866 + k * ux * 0.5)];
    return [[a, b], [side(1), b, side(-1)]];
  }
  if (s.tool === "line" && p.length >= 2) return [[p[0], p[p.length - 1]]];
  return [p];
}

function drawStroke(ctx, s, k) {
  ctx.save();
  if (s.tool === "text") {
    const size = Math.min(160, Math.max(18, s.width * 6)) * k;
    ctx.font = `${size}px sans-serif`;
    ctx.fillStyle = "rgba(0,0,0,0.55)";
    ctx.fillText(s.text, s.points[0][0] * k + 2, s.points[0][1] * k + 2);
    ctx.fillStyle = drawHex(s.color);
    ctx.fillText(s.text, s.points[0][0] * k, s.points[0][1] * k);
    ctx.restore();
    return;
  }
  const hl = s.tool === "highlighter";
  ctx.globalAlpha = hl ? 100 / 255 : 1;
  ctx.strokeStyle = drawHex(s.color);
  ctx.lineWidth = Math.max(1, (hl ? s.width * 3 : s.width) * k);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  for (const path of drawSegments(s)) {
    ctx.beginPath();
    ctx.moveTo(path[0][0] * k, path[0][1] * k);
    for (const q of path.slice(1)) ctx.lineTo(q[0] * k, q[1] * k);
    if (path.length === 1) ctx.lineTo(path[0][0] * k + 0.01, path[0][1] * k);
    ctx.stroke();
  }
  ctx.restore();
}

function drawRepaint() {
  const c = draw.canvas;
  if (!c) return;
  const r = c.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.round(r.width * dpr));
  const h = Math.max(1, Math.round(r.height * dpr));
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  const ctx = c.getContext("2d");
  ctx.clearRect(0, 0, w, h);
  const k = w / DRAW_W;
  const previewShown = !document.getElementById("program-img").hidden;
  if (!previewShown) for (const s of draw.strokes) drawStroke(ctx, s, k);
  if (draw.live) drawStroke(ctx, draw.live, k);
}

async function drawApply(command, args) {
  const v = await call(command, args);
  if (v) drawSet(v);
  return v;
}

function drawSet(v) {
  draw.loaded = !!v.loaded;
  draw.strokes = Array.isArray(v.strokes) ? v.strokes : [];
  document.getElementById("draw-tools").classList.toggle("off", !draw.loaded);
  if (!draw.loaded && draw.tool) drawSelect("");
  drawRepaint();
}

// [APP-270]
function drawSelect(tool) {
  draw.tool = tool;
  for (const b of document.querySelectorAll("#draw-tools [data-tool]")) {
    b.classList.toggle("active", b.dataset.tool === tool);
  }
  draw.canvas.classList.toggle("on", !!tool);
  draw.canvas.dataset.tool = tool;
  drawCloseText(false);
}

function drawCloseText(commit) {
  const box = draw.input;
  if (!box) return;
  draw.input = null;
  const text = box.value.trim();
  box.remove();
  if (commit && text) {
    drawApply("drawing_add", { stroke: { tool: "text", color: drawRgb(draw.color), width: draw.width, points: [box._at], text } });
  }
}

function drawOpenText(e, at) {
  drawCloseText(true);
  const screen = draw.canvas.parentElement;
  const r = screen.getBoundingClientRect();
  const box = el("input", { type: "text", class: "draw-text", maxlength: "200", placeholder: "Texte puis Entrée" });
  box._at = at;
  box.style.left = `${e.clientX - r.left}px`;
  box.style.top = `${e.clientY - r.top - 18}px`;
  box.style.color = draw.color;
  box.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter") drawCloseText(true);
    if (ev.key === "Escape") drawCloseText(false);
    ev.stopPropagation();
  });
  box.addEventListener("blur", () => drawCloseText(true));
  screen.append(box);
  draw.input = box;
  box.focus();
}

function initDrawing() {
  const bar = document.getElementById("draw-tools");
  const tools = DRAW_TOOLS.map(([id, label]) => el("button", {
    type: "button",
    "data-tool": id,
    class: id === "" ? "active" : "",
    text: label,
    onclick: () => drawSelect(id),
  }));
  const color = el("input", { type: "color", value: draw.color, title: "Couleur", "aria-label": "Couleur du dessin" });
  color.addEventListener("input", () => { draw.color = color.value; });
  const width = el("input", { type: "range", min: "2", max: "32", value: String(draw.width), title: "Épaisseur", "aria-label": "Épaisseur" });
  width.addEventListener("input", () => { draw.width = Number(width.value); });
  const undo = el("button", { type: "button", text: "Annuler", title: "Retire le dernier tracé", onclick: () => drawApply("drawing_undo") });
  const clear = el("button", { type: "button", text: "Tout effacer", onclick: () => drawApply("drawing_clear") });
  bar.append(...tools, el("span", { class: "sep" }), color, width, undo, clear);

  const screen = document.getElementById("program-img").parentElement;
  draw.canvas = el("canvas", { class: "draw-layer", "aria-label": "Surface de dessin" });
  screen.append(draw.canvas);
  new ResizeObserver(drawRepaint).observe(draw.canvas);
  new MutationObserver(drawRepaint).observe(document.getElementById("program-img"), { attributes: true, attributeFilter: ["hidden"] });

  draw.canvas.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || !draw.tool) return;
    e.preventDefault();
    const at = drawPoint(e);
    if (draw.tool === "text") { drawOpenText(e, at); return; }
    if (draw.tool === "eraser") {
      drawApply("drawing_erase", { x: at[0], y: at[1], radius: 16 });
      draw.live = { erasing: true, last: Date.now() };
    } else {
      draw.live = { tool: draw.tool, color: drawRgb(draw.color), width: draw.width, points: [at], text: "" };
    }
    draw.canvas.setPointerCapture(e.pointerId);
  });
  draw.canvas.addEventListener("pointermove", (e) => {
    const live = draw.live;
    if (!live) return;
    const at = drawPoint(e);
    if (live.erasing) {
      const now = Date.now();
      live.at = at;
      if (!live.last || now - live.last > 60) { live.last = now; live.at = null; drawApply("drawing_erase", { x: at[0], y: at[1], radius: 16 }); }
      return;
    }
    const prev = live.points[live.points.length - 1];
    if (live.tool === "pen" || live.tool === "highlighter") {
      if (Math.hypot(at[0] - prev[0], at[1] - prev[1]) >= 2 && live.points.length < 4000) live.points.push(at);
    } else {
      live.points = [live.points[0], at];
    }
    drawRepaint();
  });
  const finish = async () => {
    const live = draw.live;
    draw.live = null;
    if (live && live.erasing && live.at) drawApply("drawing_erase", { x: live.at[0], y: live.at[1], radius: 16 });
    if (!live || live.erasing) { drawRepaint(); return; }
    const v = await call("drawing_add", { stroke: live });
    if (v) drawSet(v); else drawRepaint();
  };
  draw.canvas.addEventListener("pointerup", finish);
  draw.canvas.addEventListener("pointercancel", () => { draw.live = null; drawRepaint(); });

  if (window.__TAURI__ && window.__TAURI__.event) {
    window.__TAURI__.event.listen("lens://drawing", async () => {
      const v = await call("drawing_state");
      if (v) drawSet(v);
    });
  }
  call("drawing_state").then((v) => { if (v) drawSet(v); });
}
initDrawing();

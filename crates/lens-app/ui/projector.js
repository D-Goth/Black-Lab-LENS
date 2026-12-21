// [APP-197]
const tauri = window.__TAURI__;
const invoke = tauri && tauri.core ? tauri.core.invoke : null;
const events = tauri && tauri.event;
const view = new URLSearchParams(location.search).get("vue") || "program";

function el(tag, attrs, children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (k === "text") node.textContent = v;
    else if (k === "class") node.className = v;
    else node.setAttribute(k, v);
  }
  for (const c of children || []) node.append(c);
  return node;
}

async function call(command, args) {
  if (!invoke) return null;
  try { return await invoke(command, args); } catch { return null; }
}

function pane(caption, emptyText, extra) {
  const img = el("img", { alt: caption });
  img.hidden = true;
  const empty = el("div", { class: "empty", text: emptyText });
  const node = el("div", { class: `pane ${extra || ""}` }, [img, empty, el("div", { class: "cap", text: caption })]);
  const show = (src) => {
    img.hidden = !src;
    empty.hidden = !!src;
    if (src) img.src = src;
  };
  return { node, show, img, cap: node.lastChild };
}

const PROGRAM_EMPTY = "Pas d'image : cliquez sur « Aperçu » dans LENS, ou lancez un stream ou un enregistrement.";
const PREVIEW_EMPTY = "Pas d'aperçu : activez le mode studio et choisissez une autre scène que celle à l'antenne.";

function single(kind) {
  const root = document.getElementById("root");
  const img = el("img", { alt: kind === "program" ? "Programme" : "Aperçu studio" });
  img.hidden = true;
  const empty = el("div", { class: "empty", text: kind === "program" ? PROGRAM_EMPTY : PREVIEW_EMPTY });
  root.replaceChildren(el("div", { class: "single" }, [img, empty]));
  const show = (src) => { img.hidden = !src; empty.hidden = !!src; if (src) img.src = src; };
  if (!events) return;
  if (kind === "program") {
    events.listen("lens://preview", (m) => { if (typeof m.payload === "string" && m.payload.startsWith("data:image/jpeg;base64,")) show(m.payload); });
  } else {
    events.listen("lens://studio-preview", (m) => show(m.payload ? `data:image/jpeg;base64,${m.payload}` : ""));
  }
}

async function multiview() {
  const root = document.getElementById("root");
  const next = pane("Aperçu — prochaine scène", PREVIEW_EMPTY, "next");
  const live = pane("Programme — à l'antenne", PROGRAM_EMPTY, "live");
  const grid = el("div", { class: "grid" });
  root.replaceChildren(el("div", { class: "multi" }, [el("div", { class: "top" }, [next.node, live.node]), grid]));
  const tiles = new Map();
  let data = await call("scenes_state");

  const draw = () => {
    if (!data) return;
    const scenes = data.scenes.slice(0, 8);
    for (const id of [...tiles.keys()]) if (!scenes.some((s) => s.id === id)) tiles.delete(id);
    grid.replaceChildren(...scenes.map((s) => {
      let t = tiles.get(s.id);
      if (!t) {
        t = pane(s.name, "En attente…", "tile");
        t.node.addEventListener("click", () => {
          const op = data.studio ? { op: "set_preview", scene: s.id } : { op: "set_active", scene: s.id };
          call("scenes_apply", { op });
        });
        tiles.set(s.id, t);
      }
      t.cap.textContent = s.name;
      t.node.classList.toggle("live", s.id === data.active);
      t.node.classList.toggle("next", !!data.studio && s.id === data.preview && s.id !== data.active);
      return t.node;
    }));
    next.node.hidden = !data.studio;
    next.node.parentElement.style.gridTemplateColumns = data.studio ? "1fr 1fr" : "1fr";
  };
  draw();

  if (!events) return;
  events.listen("lens://scenes-changed", (m) => { data = m.payload; draw(); });
  events.listen("lens://preview", (m) => { if (typeof m.payload === "string" && m.payload.startsWith("data:image/jpeg;base64,")) live.show(m.payload); });
  events.listen("lens://studio-preview", (m) => next.show(m.payload ? `data:image/jpeg;base64,${m.payload}` : ""));
  events.listen("lens://multiview", (m) => {
    const t = m.payload && tiles.get(m.payload.scene);
    if (t && typeof m.payload.image === "string") t.show(`data:image/jpeg;base64,${m.payload.image}`);
  });
}

function fullscreenKeys() {
  const toggle = () => call("projector_fullscreen");
  document.addEventListener("dblclick", (e) => { if (!e.target.closest(".tile")) toggle(); });
  document.addEventListener("keydown", (e) => {
    if (e.key === "F11") { e.preventDefault(); toggle(); }
    if (e.key === "Escape") call("projector_fullscreen", { on: false });
  });
  setTimeout(() => document.getElementById("hint").classList.add("gone"), 4000);
}

if (view === "multiview") multiview();
else single(view === "preview" ? "preview" : "program");
fullscreenKeys();

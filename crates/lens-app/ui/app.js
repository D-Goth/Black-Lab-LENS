"use strict";

// [APP-19]
const invoke = window.__TAURI__ && window.__TAURI__.core ? window.__TAURI__.core.invoke : null;

const ui = {
  state: null,
  filter: "Tous",
  query: "",
  busy: new Set(),
};

function el(tag, props = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key === "text") node.textContent = value;
    else if (key === "class") node.className = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value);
  }
  for (const child of children) node.append(child);
  return node;
}

function showBanner(message) {
  const banner = document.getElementById("banner");
  banner.textContent = message;
  banner.hidden = !message;
}

// [APP-20]
async function call(command, args) {
  if (!invoke) {
    showBanner("Cette interface doit être lancée depuis l'application LENS (cargo run -p lens-app).");
    return null;
  }
  try {
    const state = await invoke(command, args);
    showBanner("");
    return state;
  } catch (err) {
    showBanner(String(err));
    return null;
  }
}

function applyState(state) {
  if (!state) return;
  ui.state = state;
  document.body.classList.toggle("glass", state.glass);
  document.body.classList.toggle("no-glass", !state.glass);
  document.getElementById("glass-switch").setAttribute("aria-checked", String(state.glass));
  applyAppearance(state);
  document.getElementById("readonly").hidden = !state.read_only;
  document.getElementById("footer-modules").textContent = `Modules ${state.loaded_count}/${state.total}`;
  document.getElementById("footer-version").textContent = `v${state.version}`;
  renderCatalogue();
  refreshTwitchTools();
}

// [APP-210]
const WALLPAPER_NAMES = { nebuleuse: "Nébuleuse", aurore: "Aurore", crepuscule: "Crépuscule", ardoise: "Ardoise" };
let appearanceTimer = null;

function cssUrl(path) {
  const src = window.__TAURI__.core.convertFileSrc(path);
  return `url("${src.replace(/["\\\n]/g, encodeURIComponent)}")`;
}

function applyAppearance(state) {
  const a = state.appearance;
  const body = document.body;
  const root = document.documentElement;
  root.style.setProperty("--glass-blur", `${a.blur}px`);
  root.style.setProperty("--glass-alpha", String(a.opacity));
  root.style.setProperty("--glass-dim", String(a.dim));
  const image = a.wallpaper === "image" && state.wallpaper_path;
  body.dataset.wallpaper = image ? "image" : a.wallpaper;
  if (image) body.style.setProperty("--wallpaper", cssUrl(state.wallpaper_path));
  else body.style.removeProperty("--wallpaper");
  renderAppearance(state);
}

function renderAppearance(state) {
  const a = state.appearance;
  const tiles = Object.entries(WALLPAPER_NAMES).map(([id, name]) => ({ id, name, cls: `wp-${id}` }));
  if (state.wallpaper_path) tiles.push({ id: "image", name: "Mon image", url: cssUrl(state.wallpaper_path) });
  const box = document.getElementById("wallpapers");
  box.replaceChildren(...tiles.map((t) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = `wp ${t.cls || ""}${a.wallpaper === t.id ? " active" : ""}`;
    if (t.url) b.style.setProperty("--wallpaper", t.url);
    const label = document.createElement("span");
    label.textContent = t.name;
    b.append(label);
    b.addEventListener("click", () => editAppearance({ wallpaper: t.id }));
    return b;
  }));
  document.getElementById("wp-clear").disabled = !state.wallpaper_path;
  const set = (id, value, text) => {
    const input = document.getElementById(id);
    if (document.activeElement !== input) input.value = String(value);
    document.getElementById(`${id}-v`).textContent = text;
  };
  set("gl-blur", a.blur, `${Math.round(a.blur)} px`);
  set("gl-opacity", a.opacity, `${Math.round(a.opacity * 100)} %`);
  set("gl-dim", a.dim, `${Math.round(a.dim * 100)} %`);
  document.getElementById("glass-options").classList.toggle("disabled", !state.glass);
}

function editAppearance(change) {
  if (!ui.state) return;
  ui.state.appearance = { ...ui.state.appearance, ...change };
  applyAppearance(ui.state);
  clearTimeout(appearanceTimer);
  appearanceTimer = setTimeout(async () => {
    const state = await call("set_appearance", { appearance: ui.state.appearance });
    if (state) applyState(state);
  }, 300);
}

function initAppearance() {
  const slider = (id, key) => document.getElementById(id).addEventListener("input", (e) => editAppearance({ [key]: Number(e.target.value) }));
  slider("gl-blur", "blur");
  slider("gl-opacity", "opacity");
  slider("gl-dim", "dim");
  document.getElementById("wp-pick").addEventListener("click", async () => {
    const state = await call("pick_wallpaper");
    if (state) applyState(state);
  });
  document.getElementById("wp-clear").addEventListener("click", async () => {
    applyState(await call("clear_wallpaper"));
  });
}

// [APP-236]
let auraView = null;

function renderAura(v) {
  if (!v) return;
  auraView = v;
  document.getElementById("aura-enabled").checked = v.enabled;
  const port = document.getElementById("aura-port");
  if (document.activeElement !== port) port.value = String(v.port);
  document.getElementById("aura-lan").checked = v.lan;
  document.getElementById("aura-password-clear").hidden = !v.password;
  const where = v.lan ? "l'adresse IP de ce PC" : "127.0.0.1";
  let hint;
  if (!v.loaded) hint = "Le module Aura Link est déchargé (Catalogue) : le serveur reste arrêté.";
  else if (!v.enabled) hint = "Serveur arrêté.";
  else if (v.running) hint = `En écoute sur ${v.address}. Dans BLAST : hôte ${where}, port ${v.port}${v.password ? ", avec le mot de passe" : ", sans mot de passe"}. ${v.clients} client(s) connecté(s).`;
  else hint = "Serveur arrêté.";
  document.getElementById("aura-hint").textContent = `${v.password ? "Mot de passe enregistré. " : "Pas de mot de passe. "}${hint}`;
  const error = document.getElementById("aura-error");
  error.hidden = !v.error;
  error.textContent = v.error || "";
  const pill = document.getElementById("aura-status");
  pill.classList.toggle("on", v.running && v.clients > 0);
  if (!v.loaded || !v.enabled) pill.textContent = "Aura · arrêté";
  else if (!v.running) pill.textContent = "Aura · erreur";
  else if (v.clients === 0) pill.textContent = "Aura · en attente";
  else pill.textContent = `Aura · ${v.clients} connecté${v.clients > 1 ? "s" : ""}`;
}

async function saveAura() {
  const port = Number(document.getElementById("aura-port").value);
  renderAura(await call("aura_save", {
    enabled: document.getElementById("aura-enabled").checked,
    port: Number.isInteger(port) ? port : 4455,
    lan: document.getElementById("aura-lan").checked,
  }));
}

function initAura() {
  for (const id of ["aura-enabled", "aura-lan", "aura-port"]) {
    document.getElementById(id).addEventListener("change", saveAura);
  }
  const field = document.getElementById("aura-password");
  document.getElementById("aura-generate").addEventListener("click", async () => {
    const p = await call("aura_generate_password");
    if (p) { field.type = "text"; field.value = p; field.select(); }
  });
  document.getElementById("aura-password-save").addEventListener("click", async () => {
    const v = await call("aura_set_password", { password: field.value });
    if (v) { field.value = ""; field.type = "password"; renderAura(v); }
  });
  document.getElementById("aura-password-clear").addEventListener("click", async () => {
    renderAura(await call("aura_clear_password"));
  });
  window.__TAURI__.event.listen("lens://aura", (e) => renderAura(e.payload));
  call("aura_state").then(renderAura);
}

// [APP-257]
const hk = { list: [], scenes: [], strips: [] };

const HK_FIXED = [
  ["stream", "Commencer / arrêter le stream"],
  ["record", "Commencer / arrêter l'enregistrement"],
  ["record-pause", "Pause / reprise de l'enregistrement"],
  ["replay", "Lancer / arrêter le replay"],
  ["replay-save", "Sauver le replay"],
  ["transition", "Transition (mode studio)"],
  ["studio", "Mode studio oui / non"],
  ["preview", "Aperçu oui / non"],
  ["screenshot", "Capture d'écran du programme"],
  ["draw-clear", "Effacer le dessin"],
];

function hkActions() {
  return [
    ...HK_FIXED,
    ...hk.scenes.map((s) => [`scene:${s.id}`, `Scène : ${s.name}`]),
    ...hk.strips.map((s) => [`mute:${s.id}`, `Couper / rétablir : ${s.name}`]),
  ];
}

function keyLabel(keys) {
  return keys
    .replace(/Control/g, "Ctrl")
    .replace(/Key([A-Z])/g, "$1")
    .replace(/Digit(\d)/g, "$1")
    .replace(/Numpad(\w+)/g, "Pavé $1")
    .replace(/Arrow(\w+)/g, (_, d) => ({ Up: "↑", Down: "↓", Left: "←", Right: "→" }[d] || d));
}

function captureKeys(e) {
  const ignore = ["Control", "Shift", "Alt", "Meta", "OS"];
  if (ignore.some((k) => e.key === k || e.code.startsWith(k))) return null;
  const mods = [];
  if (e.ctrlKey) mods.push("Control");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  if (!/^[A-Za-z0-9]+$/.test(e.code)) return null;
  return [...mods, e.code].join("+");
}

function renderHotkeys() {
  const box = document.getElementById("hotkeys");
  const actions = hkActions();
  box.replaceChildren(...hk.list.map((h, i) => {
    const select = document.createElement("select");
    for (const [value, label] of actions) select.append(new Option(label, value, false, value === h.action));
    if (!actions.some(([v]) => v === h.action)) select.append(new Option(`(introuvable) ${h.action}`, h.action, false, true));
    select.addEventListener("change", () => { h.action = select.value; });
    const keys = document.createElement("input");
    keys.readOnly = true;
    keys.placeholder = "Cliquez puis appuyez…";
    keys.value = h.keys ? keyLabel(h.keys) : "";
    keys.className = "hk-keys mono";
    keys.addEventListener("keydown", (e) => {
      e.preventDefault();
      const combo = captureKeys(e);
      if (combo) { h.keys = combo; keys.value = keyLabel(combo); }
    });
    const del = document.createElement("button");
    del.type = "button";
    del.className = "btn ghost";
    del.textContent = "Supprimer";
    del.addEventListener("click", () => { hk.list.splice(i, 1); renderHotkeys(); });
    const row = document.createElement("div");
    row.className = "hk-row";
    row.append(select, keys, del);
    return row;
  }));
  if (!hk.list.length) {
    const p = document.createElement("p");
    p.className = "muted small";
    p.textContent = "Aucun raccourci pour l'instant.";
    box.append(p);
  }
}

function renderHotkeyView(v) {
  if (!v) return;
  hk.list = v.hotkeys.map((h) => ({ ...h }));
  renderHotkeys();
  const errors = document.getElementById("hk-errors");
  const lines = [...v.errors];
  if (v.wayland) lines.unshift("Session Wayland : les raccourcis globaux ne marchent que dans les applications X11 et dans LENS. Une session X11 ou le portail GlobalShortcuts de KDE est nécessaire pour qu'ils marchent partout.");
  errors.hidden = !lines.length;
  errors.textContent = lines.join(" · ");
}

async function refreshHotkeySources() {
  const scenes = await call("scenes_state");
  const audio = await call("audio_state");
  hk.scenes = scenes ? scenes.scenes.map((s) => ({ id: s.id, name: s.name })) : [];
  hk.strips = audio ? audio.strips.map((s) => ({ id: s.id, name: s.name })) : [];
  renderHotkeys();
}

async function initHotkeys() {
  await refreshHotkeySources();
  renderHotkeyView(await call("hotkeys_state"));
  document.getElementById("hk-add").addEventListener("click", () => {
    hk.list.push({ action: "stream", keys: "" });
    renderHotkeys();
  });
  document.getElementById("hk-save").addEventListener("click", async () => {
    const ready = hk.list.filter((h) => h.keys);
    const v = await call("hotkeys_save", { hotkeys: ready });
    if (v) {
      renderHotkeyView(v);
      document.getElementById("hk-state").textContent = `${v.hotkeys.length} raccourci(s) actif(s)`;
    }
  });
  const ev = window.__TAURI__.event;
  ev.listen("lens://scenes-changed", refreshHotkeySources);
  ev.listen("lens://audio-changed", refreshHotkeySources);
  ev.listen("lens://hotkey", (e) => {
    const { ok, message } = e.payload;
    if (typeof toast === "function" && message) toast(ok ? message : `Raccourci : ${message}`);
  });
}

// [APP-250]
const upd = { info: null, app: null };

function renderAbout(info) {
  if (!info) return;
  upd.app = info;
  const kind = { nsis: "installateur Windows", msi: "installateur Windows", appimage: "AppImage", deb: "paquet .deb", rpm: "paquet .rpm" }[info.installer];
  document.getElementById("about-version").textContent =
    `Black-Lab LENS ${info.version} · ${kind ? `installé par ${kind}` : "compilé depuis les sources"} · licence CC BY-NC 4.0`;
  document.getElementById("upd-auto").checked = info.check_on_start;
}

function renderUpdate(info) {
  upd.info = info;
  const box = document.getElementById("upd-box");
  const state = document.getElementById("upd-state");
  if (!info) { box.hidden = true; return; }
  if (!info.latest) {
    box.hidden = true;
    state.textContent = "Aucune version publiée pour l'instant.";
    return;
  }
  if (!info.newer) {
    box.hidden = true;
    state.textContent = `LENS est à jour (${info.current}).`;
    return;
  }
  state.textContent = "";
  box.hidden = false;
  document.getElementById("upd-title").textContent = `${info.name} disponible (vous avez la ${info.current})`;
  document.getElementById("upd-notes").textContent = info.notes || "";
  const install = document.getElementById("upd-install");
  install.hidden = !info.installable;
  document.getElementById("upd-progress").textContent = info.installable
    ? ""
    : "Copie compilée depuis les sources : mettez-la à jour avec git pull puis cargo build.";
}

function showUpdateBanner(info) {
  if (!info || !info.newer) return;
  document.getElementById("update-banner-text").textContent = `LENS ${info.latest} est disponible.`;
  document.getElementById("update-banner").hidden = false;
}

async function initUpdates() {
  renderAbout(await call("app_info"));
  document.getElementById("upd-auto").addEventListener("change", async (e) => {
    renderAbout(await call("save_updates", { checkOnStart: e.target.checked, skip: null }));
  });
  document.getElementById("upd-check").addEventListener("click", async () => {
    document.getElementById("upd-state").textContent = "Vérification…";
    const info = await call("check_update", { automatic: false });
    if (info) renderUpdate(info); else document.getElementById("upd-state").textContent = "";
  });
  const open = (url) => call("open_link", { url });
  document.getElementById("upd-releases").addEventListener("click", () => upd.app && open(upd.app.releases));
  document.getElementById("upd-page").addEventListener("click", () => upd.info && open(upd.info.url));
  document.getElementById("upd-skip").addEventListener("click", async () => {
    if (!upd.info) return;
    renderAbout(await call("save_updates", { checkOnStart: null, skip: upd.info.latest }));
    document.getElementById("upd-box").hidden = true;
    document.getElementById("update-banner").hidden = true;
  });
  document.getElementById("upd-install").addEventListener("click", async (e) => {
    e.target.disabled = true;
    document.getElementById("upd-progress").textContent = "Téléchargement…";
    await call("install_update");
    e.target.disabled = false;
    document.getElementById("upd-progress").textContent = "";
  });
  window.__TAURI__.event.listen("lens://update-progress", (e) => {
    const [done, total] = e.payload;
    const mo = (b) => (b / 1048576).toFixed(1).replace(".", ",");
    document.getElementById("upd-progress").textContent = total
      ? `Téléchargement : ${mo(done)} / ${mo(total)} Mo`
      : `Téléchargement : ${mo(done)} Mo`;
  });
  document.getElementById("update-banner-open").addEventListener("click", () => {
    document.getElementById("update-banner").hidden = true;
    document.querySelector('[data-view="parametres"]')?.click();
    document.getElementById("about-panel").scrollIntoView({ behavior: "smooth" });
  });
  document.getElementById("update-banner-close").addEventListener("click", () => {
    document.getElementById("update-banner").hidden = true;
  });
  if (upd.app && upd.app.check_on_start) {
    const info = await call("check_update", { automatic: true });
    if (info) { renderUpdate(info); showUpdateBanner(info); }
  }
}

function moduleLoaded(id) {
  return !!(ui.state && ui.state.modules.some((m) => m.id === id && m.loaded));
}

const LANGUAGES = [["fr", "Français"], ["en", "Anglais"], ["es", "Espagnol"], ["de", "Allemand"], ["it", "Italien"], ["pt", "Portugais"], ["ja", "Japonais"], ["other", "Autre"]];
const twitchTools = { state: "disconnected", info: null, categories: new Map(), timer: 0 };

// [APP-111]
function refreshTwitchTools() {
  const connected = twitchTools.state === "connected";
  document.getElementById("chat-send").hidden = !(connected && moduleLoaded("chat"));
  const panel = document.getElementById("info-panel");
  const showInfo = connected && moduleLoaded("infos-diffusion");
  panel.hidden = !showInfo;
  if (!showInfo) twitchTools.info = null;
  else if (panel.open && !twitchTools.info) loadChannelInfo();
}

// [APP-112]
function renderChannelInfo(info) {
  if (!info) return;
  twitchTools.info = info;
  twitchTools.categories.set(info.category, info.category_id);
  document.getElementById("info-title").value = info.title;
  document.getElementById("info-category").value = info.category;
  const langs = LANGUAGES.some(([k]) => k === info.language) ? LANGUAGES : [...LANGUAGES, [info.language, info.language]];
  fillSelect("info-lang", langs, info.language || "fr");
}

async function loadChannelInfo() {
  document.getElementById("info-msg").textContent = "Chargement…";
  const info = await call("twitch_channel_get");
  document.getElementById("info-msg").textContent = "";
  renderChannelInfo(info);
}

// [APP-113]
async function searchCategories() {
  const query = document.getElementById("info-category").value.trim();
  if (query.length < 2 || twitchTools.categories.has(query)) return;
  const found = await call("twitch_search_categories", { query });
  if (!found) return;
  for (const c of found) twitchTools.categories.set(c.name, c.id);
  document.getElementById("info-categories").replaceChildren(...found.map((c) => el("option", { value: c.name })));
}

// [APP-114]
function initTwitchTools() {
  document.getElementById("chat-send").addEventListener("submit", async (e) => {
    e.preventDefault();
    const input = document.getElementById("chat-input");
    const message = input.value.trim();
    if (!message) return;
    input.disabled = true;
    try {
      await invoke("twitch_send_chat", { message });
      input.value = "";
    } catch (err) {
      showBanner(String(err));
    } finally {
      input.disabled = false;
      input.focus();
    }
  });
  const panel = document.getElementById("info-panel");
  panel.addEventListener("toggle", () => { if (panel.open && !twitchTools.info) loadChannelInfo(); });
  document.getElementById("info-category").addEventListener("input", () => {
    clearTimeout(twitchTools.timer);
    twitchTools.timer = setTimeout(searchCategories, 400);
  });
  const save = document.getElementById("info-save");
  save.addEventListener("click", async () => {
    const msg = document.getElementById("info-msg");
    const name = document.getElementById("info-category").value.trim();
    const categoryId = name ? twitchTools.categories.get(name) : "";
    if (categoryId === undefined) {
      msg.textContent = "Choisissez une catégorie dans la liste proposée.";
      return;
    }
    save.disabled = true;
    msg.textContent = "Envoi…";
    const info = await call("twitch_channel_update", {
      title: document.getElementById("info-title").value,
      categoryId,
      language: document.getElementById("info-lang").value,
    });
    save.disabled = false;
    msg.textContent = info ? "Mis à jour sur Twitch." : "";
    renderChannelInfo(info);
  });
}

// [APP-21]
function switchView(name) {
  for (const tab of document.querySelectorAll(".tab")) {
    tab.classList.toggle("active", tab.dataset.view === name);
  }
  for (const view of document.querySelectorAll(".view")) {
    view.hidden = view.id !== `view-${name}`;
  }
}

function initials(name) {
  return name.split(/\s+/).map((w) => w[0]).join("").slice(0, 2).toUpperCase();
}

// [APP-22]
function renderCatalogue() {
  const state = ui.state;
  if (!state) return;

  const categories = ["Tous", "Chargés", ...new Set(state.modules.map((m) => m.category))];
  const filters = document.getElementById("filters");
  filters.replaceChildren(
    ...categories.map((label) =>
      el("button", {
        type: "button",
        class: label === ui.filter ? "active" : "",
        text: label,
        onclick: () => { ui.filter = label; renderCatalogue(); },
      }),
    ),
  );

  const q = ui.query.toLowerCase();
  const visible = state.modules.filter((m) => {
    if (ui.filter === "Chargés" && !m.loaded) return false;
    if (ui.filter !== "Tous" && ui.filter !== "Chargés" && m.category !== ui.filter) return false;
    return !q || m.name.toLowerCase().includes(q) || m.description.toLowerCase().includes(q);
  });

  document.getElementById("cat-count").textContent =
    `${state.loaded_count} chargés · ${state.total - state.loaded_count} déchargés`;

  document.getElementById("grid").replaceChildren(...visible.map(renderCard));
}

function renderCard(m) {
  const toggle = el("button", {
    type: "button",
    class: "switch",
    role: "switch",
    "aria-checked": String(m.loaded),
    "aria-label": `Charger ${m.name}`,
    onclick: () => toggleModule(m.id, !m.loaded),
  }, [el("span")]);
  if (ui.busy.has(m.id)) toggle.disabled = true;

  return el("article", { class: "card" }, [
    el("div", { class: "card-head" }, [
      el("div", { class: "card-icon", text: initials(m.name) }),
      el("div", { class: "card-title" }, [
        el("strong", { text: m.name }),
        el("span", { text: m.category }),
        el("span", { class: "author", text: m.author }),
      ]),
    ]),
    el("p", { text: m.description }),
    el("div", { class: "card-foot" }, [
      el("span", { class: m.loaded ? "badge on" : "badge", text: m.loaded ? "Chargé" : "Déchargé · 0 Mo" }),
      el("span", { class: "mono muted", text: `v${m.version}` }),
      el("div", { class: "spacer" }),
      toggle,
    ]),
  ]);
}

// [APP-23]
async function toggleModule(id, loaded) {
  ui.busy.add(id);
  renderCatalogue();
  const state = await call("set_module_loaded", { id, loaded });
  ui.busy.delete(id);
  if (state) applyState(state); else renderCatalogue();
  if (id === "multi-diffusion" && out.view) renderOutput(await call("output_state"));
  if (id === "surface-dessin") { const d = await call("drawing_state"); if (d) drawSet(d); }
  if (id === "moniteur-visuel") renderMixer(await call("audio_state"));
}

// [APP-24]
function renderStudioDemo() {
  document.getElementById("stats").replaceChildren(
    ...[["twitch", "Twitch"], ["youtube", "YouTube"], ["kick", "Kick"]].map(([key, label]) => el("div", { class: "stat", id: `stat-${key}` }, [
      el("div", { class: "label", text: label }),
      el("div", { class: "value mono", text: "—" }),
      el("div", { class: "sub", text: "" }),
    ])),
  );

  document.getElementById("metrics").replaceChildren(
    ...METRICS.map(([id, tip]) => el("div", { class: "metric mono", id: `mt-${id}`, title: tip }, [
      el("div", { class: "metric-top" }, [el("b", { text: id }), el("span", { class: "muted", id: `m-${id}`, text: "—" })]),
      el("div", { class: "bars", id: `bars-${id}` }),
    ])),
  );
  initHistory();
}

// [APP-224]
const METRICS = [
  ["CPU", "Processeur utilisé par LENS et ses FFmpeg"],
  ["GPU", "Carte graphique : moteur le plus occupé (3D, encodage…), toutes applications"],
  ["VRAM", "Mémoire vidéo utilisée par LENS et ses FFmpeg (Windows), sinon par toute la carte"],
  ["RAM", "Mémoire utilisée par LENS et ses FFmpeg"],
  ["RENDU", "Temps pour dessiner une image du programme. Barre pleine = le temps d'une image à la cadence de sortie"],
  ["ENC", "Images que l'encodeur n'a pas suivies"],
  ["DROP", "Images perdues avant l'envoi"],
  ["NET", "Débit envoyé"],
  ["CONG", "Congestion réseau"],
];
const HISTORY_MAX = 60;
const statHistory = { size: 60, data: Object.create(null) };

function initHistory() {
  try {
    const saved = Number(localStorage.getItem("lens.status-window"));
    if (saved === 30 || saved === 60) statHistory.size = saved;
  } catch { }
  const button = document.getElementById("sb-window");
  button.textContent = `${statHistory.size} s`;
  button.addEventListener("click", () => {
    statHistory.size = statHistory.size === 60 ? 30 : 60;
    button.textContent = `${statHistory.size} s`;
    try { localStorage.setItem("lens.status-window", String(statHistory.size)); } catch { }
    for (const [id] of METRICS) drawHistory(id);
  });
  document.getElementById("sb-logs").addEventListener("click", () => call("output_open_journals"));
}

function sample(id, value, text, lvl, ratio, detail) {
  const list = statHistory.data[id] || (statHistory.data[id] = []);
  list.push({ value, text, lvl, ratio: Math.max(0, Math.min(1, ratio || 0)), detail: detail || "" });
  if (list.length > HISTORY_MAX) list.shift();
  setMetric(id, text, lvl);
  drawHistory(id);
}

function drawHistory(id) {
  const box = document.getElementById(`bars-${id}`);
  if (!box) return;
  const list = (statHistory.data[id] || []).slice(-statHistory.size);
  const bars = [];
  for (let i = list.length; i < statHistory.size; i++) bars.push(el("span", { class: "empty" }));
  for (const p of list) {
    const bar = el("span", { class: p.value === null ? "empty" : p.lvl });
    if (p.value !== null) bar.style.height = `${Math.max(8, Math.round(p.ratio * 100))}%`;
    bars.push(bar);
  }
  box.replaceChildren(...bars);
  const values = list.map((p) => p.value).filter((v) => v !== null);
  const tile = document.getElementById(`mt-${id}`);
  const tip = (METRICS.find(([m]) => m === id) || [id, ""])[1];
  const last = list[list.length - 1];
  let summary = "";
  if (values.length) {
    const fmt = (v) => dbf.format(Math.round(v * 10) / 10);
    const avg = values.reduce((a, b) => a + b, 0) / values.length;
    summary = `\nSur ${statHistory.size} s : min ${fmt(Math.min(...values))} · moy ${fmt(avg)} · max ${fmt(Math.max(...values))}`;
  }
  tile.title = `${tip}${last && last.detail ? `\n${last.detail}` : ""}${summary}`;
}

function windowMax(id, value) {
  const list = (statHistory.data[id] || []).slice(-statHistory.size).map((p) => p.value).filter((v) => v !== null);
  return Math.max(value || 0, ...list, 1);
}

const PLATFORM_BADGE = { twitch: ["T", "pf pf-twitch"], youtube: ["Y", "pf pf-youtube"], kick: ["K", "pf pf-kick"] };
const MAX_CHAT_LINES = 200;
const nf = new Intl.NumberFormat("fr-FR");

// [APP-41]
function pushChatLine(node) {
  const list = document.getElementById("chat-list");
  document.getElementById("chat-empty").hidden = true;
  const atBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 40;
  list.append(node);
  while (list.children.length > MAX_CHAT_LINES) list.firstElementChild.remove();
  if (atBottom) list.scrollTop = list.scrollHeight;
}

function badge(platform) {
  const [letter, cls] = PLATFORM_BADGE[platform] || ["?", "pf"];
  return el("span", { class: cls, text: letter });
}

// [APP-42]
function onPlatformEvent(e) {
  switch (e.kind) {
    case "chat": {
      const who = el("span", { class: "who", text: e.user });
      if (e.color) who.style.color = e.color;
      pushChatLine(el("li", { class: "chat-line" }, [badge(e.platform), who, el("span", { text: e.text })]));
      break;
    }
    case "follow":
      pushChatLine(el("li", { class: "chat-line system" }, [badge(e.platform), el("span", { text: `${e.user} suit la chaîne` })]));
      break;
    case "subscribe":
      pushChatLine(el("li", { class: "chat-line system" }, [badge(e.platform), el("span", { text: `${e.user} s'abonne (${e.tier})` })]));
      break;
    case "raid":
      pushChatLine(el("li", { class: "chat-line system" }, [badge(e.platform), el("span", { text: `Raid de ${e.from} avec ${nf.format(e.viewers)} viewers` })]));
      break;
    case "resub":
      pushChatLine(el("li", { class: "chat-line system" }, [badge(e.platform), el("span", { text: `${e.user} se réabonne (${e.months} mois)` })]));
      break;
    case "gift_subs":
      pushChatLine(el("li", { class: "chat-line system" }, [badge(e.platform), el("span", { text: `${e.user || "Anonyme"} offre ${nf.format(e.count)} abonnement${e.count > 1 ? "s" : ""}` })]));
      break;
    case "cheer":
      pushChatLine(el("li", { class: "chat-line system" }, [badge(e.platform), el("span", { text: `${e.user || "Anonyme"} envoie ${nf.format(e.bits)} bit${e.bits > 1 ? "s" : ""}` })]));
      break;
    case "live":
      setStat(e.platform, { live: e.live });
      break;
    case "stats":
      setStat(e.platform, e);
      break;
  }
}

// [APP-43]
function setStat(platform, s) {
  const tile = document.getElementById(`stat-${platform}`);
  if (!tile) return;
  tile.classList.toggle("live", !!s.live);
  tile.querySelector(".value").textContent = s.live ? nf.format(s.viewers ?? 0) : "Hors ligne";
  if (s.followers !== undefined && s.followers !== null) {
    tile.querySelector(".sub").textContent = `${nf.format(s.followers)} followers`;
  }
}

// [APP-44]
function renderTwitch(v) {
  if (!v) return;
  const labels = {
    disconnected: "Non connecté",
    pending: "En attente de validation",
    connecting: "Connexion…",
    connected: `Connecté · ${v.login || ""}`,
    paused: "Compte enregistré · en pause (chargez Chat, Statistiques ou Gamebar)",
  };
  document.getElementById("tw-state").textContent = labels[v.state] || v.state;
  const input = document.getElementById("tw-client");
  if (document.activeElement !== input) input.value = v.client_id || "";
  document.getElementById("tw-pending").hidden = v.state !== "pending";
  document.getElementById("tw-code").textContent = v.user_code || "";
  const linked = ["connected", "connecting", "paused"].includes(v.state);
  document.getElementById("tw-login").hidden = linked || v.state === "pending";
  document.getElementById("tw-logout").hidden = !linked;
  const msg = document.getElementById("tw-msg");
  msg.textContent = v.message || "";
  msg.hidden = !v.message;
  twitchTools.state = v.state;
  refreshTwitchTools();
  const empty = document.getElementById("chat-empty");
  if (v.state === "connected" && document.getElementById("chat-list").children.length === 0) {
    empty.textContent = "Connecté à Twitch. Les messages s'afficheront ici.";
  }
}

// [APP-45]
function initPlatforms() {
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev) {
    ev.listen("lens://event", (msg) => onPlatformEvent(msg.payload));
    ev.listen("lens://platforms", async (msg) => {
      renderTwitch(msg.payload);
      if (["connected", "paused", "disconnected"].includes(msg.payload.state)) renderOutput(await call("output_state"));
    });
  }
  const run = async (command, args) => renderTwitch(await call(command, args));
  document.getElementById("tw-save").addEventListener("click", () =>
    run("twitch_set_client_id", { clientId: document.getElementById("tw-client").value }));
  document.getElementById("tw-login").addEventListener("click", () => run("twitch_login"));
  document.getElementById("tw-cancel").addEventListener("click", () => run("twitch_cancel"));
  document.getElementById("tw-logout").addEventListener("click", () => run("twitch_disconnect"));
  document.getElementById("tw-open").addEventListener("click", () => call("twitch_open_activation"));
}

const dbf = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

function formatDb(db) {
  return db <= -99 ? "−∞ dB" : `${dbf.format(db).replace("-", "−")} dB`;
}

function meterPercent(db) {
  return Math.max(0, Math.min(100, ((db + 60) / 66) * 100));
}

// [APP-116]
function roleButton(s) {
  if (s.role === "desktop" || s.role === "app") {
    const what = s.role === "desktop" ? "Son du PC" : "Application";
    return el("span", {
      class: s.running ? "kind real role" : "kind role",
      text: what,
      title: "Déjà dans vos enceintes : jamais renvoyé en écoute (A1/A2), pour éviter l'écho.",
    });
  }
  const line = s.role === "line";
  const label = line ? "Ligne" : "Micro";
  return el("button", {
    type: "button",
    class: s.running ? "kind real role" : "kind role",
    text: s.running ? `Entrée réelle · ${label}` : `Indisponible · ${label}`,
    title: line
      ? "Ligne (platine, synthé…) : peut aller dans le casque. Cliquez pour repasser en Micro."
      : "Micro : jamais dans le casque ni les enceintes. Cliquez pour passer en Ligne.",
    onclick: async () => renderMixer(await call("audio_set_role", { id: s.id, role: line ? "mic" : "line" })),
  });
}

// [APP-290]
function echoWarning(s) {
  if (!s.echo_risk) return [];
  return [el("span", {
    class: "kind warn",
    text: "Risque d'écho",
    title: "L'écoute A1 sort sur la sortie par défaut, que « Son du PC » capte aussi : ce que vous écoutez repartirait dans le direct. Choisissez une autre sortie pour l'écoute (casque, carte son), ou installez les outils PipeWire (pw-record, pw-link, pw-dump) pour que LENS s'exclue de la capture.",
  })];
}

// [APP-62]
function renderMixer(v) {
  if (!v) return;
  const mixer = document.getElementById("mixer");
  if (!v.active) {
    mixer.replaceChildren(el("p", { class: "muted", text: "Chargez le module « Mélangeur multi-bus » dans le Catalogue pour activer l'audio." }));
    return;
  }
  const strips = v.strips.map((s) => {
    const fill = el("div", { class: "meter-fill" });
    const db = el("span", { class: "db mono", text: formatDb(s.fader_db) });
    const fader = el("input", { type: "range", min: "0", max: "100", value: String(s.fader), "aria-label": `Volume ${s.name}` });
    fader.addEventListener("change", async () => renderMixer(await call("audio_set_fader", { id: s.id, fader: Number(fader.value) })));
    const buses = s.buses.map((b) => {
      const locked = b.locked;
      const btn = el("button", {
        type: "button",
        class: b.on ? "bus on" : "bus",
        text: b.bus,
        title: locked ? "Micro : jamais renvoyé dans le casque ou les enceintes (passez l'entrée en Ligne pour l'écouter)" : `Envoyer vers ${b.bus}`,
        onclick: async () => renderMixer(await call("audio_set_route", { id: s.id, bus: b.bus, on: !b.on })),
      });
      if (locked && !b.on) btn.disabled = true;
      return btn;
    });
    const foot = [el("button", {
      type: "button",
      class: s.muted ? "mute on" : "mute",
      text: s.muted ? "Muet" : "Actif",
      onclick: async () => renderMixer(await call("audio_set_mute", { id: s.id, muted: !s.muted })),
    })];
    if (s.id !== "defaut") {
      foot.push(el("button", {
        type: "button",
        class: "mute",
        text: "×",
        "aria-label": `Retirer ${s.name}`,
        onclick: async () => renderMixer(await call("audio_remove_input", { id: s.id })),
      }));
    }
    const detail = s.id.startsWith("systeme:aura") ? [el("span", { class: "strip-detail muted small", text: "En attente de BLAST…" })] : [];
    return el("div", { class: s.running ? "strip" : "strip off", "data-id": s.id }, [
      el("strong", { text: s.name, title: s.name }),
      ...detail,
      roleButton(s),
      ...echoWarning(s),
      el("div", { class: "strip-mid" }, [el("div", { class: "meter" }, [fill]), fader]),
      db,
      el("div", { class: "buses" }, buses),
      el("div", { class: "strip-foot" }, foot),
    ]);
  });

  const used = new Set(v.strips.map((s) => s.id));
  const free = v.devices.filter((d) => !used.has(d));
  const children = [...strips];
  if (v.active) {
    const options = [];
    if (free.length) options.push(el("optgroup", { label: "Micros et entrées" }, free.map((d) => el("option", { value: d, text: d }))));
    const system = [];
    if (!used.has("systeme:bureau")) system.push(el("option", { value: "@desktop", text: "Son du PC (tout)" }));
    // [APP-274]
    if (!v.strips.some((s) => s.id === "systeme:aura")) {
      system.push(el("option", { value: "@blast", text: "BLAST (Aura) sur ce PC" }));
    }
    system.push(el("option", { value: "@blast-net", text: "BLAST sur un autre PC (Aura)…" }));
    system.push(el("option", { value: "@app", text: "Une application…" }));
    options.push(el("optgroup", { label: "Son du PC" }, system));
    const select = el("select", { "aria-label": "Ajouter une entrée audio" }, options);
    const add = async () => {
      if (select.value === "@desktop") renderMixer(await call("audio_add_system", { exe: null }));
      else if (select.value === "@blast") renderMixer(await call("audio_add_blast", { host: null, port: null }));
      else if (select.value === "@blast-net") openBlastPicker();
      else if (select.value === "@app") openAppPicker();
      else renderMixer(await call("audio_add_input", { name: select.value }));
    };
    children.push(el("div", { class: "strip add" }, [
      el("strong", { text: "Ajouter une entrée" }),
      select,
      el("button", { type: "button", class: "btn", text: "Ajouter", onclick: add }),
    ]));
  }
  children.push(masterBlock(v));
  const scopeEl = typeof scopeBlock === "function" ? scopeBlock() : null;
  if (scopeEl) children.push(scopeEl);
  if (v.errors.length) {
    children.push(el("p", { class: "muted audio-error", text: v.errors.join(" · ") }));
  }
  mixer.replaceChildren(...children);
}

// [APP-291]
function openBlastPicker() {
  const host = el("input", { type: "text", maxlength: "253", placeholder: "ex. 192.168.1.20 ou studio.local", "aria-label": "Adresse du poste BLAST" });
  const port = el("input", { type: "number", min: "1", max: "65535", value: "4460", "aria-label": "Port" });
  const err = el("p", { class: "muted small", "aria-live": "polite" });
  const add = async () => {
    const h = host.value.trim();
    if (!/^[A-Za-z0-9.:-]{1,253}$/.test(h)) {
      err.textContent = "Indiquez l'adresse du poste où tourne BLAST.";
      return;
    }
    const v = await call("audio_add_blast", { host: h, port: Number(port.value) || 4460 });
    if (v) { closeDialog(); renderMixer(v); }
  };
  const body = el("div", { class: "dialog-body" }, [
    el("p", { class: "muted small", text: "Dans BLAST : Réglages → Aura → Son vers LENS, mode « Réseau local ». LENS se connecte avec son mot de passe Aura (Réglages → Aura de LENS), qui doit être le même que dans BLAST." }),
    el("label", { text: "Adresse du poste BLAST" }, [host]),
    el("label", { text: "Port" }, [port]),
    err,
    el("button", { type: "button", class: "btn primary", text: "Ajouter", onclick: add }),
  ]);
  openDialog("BLAST sur un autre PC", body);
  host.focus();
}

// [APP-181]
async function openAppPicker() {
  const body = el("div", { class: "dialog-body" }, [el("p", { class: "muted small", text: "Recherche des applications qui jouent du son…" })]);
  openDialog("Capter le son d'une application", body);
  const choose = async (exe) => {
    const v = await call("audio_add_system", { exe });
    if (v) { closeDialog(); renderMixer(v); }
  };
  const apps = (await call("audio_running_apps")) || [];
  const list = apps.length
    ? el("div", { class: "app-list" }, apps.map((a) => el("button", { type: "button", class: "btn", text: a.name === a.exe ? a.name : `${a.name} (${a.exe})`, onclick: () => choose(a.exe) })))
    : el("p", { class: "muted small", text: "Aucune application ne joue de son en ce moment. Lancez-la, ou choisissez son exécutable." });
  const manual = el("input", { type: "text", maxlength: "128", placeholder: "ex. spotify.exe, foobar2000, blast", "aria-label": "Nom de l'exécutable" });
  const browse = el("button", { type: "button", class: "btn", text: "Parcourir…", onclick: async () => {
    const path = await call("pick_file", { kind: "exe" });
    if (path) manual.value = path;
  } });
  const ok = el("button", { type: "button", class: "btn primary", text: "Ajouter", onclick: () => { if (manual.value.trim()) choose(manual.value.trim()); } });
  body.replaceChildren(
    el("p", { class: "muted small", text: "Seul le son de l'application choisie arrive dans cette tranche. Si elle n'est pas lancée, LENS l'attend et la capte dès qu'elle démarre." }),
    list,
    el("label", { class: "field" }, [el("span", { text: "Ou par son exécutable" }), el("div", { class: "inline" }, [manual, browse])]),
    el("div", { class: "inline end" }, [ok]),
  );
}

// [APP-122]
function masterBlock(v) {
  const meters = ["A1", "A2", "B1", "B2"].map((b) => el("div", { class: "bus-meter", "data-id": `bus:${b}` }, [
    el("span", { class: "mono", text: b }),
    el("div", { class: "bar" }, [el("div", { class: "fill" })]),
  ]));
  const m = v.monitor;
  const enabled = el("input", { type: "checkbox", "aria-label": "Écouter A1" });
  enabled.checked = m.enabled;
  const choices = [["", "Sortie par défaut"], ...v.outputs.map((o) => [o, o])];
  if (m.device && !v.outputs.includes(m.device)) choices.push([m.device, `${m.device} (absente)`]);
  const select = el("select", { "aria-label": "Sortie casque A1" }, choices.map(([value, label]) => el("option", { value, text: label })));
  select.value = m.device;
  const apply = async () => renderMixer(await call("audio_set_monitor", { enabled: enabled.checked, device: select.value }));
  enabled.addEventListener("change", apply);
  select.addEventListener("change", apply);
  let state;
  if (!m.enabled) state = "Écoute coupée";
  else if (m.error) state = m.error;
  else if (m.active) state = `Écoute sur ${m.active}`;
  else state = "Démarrage…";
  return el("div", { class: "strip master" }, [
    el("strong", { text: "Bus" }),
    ...meters,
    el("label", { class: "check" }, [enabled, " Casque (A1)"]),
    select,
    el("span", { class: m.error ? "kind warn" : "kind", text: state, title: state }),
  ]);
}

// [APP-63]
function onLevels(levels) {
  for (const l of levels) {
    if (l.id.startsWith("bus:")) {
      const bus = document.querySelector(`.bus-meter[data-id="${CSS.escape(l.id)}"] .fill`);
      if (bus) bus.style.width = `${meterPercent(l.peak_db)}%`;
      continue;
    }
    const strip = document.querySelector(`.strip[data-id="${CSS.escape(l.id)}"]`);
    if (!strip) continue;
    strip.querySelector(".meter-fill").style.height = `${meterPercent(l.peak_db)}%`;
    const detail = strip.querySelector(".strip-detail");
    if (detail && l.detail !== null && l.detail !== undefined) {
      detail.textContent = l.detail || "Rien à l'antenne";
      detail.title = detail.textContent;
    }
    strip.querySelector(".meter").classList.toggle("clip", l.peak_db > -1);
    strip.querySelector(".db").textContent = l.lufs !== null && l.lufs !== undefined
      ? `${dbf.format(l.lufs).replace("-", "−")} LUFS`
      : formatDb(l.peak_db);
  }
}

// [APP-64]
async function initAudio() {
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev) {
    ev.listen("lens://audio", (msg) => onLevels(msg.payload));
    ev.listen("lens://audio-changed", async () => renderMixer(await call("audio_state")));
  }
  renderMixer(await call("audio_state"));
}

const out = { view: null, streaming: false, recording: false };

function fillSelect(id, items, selected) {
  const select = document.getElementById(id);
  select.replaceChildren(...items.map(([value, label]) => el("option", { value: String(value), text: label })));
  select.value = String(selected);
}

// [APP-86]
function renderOutput(v) {
  if (!v) return;
  out.view = v;
  setPreview(!!v.previewing);
  const s = v.settings;
  fillSelect("out-service", v.services.map((x) => [x.key, x.label]), s.service);
  const svc = v.services.find((x) => x.key === s.service);
  renderTargets(v.destinations, v.multi);
  const server = document.getElementById("out-server");
  server.value = (s.servers && s.servers[s.service]) || "";
  server.placeholder = svc && svc.server ? `Automatique : ${svc.server}` : "rtmp(s)://… copié depuis le tableau de bord";
  const twitch = s.service === "twitch";
  const auto = twitch && v.twitch_account;
  document.getElementById("out-key-row").hidden = auto;
  let hint;
  if (auto) {
    hint = "Récupérée automatiquement depuis votre compte Twitch connecté, à chaque démarrage. Jamais affichée ni enregistrée par LENS.";
  } else if (v.key_hint) {
    hint = `Clé enregistrée dans le trousseau : ${v.key_hint}`;
  } else if (twitch) {
    hint = "Astuce : connectez votre compte dans Comptes et plateformes, LENS récupérera la clé tout seul (comme OBS).";
  } else {
    hint = "Aucune clé enregistrée pour ce service.";
  }
  document.getElementById("out-key-hint").textContent = hint;
  document.getElementById("out-key-clear").hidden = !v.key_hint || auto;
  document.getElementById("out-bwtest-label").hidden = !twitch;
  document.getElementById("out-bwtest-row").hidden = !twitch;
  document.getElementById("out-bwtest").checked = !!s.twitch_bandwidth_test;
  fillSelect("out-res", v.resolutions.map((r) => [r, r.replace("x", " × ")]), `${s.width}x${s.height}`);
  fillSelect("out-fps", [[30, "30"], [60, "60"]], s.fps);
  fillSelect("out-preview-width", [[640, "Économe (640 px)"], [960, "Standard (960 px)"], [1280, "Nette (1280 px)"]], s.preview_width);
  fillSelect("out-preview-fps", [[10, "10 (économe)"], [30, "30"], [60, "60 (plus gourmand)"]], s.preview_fps);
  fillSelect("out-replay", v.replay_seconds.map((n) => [n, n < 60 ? `${n} secondes` : `${n / 60} minute${n > 60 ? "s" : ""}`]), s.replay_seconds);
  setReplay(!!v.replaying);
  fillSelect("out-encoder", [["auto", "Automatique (meilleur disponible)"], ...v.encoders.map((e) => [e.key, e.label])],
    v.encoders.some((e) => e.key === s.encoder) ? s.encoder : "auto");
  document.getElementById("out-vkbps").value = s.video_kbps;
  fillSelect("out-audio", [["mic", "Mélangeur LENS (B1 au stream, B2 à l'enregistrement)"], ["tone", "Bip de test (440 Hz)"], ["none", "Aucun son"]], s.audio_source);
  fillSelect("out-akbps", v.audio_kbps.map((k) => [k, String(k)]), s.audio_kbps);
  document.getElementById("out-recdir").value = s.record_dir;
  document.getElementById("out-ffmpeg").value = s.ffmpeg_path;
  document.getElementById("out-ffmpeg-state").textContent = v.ffmpeg
    ? `FFmpeg ${v.ffmpeg.version} trouvé · ${v.encoders.length} encodeur(s) utilisable(s)${v.ffmpeg.desktop_duplication ? " · capture d'écran par la carte graphique" : ""}`
    : v.detected ? "FFmpeg introuvable : installez-le ou indiquez son chemin." : "Détection…";
  setLiveButtons(v.streaming, v.recording);
  if (v.recording) setRecordPaused(!!v.record_paused);
  const pauseBtn = document.getElementById("btn-rec-pause");
  pauseBtn.disabled = v.recording && !v.record_pausable;
  pauseBtn.title = pauseBtn.disabled
    ? "Pause possible seulement avec l'image des scènes et le son du mélangeur"
    : "Met l'enregistrement en pause : le stream continue";
  if (v.error) showBanner(v.error);
}

// [APP-102]
function renderTargets(destinations, multi) {
  const box = document.getElementById("out-targets");
  const rows = destinations.map((d) => {
    const input = el("input", { type: multi ? "checkbox" : "radio", name: "out-target" });
    input.checked = d.enabled;
    input.dataset.key = d.key;
    let state;
    if (d.account) state = "clé via le compte";
    else if (d.has_key) state = "clé enregistrée";
    else state = "clé manquante";
    if (!d.server) state += " · serveur à indiquer";
    const row = el("label", { class: "check" });
    row.append(input, ` ${d.label}`, el("span", { class: "muted small", text: state }));
    return row;
  });
  if (!multi) rows.push(el("p", { class: "muted small", text: "Une seule destination : chargez le module « Multi-diffusion » dans le Catalogue pour en cocher plusieurs." }));
  box.replaceChildren(...rows);
}

function readOutputForm() {
  const [w, h] = document.getElementById("out-res").value.split("x").map(Number);
  const prev = out.view ? out.view.settings : { servers: {}, service: "twitch" };
  const servers = { ...(prev.servers || {}) };
  servers[prev.service] = document.getElementById("out-server").value.trim();
  const targets = [...document.querySelectorAll("#out-targets input:checked")].map((i) => i.dataset.key);
  return {
    service: document.getElementById("out-service").value,
    server: "",
    servers,
    targets,
    video_source: "scene",
    audio_source: document.getElementById("out-audio").value,
    width: w,
    height: h,
    fps: Number(document.getElementById("out-fps").value),
    preview_fps: Number(document.getElementById("out-preview-fps").value),
    preview_width: Number(document.getElementById("out-preview-width").value),
    encoder: document.getElementById("out-encoder").value,
    video_kbps: Number(document.getElementById("out-vkbps").value),
    audio_kbps: Number(document.getElementById("out-akbps").value),
    record_dir: document.getElementById("out-recdir").value.trim(),
    ffmpeg_path: document.getElementById("out-ffmpeg").value.trim(),
    twitch_bandwidth_test: document.getElementById("out-bwtest").checked,
    replay_seconds: Number(document.getElementById("out-replay").value),
  };
}

function formatUptime(s) {
  const h = String(Math.floor(s / 3600)).padStart(2, "0");
  const m = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const sec = String(s % 60).padStart(2, "0");
  return `${h}:${m}:${sec}`;
}

// [APP-241]
function setReplay(on) {
  out.replaying = on;
  const btn = document.getElementById("btn-replay");
  btn.textContent = on ? "Arrêter le replay" : "Replay";
  btn.className = on ? "btn danger" : "btn";
  document.getElementById("btn-replay-save").hidden = !on;
}

// [APP-261]
function setRecordPaused(paused) {
  out.recordPaused = paused;
  const btn = document.getElementById("btn-rec-pause");
  btn.textContent = paused ? "Reprendre" : "Pause";
  btn.classList.toggle("on", paused);
}

// [APP-87]
function setLiveButtons(streaming, recording) {
  out.streaming = streaming;
  out.recording = recording;
  document.getElementById("btn-rec-pause").hidden = !recording;
  if (!recording) setRecordPaused(false);
  const stream = document.getElementById("btn-stream");
  stream.textContent = streaming ? "Arrêter le stream" : "Commencer le stream";
  stream.className = streaming ? "btn danger" : "btn primary";
  const rec = document.getElementById("btn-rec");
  rec.textContent = recording ? "Arrêter l'enregistrement" : "Enregistrer";
  rec.className = recording ? "btn danger" : "btn";
  if (!streaming && !recording) {
    document.getElementById("live-pill").hidden = true;
    for (const id of ["ENC", "DROP", "NET", "CONG"]) setMetric(id, "—", "");
  }
}

function setMetric(id, text, level) {
  const node = document.getElementById(`m-${id}`);
  if (!node) return;
  node.textContent = text;
  node.className = level || "muted";
}

function level(value, warn, bad) {
  return value >= bad ? "bad" : value >= warn ? "warn" : "good";
}

// [APP-88]
// [APP-129]
const preview = { last: 0, active: false };

function setPreview(active) {
  preview.active = active;
  const btn = document.getElementById("preview-toggle");
  btn.classList.toggle("on", active);
  btn.textContent = active ? "Aperçu actif" : "Aperçu";
  if (!active) {
    document.getElementById("program-img").hidden = true;
    document.getElementById("program-empty").hidden = false;
    document.getElementById("program-empty").textContent = out.streaming || out.recording
      ? "Aperçu en pause : le direct continue. Cliquez sur « Aperçu » pour le revoir."
      : "Cliquez sur « Aperçu » pour voir ce que LENS envoie. Le couper ne coupe pas le direct.";
  }
}

function onPreviewFrame(url) {
  if (typeof url !== "string" || !url.startsWith("data:image/jpeg;base64,")) return;
  const img = document.getElementById("program-img");
  img.src = url;
  img.hidden = false;
  document.getElementById("program-empty").hidden = true;
  preview.last = Date.now();
}

function onOutputStatus(s) {
  setPreview(!!s.previewing);
  if (!!s.replaying !== !!out.replaying) setReplay(!!s.replaying);
  if (s.streaming !== out.streaming || s.recording !== out.recording) setLiveButtons(s.streaming, s.recording);
  const pill = document.getElementById("live-pill");
  pill.hidden = !(s.streaming || s.recording);
  const parts = [];
  if (s.streaming) parts.push(`${s.connected ? "LIVE" : "Connexion…"} ${formatUptime(s.uptime_s)}`);
  const targets = s.targets || [];
  if (s.streaming && targets.length > 1) {
    for (const t of targets) parts.push(`${t.label} ${t.connected ? "✓" : t.reconnects > 0 ? "reconnexion…" : "…"}`);
  }
  if (!!s.record_paused !== !!out.recordPaused) setRecordPaused(!!s.record_paused);
  if (s.recording) parts.push(`${s.record_paused ? "REC en pause" : "REC"} ${formatUptime(s.record_uptime_s)}`);
  pill.textContent = parts.join(" · ");
  const live = s.streaming || s.recording;
  const pct = (v, bad) => (v > 0 ? Math.max(0.15, Math.min(1, v / bad)) : 0);
  if (live) {
    sample("ENC", s.enc_pct, `${dbf.format(s.enc_pct)} %`, level(s.enc_pct, 15, 50), pct(s.enc_pct, 50));
    sample("DROP", s.drop_pct, `${dbf.format(s.drop_pct)} %`, level(s.drop_pct, 15, 50), pct(s.drop_pct, 50));
  } else {
    sample("ENC", null, "—", "muted", 0);
    sample("DROP", null, "—", "muted", 0);
  }
  if (s.streaming) {
    sample("NET", s.net_kbps, `${nf.format(Math.round(s.net_kbps))} kb/s`, "good", s.net_kbps / windowMax("NET", s.net_kbps));
    sample("CONG", s.cong_pct, `${dbf.format(s.cong_pct)} %`, level(s.cong_pct, 25, 60), s.cong_pct / 100);
  } else {
    sample("NET", null, "—", "muted", 0);
    sample("CONG", null, "—", "muted", 0);
  }
  const failing = targets.find((t) => !t.connected && t.error);
  if (s.error) {
    showBanner(s.error);
  } else if (failing) {
    out.targetBanner = true;
    showBanner(`${failing.label} : ${failing.error} (nouvelle tentative automatique)`);
  } else if (out.targetBanner) {
    out.targetBanner = false;
    showBanner("");
  }
}

// [APP-98]
function onSystemLoad(l) {
  sample("CPU", l.cpu_pct, `${dbf.format(l.cpu_pct)} %`, level(l.cpu_pct, 60, 85), l.cpu_pct / 100);
  sample("RAM", l.ram_mb, `${nf.format(l.ram_mb)} Mo`, level(l.ram_pct, 60, 85), l.ram_pct / 100);
  if (l.busy_pct === null || l.busy_pct === undefined) sample("GPU", null, "—", "muted", 0);
  else sample("GPU", l.busy_pct, `${l.busy_pct} %`, level(l.busy_pct, 60, 85), l.busy_pct / 100);
  const vram = l.vram_lens_mb ?? l.vram_used_mb;
  if (vram === null || vram === undefined) {
    sample("VRAM", null, "—", "muted", 0);
  } else {
    const ratio = l.vram_total_mb ? vram / l.vram_total_mb : vram / windowMax("VRAM", vram);
    const parts = [];
    if (l.vram_lens_mb !== null && l.vram_lens_mb !== undefined) parts.push(`LENS : ${nf.format(l.vram_lens_mb)} Mo`);
    if (l.vram_used_mb !== null && l.vram_used_mb !== undefined) parts.push(`carte : ${nf.format(l.vram_used_mb)} Mo`);
    if (l.vram_total_mb) parts.push(`sur ${nf.format(l.vram_total_mb)} Mo`);
    const lvl = l.vram_total_mb ? level(ratio * 100, 70, 90) : "good";
    sample("VRAM", vram, `${nf.format(vram)} Mo`, lvl, ratio, parts.join(" · "));
  }
  if (l.render_ms === null || l.render_ms === undefined) {
    sample("RENDU", null, "—", "muted", 0);
  } else {
    const ratio = l.render_ms / Math.max(1, l.budget_ms);
    const lvl = l.repeated > 0 ? "bad" : level(ratio * 100, 60, 85);
    const detail = `Budget d'une image : ${dbf.format(Math.round(l.budget_ms * 10) / 10)} ms${l.repeated > 0 ? ` · ${l.repeated} image(s) répétée(s) : le moteur n'a pas suivi` : ""}`;
    sample("RENDU", l.render_ms, `${dbf.format(Math.round(l.render_ms * 10) / 10)} ms`, lvl, ratio, detail);
  }
}

// [APP-89]
async function initOutput() {
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev) {
    ev.listen("lens://system", (msg) => onSystemLoad(msg.payload));
    // [APP-182]
    ev.listen("lens://input-listening", (msg) => { document.getElementById("input-badge").hidden = !msg.payload; });
    ev.listen("lens://output", (msg) => onOutputStatus(msg.payload));
    ev.listen("lens://preview", (msg) => onPreviewFrame(msg.payload));
    ev.listen("lens://output-changed", async () => renderOutput(await call("output_state")));
  }
  const run = async (command, args) => renderOutput(await call(command, args));
  document.getElementById("preview-toggle").addEventListener("click", async () => {
    const v = await call("output_preview", { on: !preview.active });
    if (v) setPreview(v.previewing);
    renderOutput(v);
  });
  document.getElementById("out-save").addEventListener("click", async () => {
    const v = await call("output_save", { settings: readOutputForm() });
    if (v) {
      renderOutput(v);
      document.getElementById("out-saved").textContent = "Réglages enregistrés.";
      setTimeout(() => { document.getElementById("out-saved").textContent = ""; }, 2500);
    }
  });
  document.getElementById("out-service").addEventListener("change", async () => {
    const v = await call("output_save", { settings: readOutputForm() });
    if (v) renderOutput(v);
  });
  document.getElementById("out-journals").addEventListener("click", () => call("output_open_journals"));
  document.getElementById("out-targets").addEventListener("change", async () => {
    const v = await call("output_save", { settings: readOutputForm() });
    renderOutput(v || await call("output_state"));
  });
  document.getElementById("out-key-save").addEventListener("click", async () => {
    const input = document.getElementById("out-key");
    const v = await call("output_set_key", { key: input.value });
    if (v) { input.value = ""; renderOutput(v); }
  });
  document.getElementById("out-key-clear").addEventListener("click", () => run("output_clear_key"));
  document.getElementById("out-detect").addEventListener("click", async () => {
    document.getElementById("out-ffmpeg-state").textContent = "Détection…";
    const saved = await call("output_save", { settings: readOutputForm() });
    if (saved) renderOutput(await call("output_detect"));
  });
  const streamBtn = document.getElementById("btn-stream");
  streamBtn.addEventListener("click", async () => {
    streamBtn.disabled = true;
    await run(out.streaming ? "output_stop_stream" : "output_start_stream");
    streamBtn.disabled = false;
  });
  const recBtn = document.getElementById("btn-rec");
  recBtn.addEventListener("click", async () => {
    recBtn.disabled = true;
    await run(out.recording ? "output_stop_record" : "output_start_record");
    recBtn.disabled = false;
  });
  const pauseBtn = document.getElementById("btn-rec-pause");
  pauseBtn.addEventListener("click", async () => {
    pauseBtn.disabled = true;
    const v = await call("output_pause_record", { paused: !out.recordPaused });
    pauseBtn.disabled = false;
    if (v) setRecordPaused(!!v.record_paused);
  });
  const replayBtn = document.getElementById("btn-replay");
  replayBtn.addEventListener("click", async () => {
    replayBtn.disabled = true;
    await run(out.replaying ? "output_stop_replay" : "output_start_replay");
    replayBtn.disabled = false;
  });
  const saveBtn = document.getElementById("btn-replay-save");
  saveBtn.addEventListener("click", async () => {
    saveBtn.disabled = true;
    const path = await call("output_save_replay");
    saveBtn.disabled = false;
    if (path && typeof toast === "function") toast(`Replay enregistré : ${path}`);
  });
  renderOutput(await call("output_state"));
}

// [APP-25]
async function main() {
  for (const tab of document.querySelectorAll(".tab")) {
    tab.addEventListener("click", () => switchView(tab.dataset.view));
  }
  document.getElementById("search").addEventListener("input", (e) => {
    ui.query = e.target.value;
    renderCatalogue();
  });
  document.getElementById("glass-switch").addEventListener("click", async () => {
    if (!ui.state) return;
    applyState(await call("set_glass", { enabled: !ui.state.glass }));
  });

  initAppearance();
  initAura();
  initHotkeys();
  initUpdates();
  call("set_utc_offset", { minutes: -new Date().getTimezoneOffset() });
  renderStudioDemo();
  initPlatforms();
  initTwitchTools();
  applyState(await call("get_state"));
  renderTwitch(await call("platforms_status"));
  await initAudio();
  await initOutput();
}

main();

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
  document.getElementById("readonly").hidden = !state.read_only;
  document.getElementById("footer-modules").textContent = `Modules ${state.loaded_count}/${state.total}`;
  document.getElementById("footer-version").textContent = `v${state.version}`;
  renderCatalogue();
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
}

// [APP-24]
function renderStudioDemo() {
  const scenes = [["Intro", "Stinger"], ["Jeu + Webcam", "Principal"], ["Talk-show BLAST", "Aura"], ["Pause", "BRB"], ["Outro", "Crédits"]];
  let current = 1;
  const list = document.getElementById("scenes");
  const draw = () => list.replaceChildren(...scenes.map(([name, tag], i) =>
    el("li", {}, [el("button", {
      type: "button",
      class: i === current ? "active" : "",
      onclick: () => { current = i; draw(); },
    }, [el("span", { text: name }), el("span", { class: "tag", text: tag })])])));
  draw();

  document.getElementById("sources").replaceChildren(
    ...[["Webcam", "Vidéo"], ["Jeu", "Capture"], ["Gamebar", "Module"], ["Input Display", "Module"], ["BLAST — Antenne", "Aura"]]
      .map(([name, kind]) => el("li", { class: "source" }, [el("span", { class: "dot" }), el("span", { class: "spacer", text: name }), el("span", { class: "tag", text: kind })])),
  );

  const tools = ["Stylo", "Surligneur", "Ligne", "Flèche", "Rectangle", "Texte", "Gomme"];
  const bar = document.getElementById("draw-tools");
  const buttons = tools.map((label, i) => el("button", {
    type: "button",
    class: i === 0 ? "active" : "",
    text: label,
    onclick: (e) => { for (const b of buttons) b.classList.remove("active"); e.currentTarget.classList.add("active"); },
  }));
  bar.append(...buttons);

  document.getElementById("mixer").replaceChildren(
    ...[["Micro", true], ["Bureau", false], ["Jeu", false], ["BLAST via Aura", false], ["Master B1", false]]
      .map(([name, real]) => el("div", { class: "strip" }, [
        el("strong", { text: name }),
        el("span", { class: real ? "kind real" : "kind virtual", text: real ? "Entrée réelle" : "Entrée virtuelle" }),
        el("input", { type: "range", min: "0", max: "100", value: "70", "aria-label": `Volume ${name}` }),
      ])),
  );

  document.getElementById("stats").replaceChildren(
    ...[["twitch", "Twitch"], ["youtube", "YouTube"], ["kick", "Kick"]].map(([key, label]) => el("div", { class: "stat", id: `stat-${key}` }, [
      el("div", { class: "label", text: label }),
      el("div", { class: "value mono", text: "—" }),
      el("div", { class: "sub", text: "" }),
    ])),
  );

  document.getElementById("metrics").replaceChildren(
    ...["CPU", "GPU", "RAM", "ENC", "DROP", "NET", "CONG"].map((id) =>
      el("div", { class: "metric mono" }, [el("b", { text: id }), el("span", { class: "muted", text: "—" })])),
  );

  let live = false;
  const stream = document.getElementById("btn-stream");
  stream.addEventListener("click", () => {
    live = !live;
    stream.textContent = live ? "Arrêter le stream" : "Commencer le stream";
    stream.className = live ? "btn danger" : "btn primary";
  });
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
    paused: "Compte enregistré · en pause (charge Chat, Statistiques ou Gamebar)",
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
    ev.listen("lens://platforms", (msg) => renderTwitch(msg.payload));
  }
  const run = async (command, args) => renderTwitch(await call(command, args));
  document.getElementById("tw-save").addEventListener("click", () =>
    run("twitch_set_client_id", { clientId: document.getElementById("tw-client").value }));
  document.getElementById("tw-login").addEventListener("click", () => run("twitch_login"));
  document.getElementById("tw-cancel").addEventListener("click", () => run("twitch_cancel"));
  document.getElementById("tw-logout").addEventListener("click", () => run("twitch_disconnect"));
  document.getElementById("tw-open").addEventListener("click", () => call("twitch_open_activation"));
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

  renderStudioDemo();
  initPlatforms();
  applyState(await call("get_state"));
  renderTwitch(await call("platforms_status"));
}

main();

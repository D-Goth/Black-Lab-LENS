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
        el("span", { text: `${m.category} · ${m.author}` }),
      ]),
      el("span", { class: m.loaded ? "badge on" : "badge", text: m.loaded ? "Chargé" : "Déchargé · 0 Mo" }),
    ]),
    el("p", { text: m.description }),
    el("div", { class: "card-foot" }, [
      el("span", { class: "mono muted", text: `v${m.version}` }),
      el("div", { class: "spacer" }),
      el("span", { class: "muted", text: m.loaded ? "Chargé" : "Déchargé" }),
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
    ...["Twitch", "YouTube", "Kick"].map((p) => el("div", { class: "stat" }, [
      el("div", { class: "label", text: p }),
      el("div", { class: "value mono", text: "—" }),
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
  applyState(await call("get_state"));
}

main();

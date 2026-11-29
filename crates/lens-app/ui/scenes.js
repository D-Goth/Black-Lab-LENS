"use strict";

const sc = { data: null, catalog: null, selected: null, clipboard: null, filterClip: null };

// [APP-135]
async function sceneOp(op) {
  const data = await call("scenes_apply", { op });
  if (data) renderScenes(data);
  return data;
}

function activeScene() {
  return sc.data && sc.data.scenes.find((s) => s.id === sc.data.active);
}

function sourceById(id) {
  return sc.data && sc.data.sources.find((s) => s.id === id);
}

function kindLabel(kind) {
  const found = sc.catalog && sc.catalog.source_types.find(([key]) => key === (kind.type === "module" ? kind.module : kind.type));
  return found ? found[1] : kind.type;
}

// [APP-136]
const menu = {
  node: null,
  close() {
    if (this.node) this.node.remove();
    this.node = null;
  },
  open(x, y, entries) {
    this.close();
    const root = buildMenu(entries);
    document.body.append(root);
    const r = root.getBoundingClientRect();
    root.style.left = `${Math.min(x, window.innerWidth - r.width - 8)}px`;
    root.style.top = `${Math.min(y, window.innerHeight - r.height - 8)}px`;
    this.node = root;
    const first = root.querySelector("button:not([disabled])");
    if (first) first.focus();
  },
};

function buildMenu(entries) {
  const root = el("div", { class: "ctx-menu", role: "menu" });
  for (const e of entries) {
    if (e === "-") {
      root.append(el("div", { class: "ctx-sep", role: "separator" }));
      continue;
    }
    const btn = el("button", { type: "button", role: "menuitem" }, [
      el("span", { class: "ctx-check", text: e.checked ? "✓" : "" }),
      el("span", { class: "ctx-label", text: e.label }),
      el("span", { class: "ctx-key", text: e.sub ? "›" : (e.key || "") }),
    ]);
    if (e.disabled) btn.disabled = true;
    if (e.sub && !e.disabled) {
      const wrap = el("div", { class: "ctx-parent" }, [btn]);
      const child = buildMenu(e.sub);
      child.classList.add("ctx-sub");
      wrap.append(child);
      btn.addEventListener("click", (ev) => { ev.stopPropagation(); wrap.classList.toggle("open"); });
      root.append(wrap);
    } else {
      btn.addEventListener("click", async () => { menu.close(); await e.run(); });
      root.append(btn);
    }
  }
  return root;
}

document.addEventListener("pointerdown", (e) => { if (menu.node && !menu.node.contains(e.target)) menu.close(); });
document.addEventListener("keydown", (e) => { if (e.key === "Escape") { menu.close(); closeDialog(); } });

// [APP-137]
function askName(title, value) {
  return new Promise((resolve) => {
    const input = el("input", { type: "text", maxlength: "64", "aria-label": title });
    input.value = value || "";
    const ok = el("button", { type: "submit", class: "btn primary", text: "Valider" });
    const cancel = el("button", { type: "button", class: "btn", text: "Annuler", onclick: () => { closeDialog(); resolve(null); } });
    const form = el("form", { class: "dialog-body" }, [input, el("div", { class: "inline end" }, [cancel, ok])]);
    form.addEventListener("submit", (e) => { e.preventDefault(); closeDialog(); resolve(input.value.trim() || null); });
    openDialog(title, form);
    input.focus();
    input.select();
  });
}

function openDialog(title, body) {
  closeDialog();
  const box = el("div", { class: "dialog", role: "dialog", "aria-modal": "true", "aria-label": title }, [
    el("div", { class: "dialog-head" }, [
      el("strong", { text: title }),
      el("button", { type: "button", class: "btn small", text: "Fermer", onclick: closeDialog }),
    ]),
    body,
  ]);
  const overlay = el("div", { class: "dialog-overlay", id: "dialog" }, [box]);
  overlay.addEventListener("pointerdown", (e) => { if (e.target === overlay) closeDialog(); });
  document.body.append(overlay);
}

function closeDialog() {
  const d = document.getElementById("dialog");
  if (d) d.remove();
}

// [APP-138]
function orderMenu(run) {
  return [
    { label: "Monter", run: () => run("up") },
    { label: "Descendre", run: () => run("down") },
    { label: "Tout en haut", run: () => run("top") },
    { label: "Tout en bas", run: () => run("bottom") },
  ];
}

async function addScene() {
  const name = await askName("Nouvelle scène", `Scène ${sc.data.scenes.length + 1}`);
  if (name) await sceneOp({ op: "add_scene", name });
}

async function renameScene(scene) {
  const name = await askName("Renommer la scène", scene.name);
  if (name) await sceneOp({ op: "rename_scene", scene: scene.id, name });
}

function sceneMenu(scene) {
  return [
    { label: "Ajouter une scène…", run: addScene },
    "-",
    { label: "Dupliquer", run: () => sceneOp({ op: "duplicate_scene", scene: scene.id }) },
    { label: "Renommer", key: "F2", run: () => renameScene(scene) },
    { label: "Supprimer", key: "Suppr", disabled: sc.data.scenes.length <= 1, run: () => sceneOp({ op: "remove_scene", scene: scene.id }) },
    "-",
    { label: "Ordonner", sub: orderMenu((order) => sceneOp({ op: "move_scene", scene: scene.id, order })) },
    "-",
    { label: "Filtres", disabled: true, run: () => {} },
  ];
}

// [APP-139]
async function addSource(kind, label) {
  const name = await askName(`Nouvelle source : ${label}`, label);
  if (!name) return;
  const scene = activeScene();
  const data = await sceneOp({ op: "add_source", scene: scene.id, kind, name });
  const created = data && activeScene().items[0];
  if (created) {
    sc.selected = created.id;
    renderScenes(sc.data);
    openProperties(created);
  }
}

function addSourceMenu() {
  const types = (sc.catalog ? sc.catalog.source_types : []).map(([key, label]) => ({ label, run: () => addSource(key, label) }));
  return [...types, "-", { label: "Source existante", disabled: !sc.data || !sc.data.sources.length, sub: existingSourcesMenu() }];
}

// [APP-145]
function existingSourcesMenu() {
  const scene = activeScene();
  const here = new Set(scene ? scene.items.map((i) => i.source) : []);
  return (sc.data ? sc.data.sources : [])
    .slice()
    .sort((a, b) => a.name.localeCompare(b.name, "fr"))
    .map((s) => ({
      label: `${s.name} — ${kindLabel(s.kind)}`,
      checked: here.has(s.id),
      run: () => sceneOp({ op: "paste_reference", scene: activeScene().id, source: s.id }),
    }));
}

function transformMenu(item) {
  const t = (action) => sceneOp({ op: "transform", scene: activeScene().id, item: item.id, action });
  return [
    { label: "Modifier la transformation…", run: () => openTransform(item) },
    { label: "Réinitialiser", run: () => t("reset") },
    "-",
    { label: "Rotation 90° horaire", run: () => t("rotate_right") },
    { label: "Rotation 90° antihoraire", run: () => t("rotate_left") },
    { label: "Rotation 180°", run: () => t("rotate180") },
    "-",
    { label: "Retourner horizontalement", run: () => t("flip_horizontal") },
    { label: "Retourner verticalement", run: () => t("flip_vertical") },
    "-",
    { label: "Ajuster à l'écran", run: () => t("fit_to_screen") },
    { label: "Étirer à l'écran", run: () => t("stretch_to_screen") },
    { label: "Centrer à l'écran", run: () => t("center_to_screen") },
  ];
}

function itemMenu(item) {
  const scene = activeScene();
  const source = sourceById(item.source);
  const op = (o) => sceneOp({ scene: scene.id, item: item.id, ...o });
  return [
    { label: "Ajouter une source", sub: addSourceMenu() },
    "-",
    { label: "Mode de fusion", sub: sc.catalog.blends.map(([v, label]) => ({ label, checked: item.blend === v, run: () => op({ op: "set_blend", blend: v }) })) },
    { label: "Filtre de mise à l'échelle", sub: sc.catalog.scale_filters.map(([v, label]) => ({ label, checked: item.scale_filter === v, run: () => op({ op: "set_scale_filter", filter: v }) })) },
    "-",
    { label: "Ordonner", sub: orderMenu((order) => op({ op: "move_item", order })) },
    { label: "Transformer", sub: transformMenu(item) },
    "-",
    { label: "Copier", key: "Ctrl+C", run: () => { sc.clipboard = source.id; } },
    { label: "Coller (référence)", key: "Ctrl+V", disabled: !sc.clipboard, run: pasteReference },
    { label: "Coller (dupliquer)", disabled: !sc.clipboard, run: pasteDuplicate },
    "-",
    { label: "Copier les filtres", disabled: !source.filters.length, run: () => { sc.filterClip = source.id; } },
    { label: "Coller les filtres", disabled: !sc.filterClip || sc.filterClip === source.id, run: () => sceneOp({ op: "paste_filters", from: sc.filterClip, to: source.id }) },
    "-",
    { label: item.visible ? "Masquer" : "Afficher", run: () => op({ op: "set_visible", visible: !item.visible }) },
    { label: item.locked ? "Déverrouiller" : "Verrouiller", run: () => op({ op: "set_locked", locked: !item.locked }) },
    { label: "Supprimer", key: "Suppr", disabled: item.locked, run: () => op({ op: "remove_item" }) },
    { label: "Renommer", key: "F2", run: () => renameSource(source) },
    "-",
    { label: "Filtres…", run: () => openFilters(source) },
    { label: "Propriétés…", run: () => openProperties(item) },
  ];
}

async function renameSource(source) {
  const name = await askName("Renommer la source", source.name);
  if (name) await sceneOp({ op: "rename_source", source: source.id, name });
}

function pasteReference() {
  if (sc.clipboard) return sceneOp({ op: "paste_reference", scene: activeScene().id, source: sc.clipboard });
}

function pasteDuplicate() {
  if (sc.clipboard) return sceneOp({ op: "paste_duplicate", scene: activeScene().id, source: sc.clipboard });
}

// [APP-140]
function field(label, input) {
  return el("label", { class: "field" }, [el("span", { text: label }), input]);
}

function input(type, value, extra = {}) {
  const node = el("input", { type, ...extra });
  if (type === "checkbox") node.checked = !!value; else node.value = value;
  return node;
}

// [APP-166]
function browse(inputNode, fileKind, kind) {
  const btn = el("button", { type: "button", class: "btn", text: "Parcourir…" });
  btn.addEventListener("click", async () => {
    const path = await call("pick_file", { kind: fileKind });
    if (path) {
      inputNode.value = path;
      kind.path = path;
    }
  });
  return el("div", { class: "inline" }, [inputNode, btn]);
}

function openProperties(item) {
  const source = sourceById(item.source);
  const kind = { ...source.kind };
  const fields = [];
  const bind = (key, node, parse) => {
    node.addEventListener("change", () => { kind[key] = parse(node); });
    return node;
  };
  const text = (n) => n.value;
  const int = (n) => Math.round(Number(n.value));
  switch (kind.type) {
    case "screen": fields.push(field("Écran (0 = principal)", bind("monitor", input("number", kind.monitor, { min: "0", max: "16" }), int))); break;
    case "window": fields.push(field("Titre de la fenêtre", bind("title", input("text", kind.title, { maxlength: "256" }), text))); break;
    case "webcam": fields.push(field("Périphérique", bind("device", input("text", kind.device, { maxlength: "256" }), text))); break;
    case "image": fields.push(field("Image (PNG, JPEG)", browse(bind("path", input("text", kind.path, { maxlength: "1024" }), text), "image", kind))); break;
    case "media":
      fields.push(field("Fichier vidéo ou son", browse(bind("path", input("text", kind.path, { maxlength: "1024" }), text), "media", kind)));
      fields.push(field("En boucle", bind("looped", input("checkbox", kind.looped), (n) => n.checked)));
      break;
    case "color":
      fields.push(field("Couleur", bind("color", input("color", kind.color), text)));
      fields.push(field("Largeur", bind("width", input("number", kind.width, { min: "1", max: "8192" }), int)));
      fields.push(field("Hauteur", bind("height", input("number", kind.height, { min: "1", max: "8192" }), int)));
      break;
    case "text": {
      const area = el("textarea", { rows: "3", maxlength: "2000" });
      area.value = kind.text;
      fields.push(field("Texte", bind("text", area, text)));
      fields.push(field("Taille", bind("size", input("number", kind.size, { min: "6", max: "512" }), int)));
      fields.push(field("Couleur", bind("color", input("color", kind.color), text)));
      break;
    }
    default: fields.push(el("p", { class: "muted", text: "Ce module se règle depuis le Catalogue." }));
  }
  const msg = el("span", { class: "muted small" });
  const save = el("button", { type: "button", class: "btn primary", text: "Enregistrer", onclick: async () => {
    const data = await call("scenes_apply", { op: { op: "set_source_kind", source: source.id, kind } });
    if (data) { renderScenes(data); closeDialog(); } else msg.textContent = "Valeur refusée.";
  } });
  openDialog(`Propriétés — ${source.name}`, el("div", { class: "dialog-body" }, [
    el("p", { class: "muted small", text: kindLabel(source.kind) }),
    ...fields,
    el("div", { class: "inline end" }, [msg, save]),
  ]));
}

// [APP-141]
function openTransform(item) {
  const t = { ...item.transform };
  const num = (key, label, step = "1") => {
    const n = input("number", Math.round(t[key] * 100) / 100, { step });
    n.addEventListener("change", () => { t[key] = Number(n.value); });
    return field(label, n);
  };
  const check = (key, label) => {
    const n = input("checkbox", t[key]);
    n.addEventListener("change", () => { t[key] = n.checked; });
    return field(label, n);
  };
  const msg = el("span", { class: "muted small" });
  const save = el("button", { type: "button", class: "btn primary", text: "Appliquer", onclick: async () => {
    const data = await call("scenes_apply", { op: { op: "set_transform", scene: activeScene().id, item: item.id, transform: t } });
    if (data) { renderScenes(data); closeDialog(); } else msg.textContent = "Valeurs refusées.";
  } });
  const src = sourceById(item.source);
  openDialog(`Transformation — ${src ? src.name : ""}`, el("div", { class: "dialog-body grid2" }, [
    num("x", "Position X"), num("y", "Position Y"),
    num("width", "Largeur"), num("height", "Hauteur"),
    num("rotation", "Rotation (°)", "0.1"), el("span"),
    check("flip_h", "Retourné horizontalement"), check("flip_v", "Retourné verticalement"),
    num("crop_left", "Rogner à gauche"), num("crop_right", "Rogner à droite"),
    num("crop_top", "Rogner en haut"), num("crop_bottom", "Rogner en bas"),
    el("div", { class: "inline end span2" }, [msg, save]),
  ]));
}

// [APP-142]
function openFilters(source) {
  const body = el("div", { class: "dialog-body filters" });
  const draw = () => {
    const current = sourceById(source.id);
    if (!current) { closeDialog(); return; }
    const add = el("select", { "aria-label": "Ajouter un filtre" }, [
      el("option", { value: "", text: "Ajouter un filtre…" }),
      ...sc.catalog.filters.map((f) => el("option", { value: f.kind, text: f.label })),
    ]);
    add.addEventListener("change", async () => {
      if (add.value) { await sceneOp({ op: "add_filter", source: source.id, kind: add.value }); draw(); }
    });
    const rows = current.filters.map((f) => {
      const def = sc.catalog.filters.find((d) => d.kind === f.kind);
      const enabled = input("checkbox", f.enabled, { "aria-label": "Activer" });
      enabled.addEventListener("change", async () => { await sceneOp({ op: "toggle_filter", source: source.id, filter: f.id, enabled: enabled.checked }); });
      const params = (def ? def.params : []).map((p) => {
        const value = (f.values.find(([k]) => k === p.key) || [p.key, p.default])[1];
        if (p.choices.length) {
          const select = el("select", { "aria-label": p.label }, p.choices.map((label, i) => el("option", { value: String(i), text: label })));
          select.value = String(Math.round(value));
          select.addEventListener("change", () => sceneOp({ op: "set_filter_value", source: source.id, filter: f.id, key: p.key, value: Number(select.value) }));
          return el("label", { class: "param" }, [el("span", { text: p.label }), select, el("span")]);
        }
        const range = input("range", value, { min: String(p.min), max: String(p.max), step: ["count", "seed", "block"].includes(p.key) ? "1" : String((p.max - p.min) / 200) });
        const out = el("span", { class: "mono small", text: String(Math.round(value * 100) / 100) });
        range.addEventListener("input", () => { out.textContent = String(Math.round(Number(range.value) * 100) / 100); });
        range.addEventListener("change", () => sceneOp({ op: "set_filter_value", source: source.id, filter: f.id, key: p.key, value: Number(range.value) }));
        return el("label", { class: "param" }, [el("span", { text: p.label }), range, out]);
      });
      const tools = el("div", { class: "inline" }, [
        el("button", { type: "button", class: "btn small", text: "↑", title: "Monter", onclick: async () => { await sceneOp({ op: "move_filter", source: source.id, filter: f.id, order: "up" }); draw(); } }),
        el("button", { type: "button", class: "btn small", text: "↓", title: "Descendre", onclick: async () => { await sceneOp({ op: "move_filter", source: source.id, filter: f.id, order: "down" }); draw(); } }),
        el("button", { type: "button", class: "btn small", text: "Supprimer", onclick: async () => { await sceneOp({ op: "remove_filter", source: source.id, filter: f.id }); draw(); } }),
      ]);
      return el("div", { class: "filter" }, [el("div", { class: "filter-head" }, [el("label", { class: "check" }, [enabled, ` ${f.name}`]), tools]), ...params]);
    });
    body.replaceChildren(add, ...(rows.length ? rows : [el("p", { class: "muted", text: "Aucun filtre pour l'instant." })]));
  };
  openDialog(`Filtres — ${source.name}`, body);
  draw();
}

// [APP-143]
function renderScenes(data) {
  sc.data = data;
  const list = document.getElementById("scenes");
  list.replaceChildren(...data.scenes.map((scene) => {
    const btn = el("button", { type: "button", class: scene.id === data.active ? "active" : "", "data-scene": String(scene.id) }, [
      el("span", { class: "name", text: scene.name }),
      el("span", { class: "tag", text: `${scene.items.length}` }),
    ]);
    btn.addEventListener("click", () => { if (scene.id !== data.active) sceneOp({ op: "set_active", scene: scene.id }); });
    btn.addEventListener("dblclick", () => renameScene(scene));
    btn.addEventListener("contextmenu", (e) => { e.preventDefault(); menu.open(e.clientX, e.clientY, sceneMenu(scene)); });
    btn.addEventListener("keydown", (e) => {
      if (e.key === "F2") { e.preventDefault(); renameScene(scene); }
      if (e.key === "Delete" && data.scenes.length > 1) { e.preventDefault(); sceneOp({ op: "remove_scene", scene: scene.id }); }
    });
    return el("li", {}, [btn]);
  }));

  const scene = activeScene();
  const sources = document.getElementById("sources");
  if (!scene || !scene.items.length) {
    sources.replaceChildren(el("li", { class: "empty muted small", text: "Clic droit ou « + » pour ajouter une source." }));
    return;
  }
  sources.replaceChildren(...scene.items.map((item) => {
    const source = sourceById(item.source);
    const eye = el("button", { type: "button", class: "icon", title: item.visible ? "Masquer" : "Afficher", text: item.visible ? "●" : "○" });
    eye.addEventListener("click", (e) => { e.stopPropagation(); sceneOp({ op: "set_visible", scene: scene.id, item: item.id, visible: !item.visible }); });
    const lock = el("button", { type: "button", class: "icon", title: item.locked ? "Déverrouiller" : "Verrouiller", text: item.locked ? "🔒" : "🔓" });
    lock.addEventListener("click", (e) => { e.stopPropagation(); sceneOp({ op: "set_locked", scene: scene.id, item: item.id, locked: !item.locked }); });
    const row = el("li", { class: `source${item.id === sc.selected ? " selected" : ""}${item.visible ? "" : " hidden-item"}`, tabindex: "0" }, [
      eye,
      el("span", { class: "spacer", text: source ? source.name : "?" }),
      el("span", { class: "tag", text: source ? kindLabel(source.kind) : "" }),
      lock,
    ]);
    row.addEventListener("click", () => { sc.selected = item.id; renderScenes(sc.data); });
    row.addEventListener("dblclick", () => openProperties(item));
    row.addEventListener("contextmenu", (e) => { e.preventDefault(); sc.selected = item.id; menu.open(e.clientX, e.clientY, itemMenu(item)); });
    row.addEventListener("keydown", (e) => {
      if (e.key === "F2" && source) { e.preventDefault(); renameSource(source); }
      if (e.key === "Delete" && !item.locked) { e.preventDefault(); sceneOp({ op: "remove_item", scene: scene.id, item: item.id }); }
      if (e.ctrlKey && e.key.toLowerCase() === "c" && source) { sc.clipboard = source.id; }
      if (e.ctrlKey && e.key.toLowerCase() === "v") { pasteReference(); }
    });
    return row;
  }));
}

// [APP-144]
async function initScenes() {
  sc.catalog = await call("scenes_catalog");
  const data = await call("scenes_state");
  if (!sc.catalog || !data) return;
  const scenesPanel = document.getElementById("scenes").closest(".panel");
  const sourcesPanel = document.getElementById("sources").closest(".panel");
  const plus = (title, run) => el("button", { type: "button", class: "btn small", title, text: "+", onclick: (e) => run(e) });
  scenesPanel.querySelector("h2").after(plus("Ajouter une scène", addScene));
  sourcesPanel.querySelector("h2").after(plus("Ajouter une source", (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    menu.open(r.left, r.bottom + 4, addSourceMenu());
  }));
  for (const panel of [scenesPanel, sourcesPanel]) panel.classList.add("with-plus");
  scenesPanel.addEventListener("contextmenu", (e) => {
    if (e.target.closest("button[data-scene]")) return;
    e.preventDefault();
    menu.open(e.clientX, e.clientY, [{ label: "Ajouter une scène…", run: addScene }]);
  });
  sourcesPanel.addEventListener("contextmenu", (e) => {
    if (e.target.closest("li.source")) return;
    e.preventDefault();
    menu.open(e.clientX, e.clientY, [
      { label: "Ajouter une source", sub: addSourceMenu() },
      { label: "Coller (référence)", disabled: !sc.clipboard, run: pasteReference },
      { label: "Coller (dupliquer)", disabled: !sc.clipboard, run: pasteDuplicate },
    ]);
  });
  renderScenes(data);
}

initScenes();

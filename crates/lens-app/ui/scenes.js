"use strict";

const sc = { data: null, catalog: null, selected: null, group: null, multi: new Set(), clipboard: null, filterClip: null };

// [APP-135]
async function sceneOp(op) {
  const data = await call("scenes_apply", { op });
  if (data) renderScenes(data);
  return data;
}

function activeScene() {
  if (!sc.data) return undefined;
  const id = sc.data.studio ? sc.data.preview : sc.data.active;
  return sc.data.scenes.find((s) => s.id === id);
}

function sourceById(id) {
  return sc.data && sc.data.sources.find((s) => s.id === id);
}

function kindLabel(kind) {
  if (kind.type === "scene") return "Scène";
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
    { label: "Filtres", run: () => openFilters(scene) },
    { label: "Capture d'écran", run: () => screenshot(scene.id) },
  ];
}

// [APP-205]
function toast(message) {
  const node = el("div", { class: "toast", role: "status", text: message });
  document.body.append(node);
  setTimeout(() => node.classList.add("gone"), 4000);
  setTimeout(() => node.remove(), 4600);
}

async function screenshot(scene) {
  const path = await call("scene_screenshot", { scene });
  if (path) toast(`Capture enregistrée : ${path}`);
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
  return [...types, { label: "Scène", sub: nestedSceneMenu() }, "-", { label: "Source existante", disabled: !sc.data || !sc.data.sources.length, sub: existingSourcesMenu() }];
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
    { label: "Groupe", sub: groupMenuFor(item) },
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
    { label: "Supprimer", key: "Suppr", disabled: itemLocked(scene, item), run: () => op({ op: "remove_item" }) },
    { label: "Renommer", key: "F2", run: () => renameSource(source) },
    "-",
    { label: "Filtres…", run: () => openFilters(source) },
    { label: "Propriétés…", run: () => openProperties(item) },
  ];
}

// [APP-199]
function groupOf(scene, item) {
  return item && item.group != null ? scene.groups.find((g) => g.id === item.group) || null : null;
}

function itemShown(scene, item) {
  const g = groupOf(scene, item);
  return item.visible && (!g || g.visible);
}

function itemLocked(scene, item) {
  const g = groupOf(scene, item);
  return item.locked || !!(g && g.locked);
}

function freeGroupName(scene) {
  for (let n = 1; ; n++) {
    const name = `Groupe ${n}`;
    if (!scene.groups.some((g) => g.name.toLowerCase() === name.toLowerCase())) return name;
  }
}

async function groupItems(ids) {
  const scene = activeScene();
  const name = await askName("Nouveau groupe", freeGroupName(scene));
  if (!name) return;
  const data = await sceneOp({ op: "group_items", scene: scene.id, items: [...ids], name });
  if (!data) return;
  sc.multi.clear();
  const s = activeScene();
  const g = s.groups.find((x) => x.name === name);
  if (g) { sc.group = g.id; sc.selected = null; renderScenes(sc.data); }
}

function groupMenuFor(item) {
  const scene = activeScene();
  const picked = new Set(sc.multi);
  picked.add(item.id);
  const entries = [
    { label: picked.size > 1 ? `Grouper la sélection (${picked.size})` : "Nouveau groupe avec cette source", run: () => groupItems(picked) },
  ];
  const others = scene.groups.filter((g) => g.id !== item.group);
  if (others.length) {
    entries.push({ label: "Mettre dans", sub: others.map((g) => ({ label: g.name, run: () => sceneOp({ op: "set_item_group", scene: scene.id, item: item.id, group: g.id }) })) });
  }
  entries.push({ label: "Sortir du groupe", disabled: item.group == null, run: () => sceneOp({ op: "set_item_group", scene: scene.id, item: item.id, group: null }) });
  return entries;
}

async function renameGroup(group) {
  const name = await askName("Renommer le groupe", group.name);
  if (name && name !== group.name) sceneOp({ op: "rename_group", scene: activeScene().id, group: group.id, name });
}

function groupMenu(group) {
  const scene = activeScene();
  const op = (o) => sceneOp({ scene: scene.id, group: group.id, ...o });
  return [
    { label: "Ajouter une source", sub: addSourceMenu() },
    "-",
    { label: "Ordonner", sub: orderMenu((order) => op({ op: "move_group", order })) },
    { label: group.collapsed ? "Déplier" : "Replier", run: () => op({ op: "set_group_collapsed", collapsed: !group.collapsed }) },
    "-",
    { label: group.visible ? "Masquer" : "Afficher", run: () => op({ op: "set_group_visible", visible: !group.visible }) },
    { label: group.locked ? "Déverrouiller" : "Verrouiller", run: () => op({ op: "set_group_locked", locked: !group.locked }) },
    { label: "Renommer", key: "F2", run: () => renameGroup(group) },
    { label: "Dégrouper", run: () => { sc.group = null; op({ op: "ungroup" }); } },
    { label: "Supprimer le groupe et son contenu", key: "Suppr", disabled: group.locked, run: () => { sc.group = null; op({ op: "remove_group" }); } },
  ];
}

function selectedGroup() {
  const scene = activeScene();
  return scene && sc.group != null ? scene.groups.find((g) => g.id === sc.group) || null : null;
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
    case "webcam": fields.push(field("Caméra", cameraPicker(kind))); break;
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
    case "module":
      if (kind.module === "input-display") {
        kind.input = inputStyleOf(kind);
        kind.style = "";
        fields.push(...inputDisplayFields(kind.input));
      } else if (kind.module === "chat-overlay") {
        kind.chat = styleOf(kind.chat, CHAT_DEFAULTS);
        fields.push(...chatFields(kind.chat));
      } else if (kind.module === "gamebar") {
        kind.gamebar = styleOf(kind.gamebar, GAMEBAR_DEFAULTS);
        fields.push(...gamebarFields(kind.gamebar));
      } else {
        fields.push(el("p", { class: "muted", text: "Ce module se règle depuis le Catalogue." }));
      }
      break;
    case "scene": {
      const nested = sc.data.scenes.find((x) => x.id === kind.scene);
      fields.push(el("p", { class: "muted", text: `Affiche la scène « ${nested ? nested.name : "?"} ». Pour la modifier, sélectionnez-la dans la liste des scènes.` }));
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

// [APP-188]
function cameraPicker(kind) {
  const select = el("select", { "aria-label": "Caméra" }, [el("option", { value: "", text: "Recherche des caméras…" })]);
  const manual = input("text", kind.device, { maxlength: "256", placeholder: "Nom exact du périphérique" });
  manual.hidden = true;
  manual.addEventListener("change", () => { kind.device = manual.value; });
  select.addEventListener("change", () => {
    manual.hidden = select.value !== "@manual";
    if (select.value !== "@manual") kind.device = select.value;
  });
  call("video_devices").then((list) => {
    const cams = list || [];
    const options = [el("option", { value: "", text: cams.length ? "Première caméra trouvée" : "Aucune caméra détectée" })];
    for (const c of cams) options.push(el("option", { value: c.id, text: c.label }));
    if (kind.device && !cams.some((c) => c.id === kind.device)) options.push(el("option", { value: kind.device, text: `${kind.device} (introuvable)` }));
    options.push(el("option", { value: "@manual", text: "Saisir à la main…" }));
    select.replaceChildren(...options);
    select.value = kind.device || "";
  });
  return el("div", { class: "field-stack" }, [select, manual]);
}

// [APP-184]
const INPUT_FORMATS = [["arpg", "A-RPG (moitié gauche)"], ["moba", "MOBA (compétences et raccourcis)"], ["mmo", "MMO (barre de raccourcis étendue)"], ["full", "Clavier entier"], ["mouse", "Souris seule"], ["pad", "Manette"]];
const PAD_STYLES = [["xbox", "Xbox"], ["playstation", "PlayStation"], ["switch", "Switch"]];
const MAX_GROUPS = 6;

function inputStyleOf(kind) {
  const base = JSON.parse(JSON.stringify(kind.input || {}));
  const legacy = kind.style || "";
  return {
    format: base.format || (legacy === "manette" ? "pad" : "arpg"),
    layout: base.layout || (legacy === "qwerty" ? "qwerty" : "azerty"),
    accent: base.accent || "#5b7cfa",
    key_color: base.key_color || "#1e1f26",
    text_color: base.text_color || "#eceef6",
    pad: base.pad || "xbox",
    hide_mouse: !!base.hide_mouse,
    groups: Array.isArray(base.groups) ? base.groups : [],
  };
}

function inputDisplayFields(st) {
  const select = (pairs, value, onchange) => {
    const node = el("select", {}, pairs.map(([v, t]) => el("option", { value: v, text: t })));
    node.value = value;
    node.addEventListener("change", () => onchange(node.value));
    return node;
  };
  const groupsBox = el("div", { class: "key-groups" });
  let choices = [];
  const layoutField = field("Disposition", select([["azerty", "AZERTY"], ["qwerty", "QWERTY"]], st.layout, async (v) => { st.layout = v; await refresh(); }));
  const mouse = input("checkbox", !st.hide_mouse);
  mouse.addEventListener("change", () => { st.hide_mouse = !mouse.checked; });
  const mouseField = field("Afficher la souris", mouse);
  const colorInput = (key) => {
    const node = input("color", st[key]);
    node.addEventListener("change", () => { st[key] = node.value; });
    return node;
  };
  const padField = field("Manette", select(PAD_STYLES, st.pad, async (v) => { st.pad = v; await refresh(); }));
  const colors = el("div", { class: "color-trio" }, [
    field("Fond", colorInput("key_color")),
    field("Texte", colorInput("text_color")),
    field("Appui", colorInput("accent")),
  ]);

  const drawGroups = () => {
    const rows = st.groups.map((g, gi) => {
      const color = input("color", g.color);
      color.addEventListener("change", () => { g.color = color.value; drawGroups(); });
      const chips = el("div", { class: "key-chips" }, choices.map((c) => {
        const on = g.keys.includes(c.id);
        const chip = el("button", { type: "button", class: on ? "chip on" : "chip", text: c.label, title: c.id });
        if (on) chip.style.background = g.color;
        chip.addEventListener("click", () => {
          if (g.keys.includes(c.id)) {
            g.keys = g.keys.filter((k) => k !== c.id);
          } else {
            st.groups.forEach((other) => { other.keys = other.keys.filter((k) => k !== c.id); });
            g.keys.push(c.id);
          }
          drawGroups();
        });
        return chip;
      }));
      const remove = el("button", { type: "button", class: "btn small", text: "Retirer", onclick: () => { st.groups.splice(gi, 1); drawGroups(); } });
      return el("div", { class: "key-group" }, [
        el("div", { class: "inline" }, [el("strong", { text: `Couleur ${gi + 1}` }), color, remove]),
        chips,
      ]);
    });
    const add = el("button", { type: "button", class: "btn small", text: "Ajouter une couleur", onclick: () => {
      st.groups.push({ color: "#3ccf6e", keys: [] });
      drawGroups();
    } });
    add.disabled = st.groups.length >= MAX_GROUPS;
    groupsBox.replaceChildren(...rows, add);
  };

  const refresh = async () => {
    const pad = st.format === "pad";
    const keyboard = !pad && st.format !== "mouse";
    layoutField.hidden = !keyboard;
    mouseField.hidden = !keyboard;
    padField.hidden = !pad;
    choices = (await call("input_keys", { format: st.format, layout: st.layout, pad: st.pad })) || [];
    drawGroups();
  };
  refresh();

  return [
    field("Format", select(INPUT_FORMATS, st.format, async (v) => { st.format = v; await refresh(); })),
    layoutField,
    padField,
    mouseField,
    colors,
    el("p", { class: "muted small", text: `Touches colorées : jusqu'à ${MAX_GROUPS} couleurs. Cliquez sur une touche pour l'ajouter à une couleur (une touche n'a qu'une couleur).` }),
    groupsBox,
    el("p", { class: "muted small", text: "Seul l'état appuyé / relâché est lu, uniquement quand cette source est visible dans la scène active. Rien n'est enregistré. Masquez-la avant de taper un mot de passe." }),
  ];
}

// [APP-284]
const CHAT_DEFAULTS = { layout: "bubbles", anchor: "bottom-left", brand: "#ff1654", bubble_color: "#121216", text_color: "#f4f4f5", panel: true, fade: true, fade_delay: 12, max_messages: 12, hide_bots: true, glow: true, reflet: "off", reflet_color: "", reflet_int: 70, reflet_speed: 6, timestamp: true, prevent_clipping: true };
const GAMEBAR_DEFAULTS = { model: "horizontal", brand: "#ff1654", bg: "#000000", opacity: 75, radius: 30, live_badge: true, clock: true, glow: false, glow_bus: "B1", glow_strength: 20, beat: 20, reflet: "off", reflet_color: "", reflet_int: 75, reflet_speed: 6 };
const REFLETS = [["off", "Aucun"], ["color", "Couleur"], ["rgb", "RGB animé"]];

function styleOf(current, defaults) {
  return { ...defaults, ...JSON.parse(JSON.stringify(current || {})) };
}

function styleControls(st) {
  const pick = (key, pairs, onchange) => {
    const node = el("select", {}, pairs.map(([v, t]) => el("option", { value: v, text: t })));
    node.value = st[key];
    node.addEventListener("change", () => { st[key] = node.value; if (onchange) onchange(); });
    return node;
  };
  const check = (key, label, onchange) => {
    const node = input("checkbox", st[key]);
    node.addEventListener("change", () => { st[key] = node.checked; if (onchange) onchange(); });
    return el("label", { class: "check" }, [node, ` ${label}`]);
  };
  const color = (key, fallbackKey) => {
    const node = input("color", st[key] || st[fallbackKey]);
    node.addEventListener("change", () => { st[key] = node.value; });
    return node;
  };
  const range = (key, min, max, step, show) => {
    const out = el("span", { class: "mono small", text: show(st[key]) });
    const node = input("range", st[key], { min: String(min), max: String(max), step: String(step) });
    node.addEventListener("input", () => { st[key] = Number(node.value); out.textContent = show(st[key]); });
    return el("div", { class: "inline" }, [node, out]);
  };
  return { pick, check, color, range };
}

function refletFields(st, c) {
  const colorField = field("Couleur du reflet", c.color("reflet_color", "brand"));
  const speedField = field("Vitesse du RGB", c.range("reflet_speed", 2, 12, 1, (v) => `${v} s`));
  const intField = field("Intensité du reflet", c.range("reflet_int", 10, 100, 5, (v) => `${v} %`));
  const sync = () => {
    colorField.hidden = st.reflet !== "color";
    speedField.hidden = st.reflet !== "rgb";
    intField.hidden = st.reflet === "off";
  };
  sync();
  return [field("Reflet sous les cadres", c.pick("reflet", REFLETS, sync)), colorField, intField, speedField];
}

function simulateButton(kindName, label) {
  const btn = el("button", { type: "button", class: "btn small", text: label });
  btn.addEventListener("click", () => call("overlay_simulate", { kind: kindName }));
  return btn;
}

function chatFields(st) {
  const c = styleControls(st);
  const delay = field("Disparaît après", c.range("fade_delay", 2, 120, 1, (v) => `${v} s`));
  const syncFade = () => { delay.hidden = !st.fade; };
  syncFade();
  return [
    el("div", { class: "grid2" }, [
      field("Style", c.pick("layout", [["bubbles", "Bulles"], ["list", "Liste"]])),
      field("Coin", c.pick("anchor", [["bottom-left", "En bas à gauche"], ["bottom-right", "En bas à droite"], ["top-left", "En haut à gauche"], ["top-right", "En haut à droite"]])),
    ]),
    el("div", { class: "color-trio" }, [
      field("Bordure", c.color("brand")),
      field("Bulle", c.color("bubble_color")),
      field("Texte", c.color("text_color")),
    ]),
    field("Messages affichés", c.range("max_messages", 1, 30, 1, (v) => `${v}`)),
    el("div", { class: "check-grid" }, [
      c.check("fade", "Disparition", syncFade),
      c.check("glow", "Glow à l'arrivée"),
      c.check("panel", "Cadre en verre"),
      c.check("timestamp", "Horodatage"),
      c.check("hide_bots", "Masquer les bots"),
      c.check("prevent_clipping", "Couper les mots trop longs"),
    ]),
    delay,
    ...refletFields(st, c),
    el("div", { class: "inline" }, [simulateButton("chat", "Simuler un message"), el("span", { class: "muted small", text: "Le message apparaît dans le programme, il n'est pas envoyé sur le chat." })]),
  ];
}

function gamebarFields(st) {
  const c = styleControls(st);
  const advanced = el("div", { class: "field-stack" }, [
    field("Bus suivi", c.pick("glow_bus", [["B1", "B1 (stream)"], ["B2", "B2 (enregistrement)"], ["A1", "A1 (casque)"], ["A2", "A2"]])),
    field("Intensité", c.range("glow_strength", 0, 40, 1, (v) => (v / 10).toFixed(1))),
    field("Réaction aux beats", c.range("beat", 0, 50, 1, (v) => (v / 10).toFixed(1))),
  ]);
  const syncGlow = () => { advanced.hidden = !st.glow; };
  syncGlow();
  return [
    field("Modèle", c.pick("model", [["horizontal", "Barre horizontale"], ["vertical", "Colonne verticale"]])),
    el("div", { class: "color-trio" }, [
      field("Bordure", c.color("brand")),
      field("Fond", c.color("bg")),
      field("Arrondi", c.range("radius", 0, 50, 1, (v) => `${v}`)),
    ]),
    field("Opacité du fond", c.range("opacity", 0, 100, 5, (v) => `${v} %`)),
    el("div", { class: "check-grid" }, [
      c.check("live_badge", "Badge LIVE"),
      c.check("clock", "Horloge et date"),
      c.check("glow", "Glow qui suit le son", syncGlow),
    ]),
    advanced,
    ...refletFields(st, c),
    el("div", { class: "inline" }, [simulateButton("event", "Simuler un événement")]),
  ];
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
    const current = sourceById(source.id) || sc.data.scenes.find((s) => s.id === source.id);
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
    const classes = [];
    if (data.studio) {
      if (scene.id === data.preview) classes.push("active");
      if (scene.id === data.active) classes.push("live");
    } else if (scene.id === data.active) {
      classes.push("active");
    }
    const btn = el("button", { type: "button", class: classes.join(" "), "data-scene": String(scene.id), title: data.studio && scene.id === data.active ? "À l'antenne" : "" }, [
      el("span", { class: "name", text: scene.name }),
      el("span", { class: "tag", text: `${scene.items.length}` }),
    ]);
    btn.addEventListener("click", () => {
      if (data.studio) {
        if (scene.id !== data.preview) sceneOp({ op: "set_preview", scene: scene.id });
      } else if (scene.id !== data.active) {
        sceneOp({ op: "set_active", scene: scene.id });
      }
    });
    btn.addEventListener("dblclick", () => renameScene(scene));
    btn.addEventListener("contextmenu", (e) => { e.preventDefault(); menu.open(e.clientX, e.clientY, sceneMenu(scene)); });
    btn.addEventListener("keydown", (e) => {
      if (e.key === "F2") { e.preventDefault(); renameScene(scene); }
      if (e.key === "Delete" && data.scenes.length > 1) { e.preventDefault(); sceneOp({ op: "remove_scene", scene: scene.id }); }
    });
    return el("li", {}, [btn]);
  }));

  syncStudio(data);
  const scene = activeScene();
  const sources = document.getElementById("sources");
  if (!scene || !scene.items.length) {
    sources.replaceChildren(el("li", { class: "empty muted small", text: "Clic droit ou « + » pour ajouter une source." }));
    drawStage();
    return;
  }
  // [APP-200]
  if (sc.group != null && !scene.groups.some((g) => g.id === sc.group)) sc.group = null;
  const rows = [];
  const seen = new Set();
  for (const item of scene.items) {
    const g = groupOf(scene, item);
    if (g && !seen.has(g.id)) {
      seen.add(g.id);
      rows.push(groupRow(scene, g));
    }
    if (g && g.collapsed) continue;
    rows.push(sourceRow(scene, item, g));
  }
  sources.replaceChildren(...rows);
  drawStage();
}

function toggleIcon(on, onTitle, offTitle, onText, offText, run) {
  const b = el("button", { type: "button", class: "icon", title: on ? onTitle : offTitle, text: on ? onText : offText });
  b.addEventListener("click", (e) => { e.stopPropagation(); run(); });
  return b;
}

function groupRow(scene, g) {
  const op = (o) => sceneOp({ scene: scene.id, group: g.id, ...o });
  const fold = toggleIcon(!g.collapsed, "Replier", "Déplier", "▾", "▸", () => op({ op: "set_group_collapsed", collapsed: !g.collapsed }));
  const eye = toggleIcon(g.visible, "Masquer le groupe", "Afficher le groupe", "●", "○", () => op({ op: "set_group_visible", visible: !g.visible }));
  const lock = toggleIcon(g.locked, "Déverrouiller le groupe", "Verrouiller le groupe", "🔒", "🔓", () => op({ op: "set_group_locked", locked: !g.locked }));
  const count = scene.items.filter((i) => i.group === g.id).length;
  const row = el("li", { class: `source group-row${sc.group === g.id ? " selected" : ""}${g.visible ? "" : " hidden-item"}`, tabindex: "0" }, [
    fold, eye,
    el("span", { class: "spacer", text: g.name }),
    el("span", { class: "tag", title: `Groupe de ${count} source(s)`, text: `Groupe · ${count}` }),
    lock,
  ]);
  row.addEventListener("click", () => { sc.group = g.id; sc.selected = null; sc.multi.clear(); renderScenes(sc.data); });
  row.addEventListener("dblclick", () => renameGroup(g));
  row.addEventListener("contextmenu", (e) => { e.preventDefault(); sc.group = g.id; sc.selected = null; renderScenes(sc.data); menu.open(e.clientX, e.clientY, groupMenu(g)); });
  row.addEventListener("keydown", (e) => {
    if (e.key === "F2") { e.preventDefault(); renameGroup(g); }
    if (e.key === "Delete" && !g.locked) { e.preventDefault(); sc.group = null; op({ op: "remove_group" }); }
  });
  return row;
}

function sourceRow(scene, item, g) {
  const source = sourceById(item.source);
  const eye = toggleIcon(item.visible, "Masquer", "Afficher", "●", "○", () => sceneOp({ op: "set_visible", scene: scene.id, item: item.id, visible: !item.visible }));
  const lock = toggleIcon(item.locked, "Déverrouiller", "Verrouiller", "🔒", "🔓", () => sceneOp({ op: "set_locked", scene: scene.id, item: item.id, locked: !item.locked }));
  const picked = item.id === sc.selected || sc.multi.has(item.id);
  const row = el("li", { class: `source${g ? " in-group" : ""}${picked ? " selected" : ""}${itemShown(scene, item) ? "" : " hidden-item"}`, tabindex: "0" }, [
    eye,
    el("span", { class: "spacer", text: source ? source.name : "?" }),
    el("span", { class: "tag", text: source ? kindLabel(source.kind) : "" }),
    lock,
  ]);
  row.addEventListener("click", (e) => {
    if (e.ctrlKey || e.metaKey) {
      if (sc.selected != null) sc.multi.add(sc.selected);
      if (sc.multi.has(item.id)) sc.multi.delete(item.id); else sc.multi.add(item.id);
      sc.selected = null;
    } else {
      sc.multi.clear();
      sc.selected = item.id;
    }
    sc.group = null;
    renderScenes(sc.data);
  });
  row.addEventListener("dblclick", () => openProperties(item));
  row.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    if (!sc.multi.has(item.id)) { sc.multi.clear(); sc.selected = item.id; }
    sc.group = null;
    renderScenes(sc.data);
    menu.open(e.clientX, e.clientY, itemMenu(item));
  });
  row.addEventListener("keydown", (e) => {
    if (e.key === "F2" && source) { e.preventDefault(); renameSource(source); }
    if (e.key === "Delete" && !itemLocked(scene, item)) { e.preventDefault(); sceneOp({ op: "remove_item", scene: scene.id, item: item.id }); }
    if (e.ctrlKey && e.key.toLowerCase() === "c" && source) { sc.clipboard = source.id; }
    if (e.ctrlKey && e.key.toLowerCase() === "v") { pasteReference(); }
    if (e.ctrlKey && e.key.toLowerCase() === "g") { e.preventDefault(); groupItems(sc.multi.size ? sc.multi : [item.id]); }
  });
  return row;
}

// [APP-173]
const CANVAS = { w: 1920, h: 1080 };
const stage = { node: null, drag: null, sending: false, dirty: false };
const HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

function stageScale() {
  const r = stage.node.getBoundingClientRect();
  return { r, k: r.width / CANVAS.w };
}

function toLogical(e) {
  const { r, k } = stageScale();
  return { x: (e.clientX - r.left) / k, y: (e.clientY - r.top) / k };
}

function itemAt(p) {
  const scene = activeScene();
  if (!scene) return null;
  return scene.items.find((i) => {
    const t = i.transform;
    return itemShown(scene, i) && p.x >= t.x && p.x <= t.x + t.width && p.y >= t.y && p.y <= t.y + t.height;
  }) || null;
}

function selectedItem() {
  const scene = activeScene();
  return scene ? scene.items.find((i) => i.id === sc.selected) || null : null;
}

// [APP-201]
function groupBounds(scene, g) {
  const ts = scene.items.filter((i) => i.group === g.id).map((i) => i.transform);
  if (!ts.length) return null;
  const l = Math.min(...ts.map((t) => t.x));
  const t = Math.min(...ts.map((t) => t.y));
  const r = Math.max(...ts.map((t) => t.x + t.width));
  const b = Math.max(...ts.map((t) => t.y + t.height));
  return { x: l, y: t, width: r - l, height: b - t };
}

function stageTarget() {
  const scene = activeScene();
  if (!scene) return null;
  const g = selectedGroup();
  if (g) {
    const t = groupBounds(scene, g);
    const members = scene.items.filter((i) => i.group === g.id);
    return t && { key: `g${g.id}`, group: g, t, shown: g.visible && members.some((i) => i.visible), locked: g.locked || members.some((i) => i.locked) };
  }
  const item = selectedItem();
  return item && { key: `i${item.id}`, item, t: item.transform, shown: itemShown(scene, item), locked: itemLocked(scene, item) };
}

function pickOnStage(item, e) {
  sc.multi.clear();
  if (item.group != null && !(e.ctrlKey || e.metaKey)) { sc.group = item.group; sc.selected = null; } else { sc.group = null; sc.selected = item.id; }
  renderScenes(sc.data);
  return stageTarget();
}

// [APP-174]
function snapAxis(start, size, limit, tol, lines) {
  const marks = [0, limit / 2, limit];
  let best = null;
  for (const [offset, kind] of [[0, "start"], [size / 2, "mid"], [size, "end"]]) {
    for (const m of marks) {
      const d = m - (start + offset);
      if (Math.abs(d) <= tol && (!best || Math.abs(d) < Math.abs(best.d))) best = { d, m, kind };
    }
  }
  if (!best) return start;
  lines.push(best.m);
  return start + best.d;
}

// [APP-175]
function dragTransform(d, p, e) {
  const t = { ...d.start };
  const dx = p.x - d.origin.x;
  const dy = p.y - d.origin.y;
  const tol = e.altKey ? 0 : 8 / d.k;
  const snapX = [];
  const snapY = [];
  if (d.mode === "move") {
    t.x = snapAxis(d.start.x + dx, t.width, CANVAS.w, tol, snapX);
    t.y = snapAxis(d.start.y + dy, t.height, CANVAS.h, tol, snapY);
    return { t, snapX, snapY };
  }
  let left = d.start.x;
  let top = d.start.y;
  let right = d.start.x + d.start.width;
  let bottom = d.start.y + d.start.height;
  const edge = (v, limit, lines) => {
    if (!tol) return v;
    for (const m of [0, limit / 2, limit]) if (Math.abs(v - m) <= tol) { lines.push(m); return m; }
    return v;
  };
  if (d.mode.includes("w")) left = edge(left + dx, CANVAS.w, snapX);
  if (d.mode.includes("e")) right = edge(right + dx, CANVAS.w, snapX);
  if (d.mode.includes("n")) top = edge(top + dy, CANVAS.h, snapY);
  if (d.mode.includes("s")) bottom = edge(bottom + dy, CANVAS.h, snapY);
  const min = 8;
  if (right - left < min) { if (d.mode.includes("w")) left = right - min; else right = left + min; }
  if (bottom - top < min) { if (d.mode.includes("n")) top = bottom - min; else bottom = top + min; }
  const corner = d.mode.length === 2;
  if (corner && !e.shiftKey && d.start.width > 0 && d.start.height > 0) {
    const ratio = d.start.width / d.start.height;
    const w = right - left;
    const h = bottom - top;
    if (w / h > ratio) {
      const nh = w / ratio;
      if (d.mode.includes("n")) top = bottom - nh; else bottom = top + nh;
    } else {
      const nw = h * ratio;
      if (d.mode.includes("w")) left = right - nw; else right = left + nw;
    }
  }
  t.x = left;
  t.y = top;
  t.width = right - left;
  t.height = bottom - top;
  return { t, snapX, snapY };
}

async function pushTransform(target, t) {
  if (stage.sending) { stage.dirty = true; return; }
  stage.sending = true;
  const r = { x: Math.round(t.x), y: Math.round(t.y), width: Math.max(1, Math.round(t.width)), height: Math.max(1, Math.round(t.height)) };
  const scene = activeScene().id;
  if (target.group) {
    await sceneOp({ op: "transform_group", scene, group: target.group.id, transform: r });
  } else {
    await sceneOp({ op: "set_transform", scene, item: target.item.id, transform: { ...t, ...r } });
  }
  stage.sending = false;
  if (stage.dirty) {
    stage.dirty = false;
    const current = stage.drag ? stage.drag.t : null;
    if (current) pushTransform(target, current);
  }
}

// [APP-176]
function drawStage() {
  if (!stage.node) return;
  const target = stageTarget();
  const nodes = [];
  if (target && target.shown) {
    const { k } = stageScale();
    const t = stage.drag && stage.drag.key === target.key ? stage.drag.t : target.t;
    const px = (v) => `${v * k}px`;
    const box = el("div", { class: `sel-box${target.locked ? " locked" : ""}${target.group ? " group" : ""}` });
    Object.assign(box.style, { left: px(t.x), top: px(t.y), width: px(t.width), height: px(t.height) });
    if (!target.locked) {
      for (const h of HANDLES) {
        const node = el("span", { class: `handle h-${h}`, "data-handle": h });
        node.style.left = h.includes("w") ? "0" : h.includes("e") ? "100%" : "50%";
        node.style.top = h.includes("n") ? "0" : h.includes("s") ? "100%" : "50%";
        box.append(node);
      }
    }
    nodes.push(box);
    const cx = t.x + t.width / 2;
    const cy = t.y + t.height / 2;
    const guide = (x1, y1, x2, y2, value) => {
      if (Math.round(value) <= 0) return;
      const g = el("div", { class: "guide" });
      Object.assign(g.style, { left: px(Math.min(x1, x2)), top: px(Math.min(y1, y2)), width: x1 === x2 ? "1px" : px(Math.abs(x2 - x1)), height: y1 === y2 ? "1px" : px(Math.abs(y2 - y1)) });
      const label = el("span", { class: "guide-label", text: `${Math.round(value)} px` });
      Object.assign(label.style, { left: px((x1 + x2) / 2), top: px((y1 + y2) / 2) });
      nodes.push(g, label);
    };
    guide(0, cy, t.x, cy, t.x);
    guide(t.x + t.width, cy, CANVAS.w, cy, CANVAS.w - t.x - t.width);
    guide(cx, 0, cx, t.y, t.y);
    guide(cx, t.y + t.height, cx, CANVAS.h, CANVAS.h - t.y - t.height);
    if (stage.drag) {
      for (const x of stage.drag.snapX || []) { const l = el("div", { class: "snap-line v" }); l.style.left = px(x); nodes.push(l); }
      for (const y of stage.drag.snapY || []) { const l = el("div", { class: "snap-line h" }); l.style.top = px(y); nodes.push(l); }
    }
  }
  stage.node.replaceChildren(...nodes);
}

// [APP-191]
const studio = { image: false };

function syncStudio(data) {
  const on = !!data.studio;
  document.getElementById("studio-col").hidden = !on;
  document.getElementById("program-cap").hidden = !on;
  document.getElementById("transition-go").hidden = !on;
  document.getElementById("screen-wrap").classList.toggle("studio", on);
  const toggle = document.getElementById("studio-toggle");
  toggle.classList.toggle("primary", on);
  toggle.setAttribute("aria-pressed", String(on));
  const kind = document.getElementById("transition-kind");
  const ms = document.getElementById("transition-ms");
  const t = data.transition || { kind: "fade", duration_ms: 300 };
  if (document.activeElement !== kind) kind.value = t.kind;
  if (document.activeElement !== ms) ms.value = String(t.duration_ms);
  ms.disabled = t.kind === "cut";
  const target = on ? document.getElementById("studio-screen") : document.getElementById("program-img").parentElement;
  if (stage.node && stage.node.parentElement !== target) target.append(stage.node);
  const same = data.preview === data.active;
  const empty = document.getElementById("studio-empty");
  empty.textContent = same ? "Même scène que le programme. Choisissez une autre scène dans la liste." : "Cliquez sur « Aperçu » pour voir la prochaine scène.";
  const img = document.getElementById("studio-img");
  if (same) { img.hidden = true; studio.image = false; }
  empty.hidden = !img.hidden;
}

function initStudio() {
  const ev = window.__TAURI__ && window.__TAURI__.event;
  if (ev) {
    ev.listen("lens://studio-preview", (msg) => {
      const img = document.getElementById("studio-img");
      const data = msg.payload;
      if (data && sc.data && sc.data.studio && sc.data.preview !== sc.data.active) {
        img.src = `data:image/jpeg;base64,${data}`;
        img.hidden = false;
      } else {
        img.hidden = true;
      }
      document.getElementById("studio-empty").hidden = !img.hidden;
    });
  }
  document.getElementById("studio-toggle").addEventListener("click", () => sceneOp({ op: "set_studio", on: !(sc.data && sc.data.studio) }));
  document.getElementById("transition-go").addEventListener("click", () => sceneOp({ op: "take_preview" }));
  const save = () => {
    const kind = document.getElementById("transition-kind").value;
    const ms = Math.max(0, Math.min(5000, Math.round(Number(document.getElementById("transition-ms").value) || 0)));
    sceneOp({ op: "set_transition", kind, duration_ms: ms });
  };
  document.getElementById("transition-kind").addEventListener("change", save);
  if (ev) ev.listen("lens://scenes-changed", (msg) => { if (msg.payload) renderScenes(msg.payload); });
  // [APP-198]
  document.getElementById("projector-menu").addEventListener("click", async (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    const monitors = (await call("projector_monitors")) || [];
    const views = [["program", "Programme"], ["preview", "Aperçu studio"], ["multiview", "Multiview"]];
    const open = (kind, monitor) => call("projector_open", { kind, monitor });
    menu.open(r.left, r.bottom + 4, views.map(([kind, label]) => ({
      label,
      sub: [
        { label: "Dans une fenêtre", run: () => open(kind, null) },
        "-",
        ...monitors.map((m) => ({ label: `Plein écran : ${m.label}`, run: () => open(kind, m.index) })),
      ],
    })));
  });
  document.getElementById("transition-ms").addEventListener("change", save);
}

function initStage() {
  const screen = document.getElementById("program-img").parentElement;
  stage.node = el("div", { class: "stage-edit", tabindex: "0", "aria-label": "Disposition de la scène" });
  screen.append(stage.node);
  new ResizeObserver(drawStage).observe(stage.node);

  stage.node.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    stage.node.focus();
    const p = toLogical(e);
    const handle = e.target.dataset ? e.target.dataset.handle : undefined;
    let target = stageTarget();
    if (!handle) {
      const t = target && target.t;
      const inside = t && target.shown && !(e.ctrlKey || e.metaKey) && p.x >= t.x && p.x <= t.x + t.width && p.y >= t.y && p.y <= t.y + t.height;
      if (!inside) {
        const item = itemAt(p);
        if (!item) { sc.selected = null; sc.group = null; sc.multi.clear(); renderScenes(sc.data); return; }
        target = pickOnStage(item, e);
      }
    }
    if (!target || target.locked) return;
    const start = { ...(target.item ? target.item.transform : Object.assign({}, target.t)) };
    stage.drag = { key: target.key, target, mode: handle || "move", origin: p, start, t: { ...start }, k: stageScale().k, moved: false };
    stage.node.setPointerCapture(e.pointerId);
  });

  stage.node.addEventListener("pointermove", (e) => {
    const d = stage.drag;
    if (!d) {
      const handle = e.target.dataset ? e.target.dataset.handle : undefined;
      stage.node.style.cursor = handle ? "" : itemAt(toLogical(e)) ? "move" : "default";
      return;
    }
    const r = dragTransform(d, toLogical(e), e);
    d.t = r.t;
    d.snapX = r.snapX;
    d.snapY = r.snapY;
    d.moved = true;
    drawStage();
    pushTransform(d.target, d.t);
  });

  const end = async () => {
    const d = stage.drag;
    if (!d) return;
    const t = d.t;
    stage.drag = null;
    if (d.moved) { stage.dirty = false; await waitIdle(); await pushTransform(d.target, t); }
    drawStage();
  };
  stage.node.addEventListener("pointerup", end);
  stage.node.addEventListener("pointercancel", end);

  stage.node.addEventListener("dblclick", (e) => {
    const item = itemAt(toLogical(e));
    if (item) openProperties(item);
  });
  stage.node.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    const item = itemAt(toLogical(e));
    if (item) {
      const target = pickOnStage(item, e);
      menu.open(e.clientX, e.clientY, target && target.group ? groupMenu(target.group) : itemMenu(item));
    } else {
      menu.open(e.clientX, e.clientY, [
        { label: "Ajouter une source", sub: addSourceMenu() },
        "-",
        { label: "Capture d'écran de la scène", run: () => screenshot(activeScene().id) },
        { label: "Capture d'écran du programme", run: () => screenshot(null) },
      ]);
    }
  });
  stage.node.addEventListener("keydown", (e) => {
    const target = stageTarget();
    if (!target || target.locked) return;
    const step = e.shiftKey ? 10 : 1;
    const move = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (move) {
      e.preventDefault();
      pushTransform(target, { ...target.t, x: target.t.x + move[0], y: target.t.y + move[1] });
    }
    if (e.key === "Delete") {
      e.preventDefault();
      if (target.group) { sc.group = null; sceneOp({ op: "remove_group", scene: activeScene().id, group: target.group.id }); }
      else sceneOp({ op: "remove_item", scene: activeScene().id, item: target.item.id });
    }
  });
}

function waitIdle() {
  return new Promise((resolve) => {
    const tick = () => (stage.sending ? setTimeout(tick, 15) : resolve());
    tick();
  });
}

// [APP-177]
function nestedSceneMenu() {
  const here = activeScene();
  const others = sc.data ? sc.data.scenes.filter((s) => here && s.id !== here.id) : [];
  if (!others.length) return [{ label: "Aucune autre scène", disabled: true, run: () => {} }];
  return others.map((s) => ({ label: s.name, run: () => sceneOp({ op: "add_scene_source", scene: here.id, nested: s.id }) }));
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
  initStage();
  initStudio();
  renderScenes(data);
}

initScenes();

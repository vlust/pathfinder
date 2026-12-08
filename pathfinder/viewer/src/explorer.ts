/* The library explorer: one library as `pf library serve` reads it, and one
 * of its types at a time, in the viewer's regions and with its components.
 *
 * The server writes its files beside this page and rewrites them when the
 * library changes: `library.json`, the catalogue of this one library (each
 * file, the types it defines and the record each describes itself with,
 * the datasheets it keeps and the footprints its types name);
 * `sources.json`, every file's text and names by label, as a build keeps a
 * sheet for the viewer's Source view; `footprint-<hash>.json`, a
 * footprint's layout and 3D scene; `solid-<hash>.json`, the scene of a
 * part's own STEP model; and `library-status.json`, whose
 * `version` says when the others changed. The page asks for the status
 * every second, so a part a session is writing appears as it is written.
 *
 * The catalogue at the left lists the types by file. The toolbar's views
 * show the type chosen, each by the viewer's own module where it has one:
 * its symbols; its layout, the faces of a cabinet or harness part to scale
 * or a board part's footprint (`PFBoard`); in 3D its footprint's model
 * on its pads or, for a part no footprint carries, its solid (`PFScene`);
 * and its file (`PFSource`), at its lines. A view the type has
 * nothing for is dimmed. The sidebar is the inspector's: identity, then
 * the type's pins, documentation, part fields and datasheet.
 *
 * Add asks for a part to be added, from what the reader pastes: a link, a
 * part number, notes. Repair asks for the part shown to be read again. Each
 * starts a session at once, a T3 Code thread where the server allows it or
 * a command the reader copies, with the `adding-parts` skill named in its
 * prompt; the server keeps each request with its thread (`/requests`). A
 * request is a comment to an agent, so it is written and listed in the
 * viewer's comment dialogs.
 *
 * State is a mark beside a type, the same everywhere: amber where its
 * source does not state a value, a red outline where a bought part has no
 * datasheet, red where its file does not read, a green outline where the
 * day its values were read is recorded. The bottom bar counts the types
 * with each, and a count pressed lists only those.
 */
// @ts-nocheck
import * as PFUI from "./ui.ts";
import * as PFBoard from "./board.ts";
import * as PFScene from "./scene.ts";
import * as PFSource from "./source.tsx";
const {$, el, svg, icon, paint, paintView, picture} = PFUI;
const VIEWS = [
  ["symbol", "Symbol"],
  ["layout", "Layout"],
  ["scene", "3D"],
  ["source", "Source"],
];
const TABS = [
  ["pins", "Pins"],
  ["documentation", "Documentation"],
  ["part", "Part"],
  ["datasheet", "Datasheet"],
];
const stored = (name, fallback) => {
  try {
    return localStorage.getItem(name) || fallback;
  } catch (_) {
    return fallback;
  }
};
const keep = (name, value) => {
  try {
    localStorage.setItem(name, value);
  } catch (_) {
    /* Storage is optional. */
  }
};
let library = null,
  sources = {},
  version = null;
let view = stored("pf-explorer-view", "symbol"),
  tab = stored("pf-explorer-tab", "pins");
// Which state the list is narrowed to, by a count pressed in the bottom bar.
let only = null;
// What the server says about requests: whether it takes them, the
// sessions it can start, and the requests made so far.
let asking = null,
  repairing = null;
let framing = null,
  ticket = 0;

// --- What a type is -------------------------------------------------------
const record = type => type.record || {};
const part = type => record(type).aspects?.part || {};
const made = type => [part(type).manufacturer, part(type).mpn].filter(Boolean).join(" ");
const sourced = type => record(type).type?.sourced || {};
const unread = type => Object.entries(sourced(type).unread || {});
// A type's one mark: what most needs a look, else that it was read.
function state(type) {
  if (unread(type).length) return "unread";
  if (part(type).mpn && !record(type).type?.datasheet) return "missing";
  if (sourced(type).read) return "read";
  return "";
}
const stateOf = (file, type) => (file.error ? "failed" : state(type));
const key = (file, type) => `${file.path}:${type.name}`;
const label = path => `${library.name}/${path}`;
const square = state => {
  const node = el("span", undefined, "mark");
  node.dataset.state = state;
  return node;
};
// The symbols a type is drawn with, by lens, and the faces it shows.
function symbolsOf(type) {
  const ty = record(type).type || {};
  return Object.entries(record(type).aspects?.presentation?.symbol || {})
    .map(([lens, use]) => ({lens, use, def: ty.symbols?.[use.name]}))
    .filter(one => one.def?.draw);
}
function facesOf(type) {
  const ty = record(type).type || {};
  return (record(type).aspects?.presentation?.representations || Object.keys(ty.representations || {}))
    .map(id => ({id, view: ty.representations?.[id]}))
    .filter(one => one.view?.draw);
}
// The footprint a type names in this library: the file beside the page
// with its layout and scene, and whether it carries a model.
const footprintOf = type => library.footprints?.[record(type).aspects?.footprint?.file] || null;
// The maker's model of a part no footprint carries one for, placed on
// what carries it.
const solidOf = (file, type) => library.solids?.[key(file, type)] || null;
function offered(found, name) {
  const footprint = footprintOf(found.type);
  return {
    symbol: () => symbolsOf(found.type).length > 0,
    layout: () => !!footprint || facesOf(found.type).length > 0,
    scene: () => !!footprint?.solid || !!solidOf(found.file, found.type),
    source: () => !!sources[label(found.file.path)],
  }[name]();
}

// --- The catalogue ----------------------------------------------------------
// Every word of the filter must be in a type's names, maker, part number,
// kind, file or doc, as `pf library find` searches.
function matches(file, type, words) {
  const text = [
    file.path,
    type.name,
    type.id,
    type.kind,
    type.doc,
    made(type),
    part(type).kind,
    record(type).type?.datasheet,
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
  return words.every(word => text.includes(word));
}
function list() {
  const words = $("filter").value.toLowerCase().split(/\s+/).filter(Boolean);
  const nav = $("list"),
    chosen = selected();
  nav.replaceChildren();
  let shown = 0,
    total = 0,
    current = null;
  for (const file of library.files) {
    const types = file.defines.filter(type => matches(file, type, words) && (!only || stateOf(file, type) === only));
    total += file.defines.length;
    if (!types.length && !(file.error && !words.length && (!only || only === "failed"))) continue;
    const head = el("div", undefined, "file");
    head.append(el("span", file.path));
    if (file.error) head.append(el("span", file.error, "error"));
    nav.append(head);
    for (const type of types) {
      shown++;
      const row = el("button", undefined, "type");
      row.type = "button";
      row.dataset.kind = type.kind;
      row.setAttribute("aria-current", String(key(file, type) === chosen));
      row.append(square(stateOf(file, type)), el("span", type.name, "name"), el("span", part(type).mpn || "", "mpn"));
      row.title = type.doc || "";
      row.addEventListener("click", () => {
        location.hash = encodeURIComponent(key(file, type));
      });
      nav.append(row);
      if (key(file, type) === chosen) current = row;
    }
  }
  $("count").textContent = words.length || only ? `${shown} / ${total}` : String(total);
  return current;
}
// The list, with the chosen type's row brought into view when it is not.
function reveal() {
  const row = list();
  if (row) row.scrollIntoView({block: "nearest"});
}
const selected = () => decodeURIComponent(location.hash.slice(1));
function find() {
  const chosen = selected();
  for (const file of library.files)
    for (const type of file.defines) if (key(file, type) === chosen) return {file, type};
  return null;
}

// --- The sidebar --------------------------------------------------------------
// Identity as the inspector's: five lines, each at its own place, never
// labelled: the name with its kind and controls, the part it is, the
// file and line it is defined at, its first sentence, its part's kind and
// package.
function identity(found) {
  const lines = found
    ? (() => {
        const {file, type} = found,
          doc = record(type).type?.doc || type.doc || "";
        return {
          name: type.name,
          type: made(type) || type.id || "",
          parent: `${label(file.path)}${type.line ? `:${type.line}` : ""}`,
          purpose: doc
            .split(/\n\s*\n/)[0]
            .replace(/\s*\n\s*/g, " ")
            .split(/(?<=\.)\s/)[0],
          attributes: [part(type).kind, part(type).package].filter(Boolean).join(" · "),
        };
      })()
    : {};
  $("identity").replaceChildren(
    ...["name", "type", "parent", "purpose", "attributes"].map(line => {
      const node = el(
        "div",
        line === "name" ? undefined : lines[line] || "",
        line === "name" ? "identity-name" : "identity-line",
      );
      node.dataset.line = line;
      if (lines[line]) node.title = lines[line];
      if (line === "name" && found)
        node.append(
          el("span", lines.name, "identity-title"),
          el("span", found.type.kind, "identity-kind"),
          actions(found),
        );
      if (line === "type" && found && stateOf(found.file, found.type))
        node.prepend(square(stateOf(found.file, found.type)));
      return node;
    }),
  );
}
function actions(found) {
  const row = el("span", undefined, "identity-actions"),
    {file, type} = found;
  if (asking)
    row.append(
      icon("comment", `Ask for ${type.name} to be read again from its source`, () =>
        compose({file: file.path, name: type.name}),
      ),
    );
  if (editor && type.line)
    row.append(
      icon("editor", `Open ${file.path}:${type.line} in ${editor.name}`, () =>
        fetch("editor", {
          method: "POST",
          headers: {"Content-Type": "application/json"},
          body: JSON.stringify({file: label(file.path), line: type.line}),
        }),
      ),
    );
  return row;
}
let editor = null;
function table(heads, rows) {
  const node = el("table", undefined, "pin-table"),
    head = el("thead"),
    line = el("tr");
  for (const name of heads) line.append(el("th", name));
  head.append(line);
  const body = el("tbody");
  body.append(...rows);
  node.append(head, body);
  return node;
}
function row(cells, className) {
  const node = el("tr", undefined, className);
  for (const cell of cells) {
    const td = el("td", undefined, cell?.prose ? "prose" : undefined);
    if (cell instanceof Node) td.append(cell);
    else td.textContent = cell?.text ?? cell ?? "";
    node.append(td);
  }
  return node;
}
const value = v =>
  v && typeof v === "object" && "value" in v
    ? `${v.value} ${v.unit || ""}`.trim()
    : Array.isArray(v)
      ? v.join(", ")
      : typeof v === "object"
        ? JSON.stringify(v)
        : String(v);
function block(title, ...content) {
  const node = el("div", undefined, "doc-block");
  if (title) node.append(el("h3", title));
  node.append(...content);
  return node;
}
const link = (text, href) => Object.assign(el("a", text), {href, target: "_blank", rel: "noopener noreferrer"});
// What each tab holds for a type, or null where it has nothing.
const panels = {
  // A row per port in the type's order: its marking with its domain's
  // mark, the parameter a sheet passes it by, and its doc.
  pins(type) {
    const ports = record(type).type?.ports || {};
    const order = record(type).type?.port_order || Object.keys(ports);
    const names = [...order, ...Object.keys(ports).filter(name => !order.includes(name))];
    if (!names.length) return null;
    return table(
      ["Marking", "Parameter", "Description"],
      names.map(name => {
        const port = ports[name] || {};
        const marking = el("span");
        marking.append(el("span", undefined, `domain ${port.domain || ""}`), name);
        return row([marking, port.parameter || name, {text: port.doc || "", prose: true}]);
      }),
    );
  },
  documentation(type) {
    const doc = record(type).type?.doc || type.doc;
    if (!doc) return null;
    return block(null, ...doc.split(/\n\s*\n/).map(paragraph => el("p", paragraph.replace(/\s*\n\s*/g, " "))));
  },
  part(type) {
    const entries = Object.entries(part(type)).filter(([name]) => !["doc", "datasheet"].includes(name));
    return entries.length
      ? table(
          ["Field", "Value"],
          entries.map(([name, v]) => row([name, value(v)])),
        )
      : null;
  },
  // Where the values were read: the link and the day, the converted
  // copies kept in the library, and each value the source does not state
  // with why.
  datasheet(type) {
    const ty = record(type).type || {},
      nodes = [];
    if (ty.datasheet) nodes.push(block(sourced(type).read || null, link(ty.datasheet, ty.datasheet)));
    const kept = library.datasheets?.[part(type).mpn];
    if (kept?.length) {
      const files = el("div", undefined, "kept");
      files.append(
        ...kept.map(name => link(name, `datasheets/${encodeURIComponent(part(type).mpn)}/${encodeURIComponent(name)}`)),
      );
      nodes.push(block(part(type).mpn, files));
    }
    if (unread(type).length)
      nodes.push(
        table(
          ["Not stated", "Why"],
          unread(type).map(([name, why]) => row([name, {text: why, prose: true}], "unread")),
        ),
      );
    if (!nodes.length) return null;
    const all = el("div");
    all.append(...nodes);
    return all;
  },
};
function sidebar(found) {
  identity(found);
  const bar = $("tab-bar"),
    panel = $("tab-panel");
  bar.replaceChildren();
  panel.replaceChildren();
  if (!found) return;
  const filled = TABS.map(([name, title]) => ({name, title, content: panels[name](found.type)})).filter(
    one => one.content,
  );
  if (!filled.length) return;
  const shown = filled.find(one => one.name === tab) || filled[0];
  for (const one of filled) {
    const choice = el("button", one.title, "tab");
    choice.type = "button";
    choice.setAttribute("role", "tab");
    choice.setAttribute("aria-selected", String(one === shown));
    if (one.name === "datasheet" && ["unread", "missing"].includes(state(found.type)))
      choice.append(square(state(found.type)));
    choice.addEventListener("click", () => {
      tab = one.name;
      keep("pf-explorer-tab", tab);
      sidebar(found);
    });
    bar.append(choice);
  }
  panel.append(shown.content);
}

// --- The views ------------------------------------------------------------
function toolbar(found) {
  const choices = $("view-choices");
  choices.replaceChildren(
    ...VIEWS.map(([name, title]) => {
      const choice = el("button", title, "view-tab");
      choice.type = "button";
      choice.setAttribute("aria-pressed", String(name === view));
      choice.disabled = !found || !offered(found, name);
      choice.addEventListener("click", () => {
        view = name;
        keep("pf-explorer-view", view);
        draw();
      });
      return choice;
    }),
  );
  $("zoom").classList.toggle("idle", view === "source");
}
// What the viewer's modules read of the shell: one scope, the type, with
// nothing selected or followed, the file it is defined in as its sheet,
// and its footprint's scene.
const sourceStates = new Map();
function context(found, scene, mine) {
  const scope = key(found.file, found.type),
    {type} = found;
  if (!sourceStates.has(scope)) {
    // The type's lines are picked, from its line to the next definition's.
    const text = sources[label(found.file.path)]?.text || "",
      lines = text.split("\n");
    const after = found.file.defines
      .map(other => other.line)
      .filter(line => line > type.line)
      .sort((a, b) => a - b)[0];
    let end = (after || lines.length + 1) - 1;
    while (end > type.line && !lines[end - 1]?.trim()) end--;
    sourceStates.set(scope, {
      file: null,
      lines: type.line ? {from: type.line, to: end, anchor: type.line} : null,
      back: [],
      top: 0,
      left: 0,
      reveal: true,
      composing: null,
    });
  }
  return {
    scope,
    view,
    sources,
    merged: {
      instances: new Map([[scope, {type: label(found.file.path)}]]),
      scenes: new Map(scene ? [[scope, scene]] : []),
      ports: new Map(),
      nodes: new Map(),
      netNode: new Map(),
    },
    current: {findings: []},
    selected: {kind: null, id: null},
    highlight: {nets: new Set(), ports: new Set(), connections: new Set()},
    reportState: () => sourceStates.get(scope),
    redraw: draw,
    setLayout: size => framing.show(`layout|${scope}`, [0, 0, size.width, size.height]),
    finish: () => {
      $("components").dataset.render = String(mine);
    },
    pick() {},
    clearSelection() {},
    followNet() {},
    netLabel: id => id,
  };
}
const footprints = new Map();
function loadFootprint(footprint) {
  if (!footprints.has(footprint.file))
    footprints.set(
      footprint.file,
      fetch(footprint.file, {cache: "no-store"}).then(answer => answer.json()),
    );
  return footprints.get(footprint.file);
}
function note(title, text) {
  $("view-note").replaceChildren(el("h2", title), el("p", text));
  $("view-note").hidden = false;
}
async function draw() {
  const mine = ++ticket,
    found = library && find();
  toolbar(found);
  for (const id of ["view-controls", "view-note", "view-notes", "view-tip"]) $(id).hidden = true;
  $("canvas").replaceChildren();
  $("canvas").removeAttribute("viewBox");
  if (!found) {
    $("components").hidden = false;
    $("report").hidden = $("scene").hidden = true;
    framing.clear();
    return;
  }
  if (!offered(found, view)) view = VIEWS.map(([name]) => name).find(name => offered(found, name)) || view;
  toolbar(found);
  $("components").hidden = view === "source" || view === "scene";
  $("report").hidden = view !== "source";
  $("scene").hidden = view !== "scene";
  if (!offered(found, view)) {
    framing.clear();
    return;
  }
  if (view === "symbol") return drawSymbols(found);
  if (view === "source") return PFSource.render(context(found, null, mine), mine);
  let footprint = footprintOf(found.type);
  if (view === "layout" && !footprint) return drawFaces(found);
  // In 3D, the footprint's model on its pads, else the part's solid.
  if (view === "scene" && !footprint?.solid) footprint = solidOf(found.file, found.type);
  if (footprint.error) {
    framing.clear();
    return note(found.type.name, footprint.error);
  }
  const read = await loadFootprint(footprint).catch(error => ({error: String(error)}));
  if (mine !== ticket) return;
  if (read.error) {
    framing.clear();
    return note(footprint.file, read.error);
  }
  if (view === "layout") {
    // The board drawing leaves paper around a board for its caption; a
    // part alone is framed by what is drawn of it.
    PFBoard.render(context(found, null, mine), mine, {board: read.layout});
    const box = $("canvas").getBBox(),
      pad = Math.max(box.width, box.height) * 0.08;
    return framing.show(`layout|${key(found.file, found.type)}`, [
      box.x - pad,
      box.y - pad,
      box.width + 2 * pad,
      box.height + 2 * pad,
    ]);
  }
  return PFScene.render(context(found, read.scene, mine), mine);
}
// Drawings side by side on one sheet, each over its caption, framed whole.
function sheet(scope, items, gap, caption) {
  const canvas = $("canvas");
  let x = 0,
    tallest = 0;
  for (const item of items) {
    const g = svg("g", {transform: `translate(${x} 0)`});
    item.draw(g);
    g.append(
      svg("text", {x: 0, y: item.height + caption * 2.2, class: "figure-caption", "font-size": caption}, item.caption),
    );
    canvas.append(g);
    x += item.width + gap;
    tallest = Math.max(tallest, item.height);
  }
  const pad = gap / 2;
  framing.show(scope, [-pad, -pad, x - gap + 2 * pad, tallest + caption * 3 + 2 * pad]);
}
// Each symbol the type is drawn with, its anchors marked and named by the
// marking each takes where the symbol does not write it.
function drawSymbols(found) {
  const items = symbolsOf(found.type).map(({lens, use, def}) => ({
    width: def.width || 100,
    height: def.height || 100,
    caption: lens === "default" ? use.name : `${lens} · ${use.name}`,
    draw(g) {
      paint(def, g);
      const written = new Set((def.text || []).map(word => word.text));
      for (const [anchor, [x, y]] of Object.entries(def.anchors || {})) {
        const marking = use.anchors?.[anchor] ?? anchor;
        g.append(svg("circle", {cx: x, cy: y, r: 1.6, class: "anchor"}));
        if (written.has(marking)) continue;
        const left = x <= (def.width || 0) / 2;
        g.append(
          svg(
            "text",
            {
              x: x + (left ? -4 : 4),
              y: y - 3,
              class: "anchor-label",
              "font-size": 8,
              "text-anchor": left ? "end" : "start",
            },
            marking,
          ),
        );
      }
    },
  }));
  sheet(`symbol|${key(found.file, found.type)}`, items, 60, 7);
}
// Each face of a cabinet or harness part, in millimetres, to one scale.
function drawFaces(found) {
  const faces = facesOf(found.type);
  const size = Math.max(...faces.map(({view}) => Math.max(view.width, view.height)));
  const items = faces.map(({id, view}) => ({
    width: view.width,
    height: view.height,
    caption: `${view.label || id}  ${view.width} × ${view.height} mm`,
    draw(g) {
      paintView(view, g);
    },
  }));
  sheet(`layout|${key(found.file, found.type)}`, items, size * 0.25, size * 0.04);
}

// --- Asking for a part -------------------------------------------------------
async function requests() {
  const answer = await fetch("requests", {cache: "no-store"}).catch(() => null);
  asking = answer?.ok ? await answer.json() : null;
  $("add")?.toggleAttribute("hidden", !asking);
  const open = $("requests-open");
  open.hidden = !asking;
  if (asking) {
    const n = asking.requests.length;
    open.replaceChildren(picture("comment", "status-mark"), String(n));
    open.dataset.count = String(n);
    open.title = `${n} ${n === 1 ? "request" : "requests"} for a part to be added or read again`;
    if ($("comments").open) drawRequests();
  }
}
// The composer: what is asked for, and the two ways to start a session.
function compose(repair = null) {
  repairing = repair;
  $("composer-on").textContent = repair ? `Repair ${repair.name}` : `Add to ${library.name}`;
  $("composer-start").hidden = !asking?.sessions?.t3;
  $("composer-start").title =
    asking?.sessions?.t3 === "worktree"
      ? "A new thread, in a new worktree of the library (Ctrl+Enter)"
      : "A new thread, in the library's folder (Ctrl+Enter)";
  $("composer-copy").title = `A command that starts ${asking?.sessions?.agent || "an agent"} on this request`;
  $("composer-status").textContent = "";
  if (!$("comment-composer").open) $("comment-composer").showModal();
  $("composer-text").focus();
}
async function start(via) {
  const text = $("composer-text").value;
  const answer = await fetch("requests", {
    method: "POST",
    headers: {"Content-Type": "application/json"},
    body: JSON.stringify({text, repair: repairing, via}),
  });
  const said = await answer.json();
  if (!answer.ok) {
    $("composer-status").textContent = said.error;
    return;
  }
  if (said.command) await navigator.clipboard?.writeText(said.command).catch(() => {});
  $("composer-text").value = "";
  repairing = null;
  $("comment-composer").close();
  await requests();
  $("comments").show();
  drawRequests();
}
// Every request so far, newest first: what it asks, how its session was
// started, its thread, and its text.
function drawRequests() {
  $("comments-list").replaceChildren(
    ...[...asking.requests].reverse().map(request => {
      const item = el("li", undefined, "comment"),
        session = request.session;
      item.dataset.state = "sent";
      item.append(
        el("span", undefined, "status-mark"),
        el("span", request.repair ? `Repair ${request.repair.name}` : `Add to ${library.name}`, "comment-on"),
        el("span", session?.via === "t3" ? "T3" : "Command", "comment-state"),
        el("p", request.text, "comment-text"),
      );
      const actions = el("div", undefined, "comment-actions");
      actions.append(
        session?.link ? link(session.thread, session.link) : el("span", session?.thread || "", "comment-thread"),
      );
      actions.lastChild.classList.add("comment-thread");
      actions.append(
        PFUI.button(
          "Remove",
          async () => {
            await fetch(`requests/${request.id}`, {method: "DELETE"});
            await requests();
          },
          "comment-action",
        ),
      );
      item.append(actions);
      return item;
    }),
  );
  if (!asking.requests.length) $("comments-list").append(el("li", "No requests yet", "comment-empty"));
}

// --- The bottom bar -----------------------------------------------------------
// Beside each mark, how many types carry it; pressed, the list shows
// only those.
function counts() {
  const tally = {read: 0, unread: 0, missing: 0, failed: 0};
  for (const file of library.files) {
    if (file.error) {
      tally.failed++;
      continue;
    }
    for (const type of file.defines) if (state(type)) tally[state(type)]++;
  }
  const words = {
    read: "with the day their source was read",
    unread: "with values their source does not state",
    missing: "bought parts with no datasheet",
    failed: "files that do not read",
  };
  $("state-counts").replaceChildren(
    ...Object.entries(tally).map(([name, n]) => {
      const count = el("button", undefined, "count");
      count.type = "button";
      count.dataset.count = String(n);
      count.setAttribute("aria-pressed", String(only === name));
      count.title = `${n} ${name === "failed" ? "" : "types "}${words[name]}`;
      count.append(square(name), String(n));
      count.addEventListener("click", () => {
        only = only === name ? null : name;
        counts();
        reveal();
      });
      return count;
    }),
  );
}
function freshness(status) {
  const [state, said, mark] = !status
    ? ["unavailable", "Not watching", "unavailable"]
    : status.state === "failed"
      ? ["failed", "Does not read", "fail"]
      : ["ready", "Up to date", "ready"];
  const node = $("freshness");
  node.dataset.state = state;
  node.replaceChildren(picture(mark, "status-mark"), said);
  node.title = !status
    ? "The explorer's server is not answering: this is the library as it was last read"
    : status.state === "failed"
      ? status.error
      : "Watching the library: a type changes here as its file is saved";
}

// --- Live -----------------------------------------------------------------
async function load() {
  const [read, text] = await Promise.all(
    ["library.json", "sources.json"].map(name =>
      fetch(name, {cache: "no-store"}).then(answer => (answer.ok ? answer.json() : null)),
    ),
  );
  if (!read) return;
  library = read;
  sources = text || {};
  footprints.clear();
  sourceStates.clear();
  document.title = library.name;
  $("library").textContent = library.name;
  counts();
  reveal();
  show();
}
function show() {
  sidebar(library && find());
  draw();
}
async function poll() {
  try {
    const status = await (await fetch("library-status.json", {cache: "no-store"})).json();
    freshness(status);
    if (status.version !== version) {
      version = status.version;
      await load();
    }
  } catch (_) {
    freshness(null);
  } finally {
    setTimeout(poll, 1000);
  }
}
function begin() {
  framing = PFUI.framed($("components"));
  $("filter").addEventListener("input", list);
  addEventListener("hashchange", () => {
    reveal();
    show();
  });
  $("theme").addEventListener("click", () => {
    const light = document.documentElement.dataset.theme !== "light";
    document.documentElement.dataset.theme = light ? "light" : "dark";
    keep("pf-theme", light ? "light" : "dark");
    if (view !== "scene") draw();
  });
  $("zoom-in").addEventListener("click", () => (view === "scene" ? PFScene.zoomBy(1 / 1.25) : framing.zoom(1 / 1.25)));
  $("zoom-out").addEventListener("click", () => (view === "scene" ? PFScene.zoomBy(1.25) : framing.zoom(1.25)));
  $("fit").addEventListener("click", () => (view === "scene" ? PFScene.fit() : framing.fit()));
  PFUI.sizeBy($("sidebar-edge"), {
    key: "pf-sidebar-width",
    property: "--sidebar-width",
    axis: "x",
    sign: -1,
    size: () => $("inspector").getBoundingClientRect().width,
    limits: () => [280, window.innerWidth - 640],
  });
  PFUI.sizeBy($("catalogue-edge"), {
    key: "pf-catalogue-width",
    property: "--catalogue-width",
    axis: "x",
    sign: 1,
    size: () => $("catalogue-edge").parentElement.getBoundingClientRect().width,
    limits: () => [200, window.innerWidth - 700],
  });
  // Add is the catalogue's: a part is added to the library it lists.
  $("count").after(
    Object.assign(
      icon("plus", "Ask for a part to be added", () => compose()),
      {id: "add", hidden: true},
    ),
  );
  $("composer-start").addEventListener("click", () => start("t3"));
  $("composer-copy").addEventListener("click", () => start("command"));
  $("composer-cancel").addEventListener("click", () => {
    $("comment-composer").close();
    repairing = null;
  });
  $("composer-text").addEventListener("keydown", event => {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      start(asking?.sessions?.t3 ? "t3" : "command");
    }
  });
  $("requests-open").addEventListener("click", () => {
    if ($("comments").open) $("comments").close();
    else {
      $("comments").show();
      drawRequests();
    }
  });
  $("comments-close").addEventListener("click", () => $("comments").close());
  requests().then(() => {
    if (library) sidebar(find());
  });
  fetch("editor", {cache: "no-store"})
    .then(answer => (answer.ok ? answer.json() : null))
    .then(said => {
      editor = said;
      if (library) sidebar(find());
    })
    .catch(() => {});
  PFSource.start({
    get view() {
      return view;
    },
    redraw: draw,
  });
  poll();
}

begin();

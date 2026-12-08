/* The viewer shell: what is selected, what is being viewed, and the panels.
 *
 * The state lives here, and the drawings and the inspector read it through one
 * context object. That is what lets the schematic and the loom be two drawings
 * of one design: switching between them changes which renderer runs, never
 * which hardware is selected or which node is being followed.
 */
// @ts-nocheck
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import * as PFInspector from "./inspector.ts";
import * as PFSchematic from "./schematic.ts";
import * as PFLayout from "./layout.ts";
import * as PFScene from "./scene.ts";
import * as PFBom from "./bom.ts";
import * as PFSource from "./source.ts";
import * as PFComments from "./comments.ts";
import * as PFValidation from "./validation.ts";
import * as PFPrint from "./print.ts";
const {$, el, button, localName, domainLabel, STATES} = PFUI;
PFInspector.start();
// Nothing selected: the sidebar shows the sheet that is open.
const NOTHING = {kind: "none"};
// The theme is one button, as in the test tooling: it switches to the
// other theme, and says which it switches to.
function renderTheme() {
  const other = document.documentElement.dataset.theme === "light" ? "dark" : "light";
  $("theme").setAttribute("aria-label", `Switch to ${other} theme`);
  $("theme").title = `Switch to ${other} theme`;
}
$("theme").addEventListener("click", () => {
  const next = document.documentElement.dataset.theme === "light" ? "dark" : "light";
  document.documentElement.dataset.theme = next;
  try {
    localStorage.setItem("pf-theme", next);
  } catch (_) {
    /* Storage is optional. */
  }
  renderTheme();
});
renderTheme();
let design = JSON.parse($("design").textContent);
const previous = JSON.parse($("previous").textContent);
// The sheets the design was written in, by module type, for Source.
let sources = JSON.parse($("sources").textContent) || {};
let current, old, merged, changes, affected;
let scope = design.root,
  selected = NOTHING;
let drawingSnapshot = null;
const drawingIndex = () => (drawingSnapshot === "previous" && old ? old : merged);
const expanded = new Set([design.root]);
// The view is the question being asked. Schematic answers it in one domain
// at a time; Layout draws both, because there they share the space; 3D is
// the assembly in space, where the build made it a scene; Source is the
// sheet it was all written in.
const VIEWS = {
  schematic: "Schematic",
  layout: "Layout",
  scene: "3D",
  bom: "BOM",
  source: "Source",
  validation: "Validation",
};
const reportProviders = {bom: PFBom, source: PFSource, validation: PFValidation};
const isReportView = (name = view) => Object.hasOwn(reportProviders, name);
let freshness = {state: location.protocol === "file:" ? "offline" : "checking"};
let view = "schematic",
  lastDrawing = "schematic",
  domain = "electrical";
// One viewport per drawing of one scope in one domain set. A table's scroll
// and a sheet's pan answer to different gestures, so they never share a slot.
const viewports = new Map();
const reports = new Map();
function reportState(path = scope, name = view) {
  const key = JSON.stringify([path, name]);
  if (!reports.has(key))
    reports.set(
      key,
      name === "validation"
        ? {sort: "outcome", outcome: "all", descending: false, expanded: null, retained: null, top: 0, left: 0}
        : name === "source"
          ? {top: 0, left: 0, lines: null, reveal: false, file: null, back: [], composing: null}
          : {sort: "part", descending: false, collapsed: new Set(), top: 0, left: 0},
    );
  return reports.get(key);
}
function selectFinding(row) {
  const state = reportState(scope, "validation");
  if (state.expanded === row.id) {
    state.expanded = null;
    state.retained = null;
  } else {
    state.expanded = row.id;
    state.retained = {finding: row.current || row.previous, index: row.current ? current : old};
  }
  renderCanvas();
}
function updateReport(next) {
  rememberViewport();
  Object.assign(reportState(), next);
  renderCanvas();
}
// The domains the scope's schematic has, and the one it shows: the chosen
// one where it has both, else the one it has.
const scopeDomains = (path = scope) => PF.instanceDomains(drawingIndex(), path);
const shownDomain = () => {
  const has = scopeDomains();
  return has.length === 1 ? has[0] : domain;
};
const shownDomains = () => (view === "schematic" ? new Set([shownDomain()]) : new Set(PF.DOMAINS));
const domainMask = () => PF.DOMAINS.filter(d => shownDomains().has(d)).join("+");
// Each domain's Schematic is a sheet of its own, arranged on its own, so
// each keeps its own place on the paper.
const viewportKey = () =>
  `${scope}|${view}|${view === "schematic" ? shownDomain() : ""}|${drawingSnapshot || "current"}`;
let shownViewport = null;
// Following is the viewer's one highlight: it marks a node, or one wire
// on its own, on every sheet at once. Hardware is selected, which changes
// what the panel describes; picking a wire follows that wire, a terminal
// or a part on one node follows the node, and a part on several leaves
// the highlight to the reader, so a drawing never lights up on its own.
let highlightNets = new Set(),
  highlightPorts = new Set(),
  highlightConnections = new Set();
// What is followed is a node, named by one of its nets, or one conductor
// on its own, named by its id.
let highlightInstances = new Set(),
  followed = null,
  followedKind = "nets";
let highlightSnapshot = "current",
  generation = 0,
  zoom = 1,
  shownZoom = 1,
  settleZoom,
  lastLayout,
  lastProjection;
const MIN_ZOOM = 0.1,
  MAX_ZOOM = 4,
  PAN_THRESHOLD = 4,
  SIDEBAR_MIN = 280;
// Opening a sheet fits it, but not below the size at which its lettering can
// still be read: a sheet too large for that opens at this scale instead, and
// Fit remains the way to see all of it at once.
const OPEN_ZOOM = 0.4;
const mark = (kind, id) => changes[kind]?.get(id) || "";
function link(kind, id, label = id) {
  const item = button(label, () => select(kind, id));
  item.title = id;
  return item;
}
const netLabel = id => PF.netName(merged, id, scope);
function badge(kind, id) {
  const state = mark(kind, id);
  return el("span", state ? `${STATES[state]} ${state}` : "", `diff-mark ${state}`);
}
function stateOf(kind, ids) {
  const states = ids.map(id => mark(kind, id));
  return states.includes("added")
    ? "added"
    : states.includes("removed")
      ? "removed"
      : states.includes("changed")
        ? "changed"
        : "";
}
const edgeState = edge =>
  stateOf("connections", edge.connections) ||
  stateOf("nets", edge.nets) ||
  stateOf(
    "nodes",
    edge.nets.map(n => current.netNode.get(n)?.id || old?.netNode.get(n)?.id),
  );
// The nearest assembly around some hardware that has authored a layout: the
// one that can say where this piece of it runs.
function assemblyWithLayout(path) {
  let at = merged.instances.get(path)?.parent;
  while (at) {
    if (PF.laidOut(merged, at)) return at;
    at = merged.instances.get(at)?.parent;
  }
  return null;
}
// One projection per scope and domain: each domain's Schematic is
// arranged from that domain's parts and lines only.
function viewProjection() {
  const shown = shownDomain();
  if (!lastProjection || lastProjection.scope !== scope || lastProjection.domain !== shown)
    lastProjection = Object.assign(PF.projectSchematic(drawingIndex(), scope, shown, opened), {scope});
  return lastProjection;
}
// Which modules the reader opened or closed in place, against what their
// sheets state. It is the reader's and is kept nowhere: a reload shows the
// authored default.
const opened = new Map();
function toggleFrame(path) {
  opened.set(path, !PF.drawnOpen(drawingIndex(), path, opened));
  lastProjection = null;
  renderDetail();
  renderCanvas();
}
const drawnOpen = path => PF.drawnOpen(drawingIndex(), path, opened);
// The modules standing on this sheet that can be drawn open in place:
// the scope's own, not those inside them.
const sheetModules = () =>
  drawingIndex().design.instances.filter(one => one.parent === scope && one.kind === "module" && !PF.fromLibrary(one));
// The modules drawn closed on this sheet, by how deep they stand: the
// scope's own at the first level, and those inside a module drawn open
// one level below it.
function closedLevels() {
  const children = new Map();
  for (const one of drawingIndex().design.instances)
    if (one.kind === "module" && !PF.fromLibrary(one))
      children.set(one.parent, [...(children.get(one.parent) || []), one]);
  const levels = [];
  const walk = (parent, depth) => {
    for (const one of children.get(parent) || []) {
      if (drawnOpen(one.path)) walk(one.path, depth + 1);
      else (levels[depth] ||= []).push(one);
    }
  };
  walk(scope, 0);
  return levels.filter(Boolean);
}
// Collapse all closes every module on the sheet; what is open inside one
// is left as the reader left it, so opening it again shows it as it was.
// Expand opens one level at a time: the shallowest modules still drawn
// closed, so each press shows the sheet one level deeper.
function drawAll(open) {
  const modules = open ? closedLevels()[0] || [] : sheetModules();
  for (const one of modules) if (drawnOpen(one.path) !== open) opened.set(one.path, open);
  lastProjection = null;
  renderDetail();
  renderCanvas();
}
// The shared context every panel reads. Nothing here is a copy: a getter
// returns the one piece of state the shell owns, so a drawing and the
// inspector can never disagree about what is selected.
const ctx = {
  get design() {
    return design;
  },
  get current() {
    return current;
  },
  get old() {
    return old;
  },
  get merged() {
    return drawingIndex();
  },
  get changes() {
    return changes;
  },
  get affected() {
    return affected;
  },
  get scope() {
    return scope;
  },
  get selected() {
    return selected;
  },
  get domains() {
    return shownDomains();
  },
  get domain() {
    return shownDomain();
  },
  get view() {
    return view;
  },
  get freshness() {
    return freshness;
  },
  get sources() {
    return sources;
  },
  get lastDrawing() {
    return lastDrawing;
  },
  get highlight() {
    return {
      nets: highlightNets,
      ports: highlightPorts,
      connections: highlightConnections,
      instances: highlightInstances,
      followed,
      kind: followedKind,
      snapshot: highlightSnapshot,
    };
  },
  mark,
  link,
  badge,
  netLabel,
  stateOf,
  edgeState,
  assemblyWithLayout,
  projection: viewProjection,
  snapshotFor,
  select,
  pick,
  selectAspect,
  selectSection,
  selectAccess,
  clearSelection,
  followNet,
  followSignal,
  enter,
  setView,
  toggleFrame,
  drawnOpen,
  reportState,
  updateReport,
  selectFinding,
  // Draw the view again from the same state: what a drawing's own
  // controls (a board's layers, its side) do once they have changed.
  redraw: () => renderCanvas(),
  // The sidebar again from the same state: what a change to the comments
  // on the selection does.
  redetail: () => renderDetail(),
  selectionPath,
  stale: ticket => ticket !== generation,
  setLayout(size) {
    lastLayout = size;
    restoreViewport();
  },
  finish(ticket, data) {
    if (ticket !== generation) return;
    Object.assign($("canvas").dataset, {
      scope,
      view,
      domains: domainMask(),
      render: String(ticket),
      highlighted: String(highlightPorts.size),
      snapshot: highlightSnapshot,
      designSnapshot: drawingSnapshot || "current",
      selected:
        selected.kind === "none" ? "" : selected.kind === "instances" ? selected.id : `${selected.kind}:${selected.id}`,
      followed: followed || "",
      ...data,
    });
    if (reveal) {
      const kept = reveal;
      reveal = null;
      revealSelection(kept);
    }
    // One attribute carries the trace to the stylesheet, which is what lets
    // the sheet stand back as a whole while the node stands forward.
    if (followed) $("canvas").dataset.following = "true";
    else delete $("canvas").dataset.following;
    renderBottomBar();
  },
};
function refreshIndex() {
  current = PF.index(design);
  old = previous ? PF.index(previous) : null;
  merged = PF.index(PF.union(previous, design));
  changes = PF.compare(previous, design);
  affected = new Set();
  for (const kind of PF.kinds)
    for (const id of changes[kind].keys()) {
      const record = merged[kind].get(id);
      const owners =
        kind === "instances"
          ? [id]
          : kind === "ports"
            ? [record.instance]
            : record.owner
              ? [record.owner]
              : kind === "nodes"
                ? record.ports.map(p => merged.ports.get(p)?.instance)
                : [];
      for (let path of owners.filter(Boolean))
        while (path) {
          affected.add(path);
          path = merged.instances.get(path)?.parent;
        }
    }
  lastProjection = null;
  if (!merged.instances.has(scope)) scope = design.root;
  if (selected.kind === "mounting") {
    // A rail, a duct or a bracket survives when the layout still has it.
    const arranged = merged.arrangements.get(selected.scope);
    const [what, id] = selected.id.split(/:(.*)/s);
    const kept =
      what === "rail"
        ? arranged?.rails?.[id]
        : what === "duct"
          ? arranged?.ducts?.[id]
          : arranged?.items?.find(item => item.id === id);
    if (!kept) selected = NOTHING;
  } else if (selected.kind === "section") {
    if (!merged.harnesses.get(selected.scope)?.segments?.[selected.id]) selected = NOTHING;
  } else if (selected.kind === "instances") {
    if (!merged.instances.has(selected.id)) selected = NOTHING;
  } else if (selected.kind !== "none" && !merged[selected.kind]?.has(selected.id)) selected = NOTHING;
  for (const path of expanded) if (!merged.instances.has(path)) expanded.delete(path);
  for (const key of viewports.keys()) if (!merged.instances.has(key.split("|")[0])) viewports.delete(key);
  document.title = `${design.root} — Pathfinder`;
}
function selectionPath() {
  if (selected.kind === "none") return null;
  if (["bom", "finding"].includes(selected.kind)) return selected.scope;
  // A boundary belongs to the module whose boundary it is, wherever it is
  // drawn: selecting CAB-1's connector from the stand root selects CAB-1.
  if (selected.kind === "boundary") return merged.boundaries.get(selected.id)?.scope || scope;
  if (selected.kind === "section") return selected.scope;
  if (selected.kind === "mounting") return selected.scope;
  const record = merged[selected.kind]?.get(selected.id);
  return selected.kind === "instances"
    ? selected.id
    : record?.instance || record?.owner || merged.ports.get(record?.ports?.[0])?.instance;
}
// A module's sheet, shown beside the tree while its row is pointed at, as
// the drawing would draw it opened: what is inside is seen before going
// in. It is drawn after a short rest, so sweeping past rows draws nothing.
const PREVIEW_MS = 350;
let previewTimer = null,
  previewTicket = 0;
function showPreview(path, row) {
  clearTimeout(previewTimer);
  previewTimer = setTimeout(() => drawPreview(path, row), PREVIEW_MS);
}
function hidePreview() {
  clearTimeout(previewTimer);
  previewTicket++;
  $("tree-preview").hidden = true;
}
async function drawPreview(path, row) {
  const ticket = ++previewTicket,
    idx = drawingIndex(),
    card = $("tree-preview"),
    canvas = $("tree-preview-canvas");
  const has = PF.instanceDomains(idx, path);
  if (!has.length || !row.isConnected) return;
  const shown = has.includes(shownDomain()) ? shownDomain() : has[0];
  card.querySelector(".tree-preview-head").textContent = localName(path);
  canvas.replaceChildren();
  canvas.removeAttribute("viewBox");
  const at = row.getBoundingClientRect(),
    tree = $("browser").getBoundingClientRect();
  Object.assign(card.style, {
    left: `${tree.right + 8}px`,
    top: `${Math.max(8, Math.min(at.top - 8, innerHeight - 316))}px`,
  });
  card.hidden = false;
  const quiet = {
    nets: new Set(),
    ports: new Set(),
    connections: new Set(),
    instances: new Set(),
    followed: null,
    kind: "nets",
    snapshot: "current",
  };
  await PFSchematic.render(
    {
      merged: idx,
      current,
      old,
      changes,
      scope: path,
      domain: shown,
      domains: new Set([shown]),
      selected: NOTHING,
      highlight: quiet,
      mark,
      stateOf,
      edgeState,
      netLabel: id => PF.netName(idx, id, path),
      canvas,
      projection: () => PF.projectSchematic(idx, path, shown, opened),
      pick() {},
      select() {},
      toggleFrame() {},
      finish() {},
      // Drawn small, a line keeps at least a pixel on screen.
      setLayout(size) {
        canvas.setAttribute("viewBox", `0 0 ${size.width} ${size.height}`);
        const scale = Math.min(canvas.clientWidth / size.width, canvas.clientHeight / size.height) || 1;
        canvas.style.setProperty("--hairline", `${Math.max(1, 1 / scale)}px`);
      },
      stale: one => one !== previewTicket,
    },
    ticket,
  );
}
// The browser: the design's modules as an outline, dropped from the
// breadcrumb. It holds modules and nothing else, a part is found in the
// drawing or by the search at its head, and choosing a module opens its
// sheet. A module that is an assembly says its kind at the row's end.
function renderTree() {
  hidePreview();
  const viewport = $("tree-scroll"),
    scroll = viewport.scrollTop;
  const focused = $("instances").contains(document.activeElement) ? document.activeElement : null;
  const focusPath = focused?.dataset.treePath,
    focusAction = focused?.dataset.treeAction;
  const children = new Map();
  for (const i of merged.design.instances) {
    if (i.kind !== "module") continue;
    if (!children.has(i.parent)) children.set(i.parent, []);
    children.get(i.parent).push(i);
  }
  function branch(instance) {
    const item = el("li"),
      name = instance.path.split("/").at(-1);
    const row = el("div", undefined, "tree-row");
    row.dataset.path = instance.path;
    function control(text, action, className, actionName, label) {
      const node = button(text, action, className);
      node.dataset.treePath = instance.path;
      node.dataset.treeAction = actionName;
      node.setAttribute("aria-label", label);
      node.title = label;
      return node;
    }
    // A module from a library is a leaf: it has no sheet of its own to
    // open, and nothing under it in the browser.
    const leaf = PF.fromLibrary(instance);
    const choose = control(
      undefined,
      () => {
        if (leaf) return;
        closeBrowser();
        enter(instance.path);
      },
      `tree-select ${instance.aspects?.assembly ? "assembly" : ""} ${mark("instances", instance.path)}`,
      "select",
      leaf ? `${instance.path}, from a library` : `Open ${instance.path}`,
    );
    choose.dataset.instance = instance.path;
    if (leaf) choose.disabled = true;
    // The open sheet is the one row the browser marks: where the drawing is.
    if (instance.path === scope) choose.setAttribute("aria-current", "location");
    if (!leaf) {
      row.addEventListener("pointerenter", () => showPreview(instance.path, row));
      row.addEventListener("pointerleave", hidePreview);
    }
    const kind = instance.aspects?.assembly?.kind;
    choose.append(
      el("span", name, "tree-name"),
      badge("instances", instance.path),
      ...(kind ? [el("span", kind, "tree-kind")] : []),
    );
    const descendants = leaf ? [] : (children.get(instance.path) || []).map(branch).filter(Boolean);
    if (descendants.length) {
      const isExpanded = expanded.has(instance.path);
      const toggle = control(
        isExpanded ? "▾" : "▸",
        () => {
          if (expanded.has(instance.path)) expanded.delete(instance.path);
          else expanded.add(instance.path);
          renderTree();
        },
        "tree-toggle",
        "toggle",
        `${isExpanded ? "Collapse" : "Expand"} ${instance.path}`,
      );
      toggle.dataset.toggle = instance.path;
      toggle.setAttribute("aria-expanded", String(isExpanded));
      row.appendChild(toggle);
      const list = el("ul");
      list.hidden = !isExpanded;
      list.append(...descendants);
      item.append(row, list);
    } else {
      row.appendChild(el("span", undefined, "tree-spacer"));
      item.appendChild(row);
    }
    row.appendChild(choose);
    return item;
  }
  $("instances").replaceChildren(...(children.get(null) || []).map(branch).filter(Boolean));
  viewport.scrollTop = scroll;
  if (focusPath) {
    const controls = [...$("instances").querySelectorAll("button")];
    let target = controls.find(
      node =>
        node.dataset.treePath === focusPath && node.dataset.treeAction === focusAction && node.getClientRects().length,
    );
    let parent = merged.instances.get(focusPath)?.parent;
    while (!target && parent) {
      target = controls.find(
        node =>
          node.dataset.treePath === parent && node.dataset.treeAction === "toggle" && node.getClientRects().length,
      );
      parent = merged.instances.get(parent)?.parent;
    }
    target?.focus({preventScroll: true});
  }
  const crumb = [];
  let at = merged.instances.get(scope);
  while (at) {
    crumb.unshift(at);
    at = merged.instances.get(at.parent);
  }
  $("crumbs").replaceChildren(
    ...crumb.flatMap((i, n) => {
      const part = el("span", i.path.split("/").at(-1), "crumb");
      if (i.path === scope) part.setAttribute("aria-current", "location");
      return [...(n ? [el("span", "›", "crumb-gap")] : []), part];
    }),
  );
  $("scope-button").title = `${scope}: browse the design's modules`;
  keepCrumbEnd();
}
// Opening the browser shows where the drawing is: the branches above the
// open sheet are expanded, and its row is in view. The search at its head
// takes the keys at once.
let hovered = false,
  leaving;
function openBrowser() {
  if ($("search").value) {
    $("search").value = "";
    renderSearch();
  }
  for (let at = merged.instances.get(scope)?.parent; at; at = merged.instances.get(at)?.parent) expanded.add(at);
  renderTree();
  const anchor = $("breadcrumb").getBoundingClientRect(),
    card = $("browser");
  Object.assign(card.style, {left: `${Math.max(8, anchor.left)}px`, top: `${anchor.bottom + 6}px`});
  card.hidden = false;
  $("scope-button").setAttribute("aria-expanded", "true");
  $("instances").querySelector("[aria-current=location]")?.scrollIntoView({block: "nearest"});
  $("search").focus({preventScroll: true});
}
function closeBrowser() {
  hovered = false;
  clearTimeout(leaving);
  if ($("browser").hidden) return;
  hidePreview();
  $("browser").hidden = true;
  $("scope-button").setAttribute("aria-expanded", "false");
}
// Pointing at the breadcrumb opens the browser, and it goes again when the
// pointer leaves both, unless a search is under way; a press keeps it open
// until a second press, Escape, or a press elsewhere.
$("scope-button").addEventListener("click", () => {
  if (hovered) {
    hovered = false;
    return;
  }
  $("browser").hidden ? openBrowser() : closeBrowser();
});
const stay = () => clearTimeout(leaving);
const leave = () => {
  stay();
  if (hovered)
    leaving = setTimeout(() => {
      if (hovered && !$("search").value.trim()) {
        hovered = false;
        closeBrowser();
      }
    }, 250);
};
$("breadcrumb").addEventListener("pointerenter", event => {
  stay();
  if (event.pointerType === "mouse" && $("browser").hidden) {
    openBrowser();
    hovered = true;
  }
});
for (const id of ["breadcrumb", "browser"]) $(id).addEventListener("pointerleave", leave);
$("browser").addEventListener("pointerenter", stay);
$("search").addEventListener("input", () => {
  hovered = false;
});
// A press anywhere else puts it away.
document.addEventListener(
  "pointerdown",
  event => {
    if (!$("browser").hidden && !$("browser").contains(event.target) && !$("breadcrumb").contains(event.target))
      closeBrowser();
  },
  true,
);
// Where the breadcrumb is too long for its room, its end, the sheet that
// is open, is what stays in view.
const keepCrumbEnd = () => {
  $("crumbs").scrollLeft = $("crumbs").scrollWidth;
};
window.addEventListener("resize", () => {
  keepCrumbEnd();
  closeBrowser();
});
function renderSearch() {
  const matches = PF.search(merged, $("search").value);
  $("tree-scroll").hidden = !!$("search").value.trim();
  $("results").replaceChildren(
    ...matches.slice(0, 100).map(({kind, id}) => {
      const item = el("li");
      const record = merged[kind].get(id);
      const result = button(
        undefined,
        () => {
          closeBrowser();
          pick(kind, id);
        },
        "search-result",
      );
      result.dataset.resultId = id;
      result.dataset.resultKind = kind;
      result.title = id;
      const name =
        kind === "instances"
          ? id.split("/").at(-1)
          : kind === "connections"
            ? PF.connectionName(merged, id)
            : PF.netName(merged, id);
      const parent = kind === "instances" ? record.parent : record.owner;
      result.append(el("span", name, "result-name"), el("span", parent || "", "result-context"), badge(kind, id));
      item.appendChild(result);
      return item;
    }),
  );
}
function snapshotFor(kind, id) {
  return drawingSnapshot === "previous" && old?.[kind]?.has(id) ? old : mark(kind, id) === "removed" ? old : current;
}
// The drawing at rest: nothing followed, nothing standing back.
function resetTrace() {
  highlightNets = new Set();
  highlightPorts = new Set();
  highlightConnections = new Set();
  highlightInstances = new Set();
  followed = null;
  followedKind = "nets";
}
// Following a node: everything it reaches, wherever it goes, and every
// connection that builds one of its nets. Which hardware is on it is
// derived rather than stated — a piece of hardware is on the node because
// one of its ports is, never because of what it is called.
function nodeHighlight(idx, nets) {
  highlightSnapshot = idx === old ? "previous" : "current";
  highlightNets = new Set();
  highlightPorts = new Set();
  highlightConnections = new Set();
  highlightInstances = new Set();
  for (const net of nets) {
    const node = idx.netNode.get(net);
    for (const n of node?.nets || [net]) highlightNets.add(n);
    for (const p of node?.ports || []) highlightPorts.add(p);
  }
  for (const net of highlightNets) for (const id of idx.netConnections.get(net) || []) highlightConnections.add(id);
  const reach = path => {
    while (path) {
      highlightInstances.add(path);
      path = idx.instances.get(path)?.parent;
    }
  };
  for (const id of highlightPorts) reach(idx.ports.get(id)?.instance);
  for (const id of highlightConnections) reach(idx.conductors.get(id)?.cable);
  followed = highlightNets.size ? nets[0] || null : null;
  followedKind = "nets";
}
// Following one conductor: the wire alone, the ports it lands on and the
// hardware they are on, not everything else on its node. A wire is
// followed where the reader picks the wire itself; a port or a net
// follows the node.
const isWire = (idx, id) => idx.conductors.get(id)?.by === "conductor";
function conductorHighlight(idx, id) {
  highlightSnapshot = idx === old ? "previous" : "current";
  const one = idx.conductors.get(id);
  highlightNets = new Set();
  highlightConnections = new Set([id]);
  highlightInstances = new Set();
  highlightPorts = new Set(["a", "b"].flatMap(end => one[end]?.lands || []));
  const reach = path => {
    while (path) {
      highlightInstances.add(path);
      path = idx.instances.get(path)?.parent;
    }
  };
  for (const port of highlightPorts) reach(idx.ports.get(port)?.instance);
  reach(one.cable);
  followed = id;
  followedKind = "connections";
}
// Following a signal: every pin and connection that carries it, any
// field of it, and the nets wholly on it, so every view lights it as it
// lights a node. The rail its return meets the others on stays dark.
function signalHighlight(idx, id) {
  highlightSnapshot = idx === old ? "previous" : "current";
  const members = PF.signalMembers(idx, id);
  highlightNets = members.nets;
  highlightPorts = members.ports;
  highlightConnections = members.connections;
  highlightInstances = new Set();
  const reach = path => {
    while (path) {
      highlightInstances.add(path);
      path = idx.instances.get(path)?.parent;
    }
  };
  for (const port of highlightPorts) reach(idx.ports.get(port)?.instance);
  for (const one of highlightConnections) reach(idx.conductors.get(one)?.cable);
  followed = id;
  followedKind = "signals";
}
// Pressing a signal follows it, selects the part that states it and opens
// its trace: a signal is pressed far from its part, in a harness or a
// cabinet, and the trace draws all of it, from that part to its channel,
// whatever sheet the main view shows. The main view stays where it is.
function followSignal(id) {
  const idx = current.signals.has(id) ? current : old?.signals.has(id) ? old : null;
  if (!idx) return;
  signalHighlight(idx, id);
  select("instances", idx.signals.get(id).instance);
  $("trace").show();
  renderTrace();
}
// What a pick follows: the wire picked, else the one node the thing is on.
// Nothing is followed for a thing on several nodes, or on none.
function follow(idx, kind, id, net = null) {
  if (kind === "connections" && isWire(idx, id)) {
    conductorHighlight(idx, id);
    return true;
  }
  const nets = net ? [net] : nodeOf(idx, kind, id);
  if (nets) nodeHighlight(idx, nets);
  return !!nets;
}
// The followed thing by name: a node by its net, a wire by its designator
// and colour.
const followedLabel = () =>
  followedKind === "connections"
    ? PF.connectionLabel(merged, followed)
    : followedKind === "signals"
      ? merged.signals.get(followed)?.name || followed
      : netLabel(followed);
// A selection names one thing, and changes what the sidebar shows and
// which thing the drawing marks. It never moves the drawing: the scope,
// the view and the domain stay as they are. A link in a table row selects
// this way, and carries the row's node with it: that node is
// highlighted, so its row is marked in the table the selection opens.
function select(kind, id, net = null) {
  if (toSource(kind, id)) return;
  if (kind === "connections" && isWire(snapshotFor(kind, id), id)) follow(snapshotFor(kind, id), kind, id);
  else if (net) nodeHighlight(snapshotFor("nets", net), [net]);
  selected = {kind, id};
  renderDetail();
  renderCanvas();
}
// Ctrl-click (Cmd-click on a Mac) on an instance, wherever it is drawn or
// named, goes to where it is written, as an editor goes to a definition.
// The click is any that selects; what it held is read as it happens.
let modified = false;
document.addEventListener(
  "click",
  event => {
    modified = event.ctrlKey || event.metaKey;
    setTimeout(() => {
      modified = false;
    });
  },
  true,
);
function toSource(kind, id) {
  if (!modified || kind !== "instances") return false;
  const at = PFSource.writtenAt(ctx, id);
  if (!at) return false;
  modified = false;
  PFSource.show(ctx, at, id);
  return true;
}
// The one node a thing is on, as the nets to highlight: a net's, a
// connection's, or a component's whose every port is on one. Anything on
// several nodes, or on none, has no one to highlight.
function nodeOf(idx, kind, path) {
  if (kind === "nets") return idx.nets.has(path) ? [path] : null;
  if (kind === "connections") return idx.connections.get(path)?.net ? [idx.connections.get(path).net] : null;
  if (kind !== "instances" || idx.instances.get(path)?.kind !== "component") return null;
  const ports = idx.instancePorts.get(path) || [];
  const nodes = new Set(
    ports.map(port => (port.net ? (idx.netNode.get(port.net)?.id ?? port.net) : `unconnected:${port.id}`)),
  );
  return ports.length && nodes.size === 1 && ports[0].net ? [ports[0].net] : null;
}
// A click on a thing in the drawing or the tree selects it, and highlights
// its node when it is on exactly one. On several, the highlight is
// left as it was: the reader picks one from the Connections table.
function pick(kind, id) {
  if (toSource(kind, id)) return;
  const followsIt = follow(snapshotFor(kind, id), kind, id);
  selected = {kind, id};
  renderDetail();
  if (followsIt) PFInspector.refreshHighlight(ctx);
  renderCanvas();
}
// Mounting hardware: a part of the layout with no instance of its own.
function selectAspect(selection) {
  selected = selection;
  renderDetail();
  renderCanvas();
}
// A section of a harness's formboard, named by its harness and its id.
function selectSection(harness, id, net = null) {
  if (net) nodeHighlight(snapshotFor("nets", net), [net]);
  selected = {kind: "section", id, scope: harness};
  renderDetail();
  renderCanvas();
}
// A place a module is reached from outside is hardware: the one part that
// provides it, or else the module whose boundary it is.
function selectAccess(id) {
  const access = merged.boundaries.get(id);
  if (!access) return;
  pick(
    "instances",
    access.owners.length === 1 && merged.instances.has(access.owners[0]) ? access.owners[0] : access.scope,
  );
}
function clearSelection() {
  if (selected.kind === "none") return;
  selected = NOTHING;
  renderDetail();
  renderCanvas();
}
// Following a node marks it in the drawing and names it in the bottom
// bar. The sidebar keeps showing what it showed, its rows on the node
// marked. A row of a table and a port in the picture follow this way.
function followNet(id) {
  nodeHighlight(snapshotFor("nets", id), [id]);
  PFInspector.refreshHighlight(ctx);
  renderCanvas();
}
function enter(path) {
  // A module from a library is a leaf, with no sheet of its own to open.
  if (PF.fromLibrary(merged.instances.get(path))) return;
  rememberViewport();
  drawingSnapshot = null;
  lastProjection = null;
  scope = path;
  selected = NOTHING;
  if (!offered(view)) view = lastDrawing = "schematic";
  renderTree();
  renderViewChoice();
  renderDetail();
  renderCanvas();
}
// Changing the view changes the question, never the answer already found: the
// selection and the followed node are the reader's place in the design.
function setView(name) {
  if (!Object.hasOwn(VIEWS, name) || !offered(name) || name === view) return;
  rememberViewport();
  view = name;
  if (!isReportView(name)) lastDrawing = name;
  renderViewChoice();
  renderDetail();
  renderCanvas();
}
// The schematic's domain. Switching shows the other domain's sheet and
// changes nothing else: the selection is kept, and where the selected part
// or line is on both sheets, it stays where it was on the screen, at the
// zoom it was read at. Where it was not drawn before, the new sheet brings
// it into view.
let reveal = null;
function setDomain(next) {
  if (!PF.DOMAINS.includes(next) || next === domain) return;
  const before = drawnSelection()?.getBoundingClientRect();
  rememberViewport();
  reveal = {
    zoom: shownZoom,
    at: before?.width ? {x: before.left + before.width / 2, y: before.top + before.height / 2} : null,
  };
  domain = next;
  renderViewChoice();
  renderCanvas();
}
// A sheet stands off its edge to keep a part in place across a domain
// switch, or to stand in the middle of the view once fitted, until another
// sheet is shown or it is fitted again. The sheet being left keeps its
// margins until the next one is drawn, so it never jumps while that one
// is laid out.
const settle = () =>
  Object.assign($("canvas").style, {marginLeft: "", marginTop: "", marginRight: "", marginBottom: ""});
// The selected part or line, where the sheet shown draws it.
function drawnSelection() {
  const canvas = $("canvas");
  return selected.kind === "instances"
    ? canvas.querySelector(`g[data-instance="${CSS.escape(selected.id)}"]`)
    : selected.kind === "connections"
      ? [...canvas.querySelectorAll("g[data-connections]")].find(one =>
          one.dataset.connections.split(" ").includes(selected.id),
        )
      : null;
}
function revealSelection(kept) {
  const stage = $("components"),
    target = drawnSelection();
  if (!target) return;
  if (kept?.at) {
    // The part's place on the screen decides where the sheet stands, not
    // where this sheet was left: whatever margins it came back with go.
    settle();
    zoom = shownZoom = kept.zoom;
    applyZoom();
    const canvas = $("canvas"),
      shift = () => {
        const box = target.getBoundingClientRect();
        return [kept.at.x - (box.left + box.width / 2), kept.at.y - (box.top + box.height / 2)];
      };
    let [dx, dy] = shift();
    stage.scrollLeft -= dx;
    stage.scrollTop -= dy;
    // Where the sheet is too small to scroll that far, it stands off its
    // edge by what is left, so the part is where it was all the same.
    [dx, dy] = shift();
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
    Object.assign(canvas.style, {
      marginLeft: `${Math.max(0, dx)}px`,
      marginTop: `${Math.max(0, dy)}px`,
      marginRight: `${Math.max(0, -dx) + stage.clientWidth}px`,
      marginBottom: `${Math.max(0, -dy) + stage.clientHeight}px`,
    });
    [dx, dy] = shift();
    stage.scrollLeft -= dx;
    stage.scrollTop -= dy;
    return;
  }
  const box = target.getBoundingClientRect(),
    view = stage.getBoundingClientRect();
  if (box.left >= view.left && box.right <= view.right && box.top >= view.top && box.bottom <= view.bottom) return;
  stage.scrollLeft += box.left + box.width / 2 - (view.left + stage.clientWidth / 2);
  stage.scrollTop += box.top + box.height / 2 - (view.top + stage.clientHeight / 2);
}
function renderDetail() {
  PFInspector.render(ctx);
  PFSource.identity(ctx);
  PFComments.identity();
}
function applyZoom() {
  if (!lastLayout) return;
  const canvas = $("canvas");
  clearTimeout(settleZoom);
  shownZoom = zoom;
  canvas.style.transform = "";
  canvas.style.willChange = "";
  Object.assign($("zoom-extent").style, {left: "", top: ""});
  canvas.setAttribute("viewBox", `0 0 ${lastLayout.width} ${lastLayout.height}`);
  canvas.style.width = `${lastLayout.width * zoom}px`;
  canvas.style.height = `${lastLayout.height * zoom}px`;
  // One screen pixel in drawing units: the floor under the thinnest strokes.
  canvas.style.setProperty("--hairline", `${1 / zoom}px`);
}
// Zooming holds one point still — the pointer for the wheel, the centre of the
// view for the buttons — so whatever is being read stays where it was. The
// drawing is drawn at the zoom factor, so a client offset is zoom times a
// point in the graph's own coordinates.
//
// Redrawing a large sheet at a new size restyles and repaints every element
// in it, which is far too slow to do once per wheel tick. While the wheel is
// turning, the sheet already drawn is scaled as a picture (shownZoom), which
// the compositor does for free; once the wheel rests, the sheet is redrawn
// at the zoom it arrived at, crisp again.
function zoomTo(next, clientX, clientY, preview = false) {
  const stage = $("components"),
    canvas = $("canvas");
  next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, next));
  if (!lastLayout) {
    zoom = shownZoom = next;
    return;
  }
  if (Math.abs(next - shownZoom) < 1e-4) return;
  const bounds = stage.getBoundingClientRect();
  const x = clientX ?? bounds.left + stage.clientWidth / 2,
    y = clientY ?? bounds.top + stage.clientHeight / 2;
  const before = canvas.getBoundingClientRect();
  const held = {x: (x - before.left) / shownZoom, y: (y - before.top) / shownZoom};
  if (preview) {
    shownZoom = next;
    canvas.style.willChange = "transform";
    canvas.style.transformOrigin = "0 0";
    canvas.style.transform = `scale(${shownZoom / zoom})`;
    clearTimeout(settleZoom);
    settleZoom = setTimeout(commitZoom, 180);
  } else {
    zoom = next;
    applyZoom();
  }
  const after = canvas.getBoundingClientRect();
  // A transform alone does not reliably widen the scroll range in every
  // Chromium build, so the scaled picture's far corner is marked by an
  // element in the flow of layout; otherwise the scroll set below is clamped
  // and the point held drifts once it is near that corner.
  if (preview)
    Object.assign($("zoom-extent").style, {
      left: `${after.right - bounds.left - stage.clientLeft + stage.scrollLeft - 1}px`,
      top: `${after.bottom - bounds.top - stage.clientTop + stage.scrollTop - 1}px`,
    });
  stage.scrollLeft += after.left + held.x * shownZoom - x;
  stage.scrollTop += after.top + held.y * shownZoom - y;
}
// The picture and the redrawn sheet share their top-left corner, so the
// redraw lands exactly where the picture was.
function commitZoom() {
  if (shownZoom === zoom) return;
  const stage = $("components"),
    canvas = $("canvas");
  const before = canvas.getBoundingClientRect();
  zoom = shownZoom;
  applyZoom();
  const after = canvas.getBoundingClientRect();
  stage.scrollLeft += after.left - before.left;
  stage.scrollTop += after.top - before.top;
}
// A sheet keeps where it was left, per scope, drawing, and domain set: coming
// back to a drawing should return to the part of it that was being read, and
// two drawings of one scope have no reason to share a corner of the paper.
// A sheet seen for the first time opens whole where it can be read whole,
// never above actual size, so the first look is all of it, not one corner.
function rememberViewport() {
  if (isReportView()) {
    const host = $("report");
    Object.assign(reportState(), {top: host.scrollTop, left: host.scrollLeft});
    return;
  }
  if (!shownViewport || !lastLayout) return;
  const stage = $("components"),
    {marginLeft, marginTop, marginRight, marginBottom} = $("canvas").style;
  viewports.set(shownViewport, {
    zoom: shownZoom,
    left: stage.scrollLeft,
    top: stage.scrollTop,
    margins: {marginLeft, marginTop, marginRight, marginBottom},
  });
}
function restoreViewport() {
  const key = viewportKey();
  if (key === shownViewport) {
    applyZoom();
    return;
  }
  shownViewport = key;
  const saved = viewports.get(key);
  if (!saved) {
    fitToView(OPEN_ZOOM);
    return;
  }
  zoom = saved.zoom;
  applyZoom();
  settle();
  Object.assign($("canvas").style, saved.margins);
  $("components").scrollTo(saved.left, saved.top);
}
function fitToView(floor = MIN_ZOOM) {
  if (!lastLayout) return;
  settle();
  const stage = $("components");
  zoom = Math.max(
    floor,
    Math.min(1, (stage.clientWidth - 20) / lastLayout.width, (stage.clientHeight - 20) / lastLayout.height),
  );
  applyZoom();
  // A fitted sheet smaller than the view stands in its middle, on paper
  // that stays where it is while the reader zooms and pans: zooming in
  // from here only ever scrolls forward, so the point held stays held.
  const across = Math.max(0, Math.floor((stage.clientWidth - lastLayout.width * zoom) / 2));
  const down = Math.max(0, Math.floor((stage.clientHeight - lastLayout.height * zoom) / 2));
  Object.assign($("canvas").style, {
    marginLeft: `${across}px`,
    marginRight: `${across}px`,
    marginTop: `${down}px`,
    marginBottom: `${down}px`,
  });
  stage.scrollTo(0, 0);
}
// The bottom bar is state, left to right: what is followed, the findings
// in this scope, the comments still open where `pf watch` keeps them, how
// fresh the build is, and the theme.
function renderBottomBar() {
  $("followed").hidden = !followed;
  if (followed)
    $("followed-name").textContent = followedLabel() + (highlightSnapshot === "previous" ? " (previous build)" : "");
  // The findings in this scope, as an editor counts its problems: a mark
  // and a number, lit only when there is one to look at.
  const verdict = PF.verdict(PF.findings(current, scope));
  for (const [id, outcome, n, word] of [
    ["count-fail", "fail", verdict.fail, "failed"],
    ["count-insufficient", "insufficient", verdict.insufficient, "insufficient"],
  ]) {
    const count = $(id);
    count.replaceChildren(PFUI.mark(outcome), el("span", String(n)));
    count.dataset.count = String(n);
    count.setAttribute("aria-label", `${n} ${word}`);
    count.title = `${n} ${outcome === "fail" ? "failed" : "with insufficient information"} in ${scope}: show them in Validation`;
  }
  // Whether what is shown is the latest build of the sheets, in words: a
  // page opened from a file shows the build it was written with; one
  // served by `pf watch` follows the sheets as they are saved.
  const [said, meaning] = {
    offline: ["Saved build", "Opened from a file: this is the build the page was written with, and it does not update"],
    checking: ["Connecting", "Asking the build server for the latest build"],
    ready: ["Up to date", "Watching the sheets: the drawing updates when they are saved and build"],
    unknown: ["Up to date", "Watching the sheets: the drawing updates when they are saved and build"],
    building: ["Building", "The sheets changed and are building; the drawing updates when they are built"],
    failed: [
      "Build failed",
      `The last change did not build; this is the build before it${freshness.error ? `\n${freshness.error}` : ""}`,
    ],
    unavailable: ["Not watching", "The build server is not answering: this is the last build the page read"],
  }[freshness.state] || ["Up to date", ""];
  const icon =
    {offline: "saved", checking: "building", building: "building", failed: "fail", unavailable: "unavailable"}[
      freshness.state
    ] || "ready";
  $("freshness").replaceChildren(PFUI.picture(icon, "status-mark"), said);
  $("freshness").title = meaning;
  $("freshness").dataset.state = freshness.state;
}
// A view is offered where clicking it shows something: Layout only where
// the scope has a layout to draw, Source only where its sheet was kept.
function offered(name, path = scope) {
  if (name === "source") return PFSource.available(ctx, path);
  if (name === "scene") return PFScene.available(drawingIndex(), path);
  return name !== "layout" || PFLayout.capability(ctx, path).provider !== "none";
}
function renderViewChoice() {
  const focused = document.activeElement;
  const restore = focused?.dataset?.viewChoice || focused?.dataset?.domainChoice;
  // Every view is always there, in the same place: one this scope has
  // nothing for, a part with no layout, is greyed out and says why.
  const WHY = {
    layout: "Nothing here is laid out: no cabinet, harness or board",
    scene: "The build made no 3D scene of this",
    source: "This build kept no source for this sheet",
  };
  $("view-choices").replaceChildren(
    ...Object.entries(VIEWS).map(([name, label]) => {
      const choice = button(label, () => setView(name), "view-tab");
      choice.dataset.viewChoice = name;
      choice.dataset.label = label;
      choice.disabled = !offered(name);
      if (choice.disabled) choice.title = WHY[name] || `${label} is not offered here`;
      choice.setAttribute("aria-pressed", String(view === name));
      return choice;
    }),
  );
  // Always there in Schematic, so the reader sees which domain a sheet
  // is in; a domain the scope has nothing of cannot be chosen. Outside
  // Schematic its place stays, empty, so no control in the toolbar moves
  // when the view changes; the frames and zoom keep their places the same
  // way.
  const has = scopeDomains();
  $("domain-choices").hidden = false;
  $("domain-choices").classList.toggle("idle", view !== "schematic");
  $("domain-choices").replaceChildren(
    ...PF.DOMAINS.map(one => {
      const choice = button(domainLabel(one), () => setDomain(one), "toolbar-choice");
      choice.dataset.domainChoice = one;
      choice.dataset.label = domainLabel(one);
      choice.disabled = has.length > 0 && !has.includes(one);
      if (choice.disabled) choice.title = `Nothing here is ${domainLabel(one).toLowerCase()}`;
      choice.setAttribute("aria-pressed", String(shownDomain() === one));
      return choice;
    }),
  );
  // Pressing a choice re-renders it, so the focus has to be put back on it
  // or the keyboard loses its place mid-gesture.
  if (restore)
    document
      .querySelector(`[data-view-choice="${restore}"],[data-domain-choice="${restore}"]`)
      ?.focus({preventScroll: true});
  $("zoom").classList.toggle("idle", isReportView());
  // Collapse and expand all keep their places beside zoom; each can be
  // pressed while it would change what the sheet draws.
  $("frames").classList.toggle("idle", view !== "schematic");
  const modules = view === "schematic" ? sheetModules() : [];
  $("collapse-all").disabled = !modules.some(one => drawnOpen(one.path));
  $("expand-all").disabled = view !== "schematic" || !closedLevels().length;
  keepCrumbEnd();
}
async function renderCanvas() {
  const ticket = ++generation;
  delete $("canvas").dataset.render;
  renderViewChoice();
  // The trace is drawn from the same state as the sheet, so whatever
  // redraws one redraws the other while it is open.
  if ($("trace").open) renderTrace();
  const isReport = isReportView(),
    inSpace = view === "scene";
  $("components").hidden = isReport || inSpace;
  $("report").hidden = !isReport;
  $("scene").hidden = !inSpace;
  // What a drawing lays over itself, its controls, a note, the words under
  // the pointer, is its own: each view puts back what it has.
  for (const id of ["view-controls", "view-note", "view-notes", "view-tip"]) {
    $(id).hidden = true;
    $(id).replaceChildren();
  }
  if (isReport) {
    // Hide the canvas and invalidate its active viewport slot, so returning
    // restores the saved drawing even if no other drawing ran in between.
    shownViewport = null;
    return reportProviders[view].render(ctx, ticket);
  }
  if (view === "layout") return PFLayout.render(ctx, ticket);
  if (inSpace) {
    shownViewport = null;
    return PFScene.render(ctx, ticket);
  }
  await PFSchematic.render(ctx, ticket);
}
$("report").addEventListener("scroll", () => {
  if (isReportView()) Object.assign(reportState(), {top: $("report").scrollTop, left: $("report").scrollLeft});
});
$("search").addEventListener("input", renderSearch);
$("tree-scroll").addEventListener("scroll", hidePreview, {passive: true});
// Stopping following changes nothing else.
function stopFollowing() {
  if (!followed) return;
  resetTrace();
  $("trace").close();
  PFInspector.refreshHighlight(ctx);
  renderCanvas();
}
$("stop").addEventListener("click", stopFollowing);
// The trace, the only place it is listed: a drawing of only what is on
// it; or a table, every port on the followed node as a port table, a
// port's name selecting its part. The drawing is shown first; which one
// is shown after that is the reader's, and kept as the theme is.
let traceShows = "drawing";
try {
  if (localStorage.getItem("pf-trace") === "table") traceShows = "table";
} catch (_) {
  /* Storage is optional. */
}
const traceFraming = PFUI.framed($("trace-drawing"));
let traceTicket = 0;
function renderTrace() {
  if (!followed) {
    $("trace").close();
    return;
  }
  $("trace-name").textContent = followedLabel();
  $("trace").dataset.shows = traceShows;
  for (const tab of $("trace-shows").children)
    tab.setAttribute("aria-selected", String(tab.dataset.shows === traceShows));
  $("trace-table").hidden = traceShows !== "table";
  $("trace-drawing").hidden = $("trace-fit").hidden = traceShows !== "drawing";
  if (traceShows === "table") $("trace-table").replaceChildren(PFInspector.traceTable(ctx, [...highlightPorts]));
  else drawTrace();
  // What is selected on the trace opens in the main view: a module as
  // itself, anything else as the module it stands in.
  const target = traceModule(),
    button = $("trace-enter");
  button.disabled = !target || target === scope;
  const label = target
    ? `Open ${target} in the drawing`
    : "Select a part or a module on the trace to open it in the drawing";
  button.setAttribute("aria-label", label);
  button.title = label;
}
function traceModule() {
  if (selected.kind !== "instances") return null;
  const record = merged.instances.get(selected.id);
  if (!record) return null;
  const openable = one => one?.kind === "module" && !PF.fromLibrary(one);
  return openable(record) ? record.path : record.parent || null;
}
function openFromTrace() {
  const target = traceModule(),
    part = selected.id;
  if (!target || target === scope) return;
  enter(target);
  // A part stays selected in its module; a module opened is the sheet.
  if (part !== target) select("instances", part);
}
// The trace as a drawing: only the hardware on it, each part with only
// its pins on the trace, inside a frame for every module it stands in, so
// a node is seen crossing the assemblies it passes through. It is laid
// out and drawn as a sheet is, and clicked as one: a part is selected, a
// port follows its node, a wire is followed alone. Nothing in it stands
// back, since everything in it is on the trace. The same trace redrawn
// keeps its framing; another opens whole.
async function drawTrace() {
  const ticket = ++traceTicket,
    idx = drawingIndex(),
    canvas = $("trace-canvas");
  const projection = PF.projectTrace(idx, {ports: highlightPorts, connections: highlightConnections});
  const key = `${followedKind}|${followed}|${highlightSnapshot}`;
  const quiet = {
    nets: new Set(),
    ports: new Set(),
    connections: new Set(),
    instances: new Set(),
    followed: null,
    kind: "nets",
    snapshot: "current",
  };
  await PFSchematic.render(
    {
      merged: idx,
      current,
      old,
      changes,
      scope: projection.scope,
      domain: projection.domain,
      domains: new Set([projection.domain]),
      selected,
      highlight: quiet,
      mark,
      stateOf,
      edgeState,
      canvas,
      netLabel: id => PF.netName(idx, id, projection.scope),
      projection: () => projection,
      pick,
      select,
      stale: one => one !== traceTicket,
      setLayout(size) {
        traceFraming.show(key, [0, 0, size.width, size.height]);
      },
      finish() {
        canvas.setAttribute("aria-label", `Trace of ${followedLabel()}`);
        canvas.dataset.render = String(ticket);
      },
    },
    ticket,
  );
}
// The sidebar's width: its left edge is dragged. At its narrowest a
// Connections table still fits, its values wrapping; at its widest the
// drawing keeps the room the grid gives it.
PFUI.sizeBy($("sidebar-edge"), {
  key: "pf-sidebar-width",
  property: "--sidebar-width",
  axis: "x",
  sign: -1,
  size: () => $("inspector").getBoundingClientRect().width,
  limits: () => [SIDEBAR_MIN, window.innerWidth - 320],
});
$("trace-open").addEventListener("click", () => {
  $("trace").show();
  renderTrace();
});
$("trace-close").addEventListener("click", () => $("trace").close());
$("trace-fit").addEventListener("click", () => traceFraming.fit());
$("trace-enter").addEventListener("click", openFromTrace);
for (const tab of $("trace-shows").children)
  tab.addEventListener("click", () => {
    traceShows = tab.dataset.shows;
    try {
      localStorage.setItem("pf-trace", traceShows);
    } catch (_) {
      /* Storage is optional. */
    }
    renderTrace();
  });
// A count opens Validation.
for (const id of ["count-fail", "count-insufficient"]) $(id).addEventListener("click", () => setView("validation"));
// In 3D the same three buttons move the camera.
$("zoom-in").addEventListener("click", () => (view === "scene" ? PFScene.zoomBy(1 / 1.25) : zoomTo(shownZoom * 1.25)));
$("zoom-out").addEventListener("click", () => (view === "scene" ? PFScene.zoomBy(1.25) : zoomTo(shownZoom / 1.25)));
$("fit").addEventListener("click", () => (view === "scene" ? PFScene.fit() : fitToView()));
$("collapse-all").addEventListener("click", () => drawAll(false));
$("expand-all").addEventListener("click", () => drawAll(true));
// The drawing is browsed the way any graphical canvas is, and the way the
// sidebar's picture is: the wheel zooms about the pointer, and a drag with
// any button pans, so a large sheet never needs a scrollbar. A press that
// does not move is a click, and selects. Scrollbars stay available for
// anyone who prefers them.
const stage = $("components");
stage.addEventListener(
  "wheel",
  event => {
    if (!lastLayout || !event.deltaY) return;
    event.preventDefault();
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? stage.clientHeight : 1;
    zoomTo(shownZoom * Math.exp(-event.deltaY * unit * 0.0015), event.clientX, event.clientY, true);
  },
  {passive: false},
);
// Printing, the browser's own command, gives the assembly in scope as a
// bench builds it: whole A3 pages with a title block, its drawings first
// and its tables after. The
// drawings are its Layout, drawn for the page and cut to what each page
// shows: a harness's board; a cabinet's mounting plate and each face of
// its enclosure. Anything else prints as the screen shows it.
let printTheme = null;
function benchOf(path) {
  for (let at = path; at; at = merged.instances.get(at)?.parent) {
    const one = PFPrint.entry(at);
    if (one) return one;
  }
  return null;
}
const FACE_NAMES = {
  door: "Door",
  back: "Back wall",
  left: "Left wall",
  right: "Right wall",
  top: "Top wall",
  bottom: "Bottom wall",
};
function printDrawings(one) {
  if (!offered("layout", one.assembly)) return [];
  rememberViewport();
  const kept = {scope, view, selected, hidden: $("components").hidden};
  scope = one.assembly;
  view = "layout";
  selected = NOTHING;
  $("components").hidden = false;
  try {
    PFLayout.render(ctx, ++generation);
    const canvas = $("canvas");
    const box = elements => {
      const boxes = elements.map(element => element.getBBox()).filter(b => b.width || b.height);
      if (!boxes.length) return null;
      const x = Math.min(...boxes.map(b => b.x)),
        y = Math.min(...boxes.map(b => b.y));
      const w = Math.max(...boxes.map(b => b.x + b.width)) - x,
        h = Math.max(...boxes.map(b => b.y + b.height)) - y;
      const pad = Math.max(w, h) * 0.03;
      return [x - pad, y - pad, w + 2 * pad, h + 2 * pad];
    };
    // A page's copy holds only what it shows: a viewBox that does not
    // match the page's shape would show what stands beside it.
    const cut = (title, elements) => {
      const at = box(elements);
      if (!at) return null;
      const copy = canvas.cloneNode(false);
      for (const child of canvas.children)
        if (child.tagName === "defs" || elements.includes(child)) copy.append(child.cloneNode(true));
      for (const name of ["id", "style", "width", "height", "aria-label", "data-following"]) copy.removeAttribute(name);
      copy.setAttribute("viewBox", at.join(" "));
      copy.setAttribute("preserveAspectRatio", "xMidYMid meet");
      copy.setAttribute("class", "print-drawing");
      return {title, svg: copy};
    };
    const drawn = [...canvas.children].filter(child => child.tagName !== "defs");
    if (one.kind !== "cabinet") return [cut("Board", drawn)].filter(Boolean);
    const faces = drawn.filter(child => child.matches("[data-face]"));
    return [
      cut(
        "Mounting plate",
        drawn.filter(child => !faces.includes(child)),
      ),
      ...faces.map(face => cut(FACE_NAMES[face.dataset.face] || face.dataset.face, [face])),
    ].filter(Boolean);
  } finally {
    scope = kept.scope;
    view = kept.view;
    selected = kept.selected;
    $("components").hidden = kept.hidden;
    renderCanvas();
  }
}
window.addEventListener("beforeprint", () => {
  $("print")?.remove();
  const one = benchOf(scope);
  if (!one) return;
  printTheme = document.documentElement.dataset.theme;
  document.documentElement.dataset.theme = "light";
  const project = merged.instances.get(design.root)?.aspects?.assembly?.name || design.root;
  document.body.append(PFPrint.render(one, printDrawings(one), project));
});
window.addEventListener("afterprint", () => {
  $("print")?.remove();
  if (printTheme) {
    document.documentElement.dataset.theme = printTheme;
    printTheme = null;
    renderTheme();
  }
});
// Esc stops the highlighting, as the bottom bar's Stop does.
document.addEventListener("keydown", event => {
  // A key pressed between two clicks makes them two clicks.
  lastRelease = null;
  // Esc puts the browser away first, from its search too.
  if (event.key === "Escape" && !$("browser").hidden) {
    closeBrowser();
    $("scope-button").focus();
    return;
  }
  if (event.key === "Escape" && !event.target.matches?.("input,select,textarea")) stopFollowing();
  // A slash opens the browser on its search, as in most editors.
  if (event.key === "/" && !event.target.matches?.("input,select,textarea") && !event.ctrlKey && !event.metaKey) {
    event.preventDefault();
    openBrowser();
  }
});
// A double click on a module or an assembly, anything drawn with
// data-open, enters it. The pair of clicks is recognised here rather than
// taken from the browser: the first click selects, which redraws the
// sheet, and a browser counts a second click as a double only when it
// lands on the element the first one pressed, which by then has been
// replaced. So two releases count as a double click when they come close
// together in time and place on the same module, in the same drawing. The
// click that follows an entering release is swallowed, so it does not
// also select something in the drawing just opened.
const DOUBLE_MS = 500,
  DOUBLE_PX = 6;
let lastRelease = null,
  entered = false;
const openable = event => {
  // A frame's toggle opens nothing: two clicks on it open and close it.
  const at = target =>
    target?.closest?.("[data-frame-toggle]") ? undefined : target?.closest?.("[data-open]")?.dataset.open;
  return (event.target.isConnected && at(event.target)) || at(document.elementFromPoint(event.clientX, event.clientY));
};
$("canvas").addEventListener(
  "pointerup",
  event => {
    if (event.button !== 0) return;
    const path = openable(event),
      previous = lastRelease;
    lastRelease = path ? {path, scope, view, time: event.timeStamp, x: event.clientX, y: event.clientY} : null;
    if (
      !path ||
      merged.instances.get(path)?.kind !== "module" ||
      PF.fromLibrary(merged.instances.get(path)) ||
      !previous ||
      previous.path !== path ||
      previous.scope !== scope ||
      previous.view !== view ||
      event.timeStamp - previous.time > DOUBLE_MS ||
      Math.hypot(event.clientX - previous.x, event.clientY - previous.y) > DOUBLE_PX
    )
      return;
    lastRelease = null;
    entered = true;
    enter(path);
  },
  true,
);
$("canvas").addEventListener(
  "click",
  event => {
    if (!entered) return;
    entered = false;
    event.stopPropagation();
  },
  true,
);
// A release that enters nothing must not leave the next click swallowed.
$("canvas").addEventListener(
  "pointerdown",
  () => {
    entered = false;
  },
  true,
);
// A click on the paper, on nothing drawn, clears the selection.
stage.addEventListener("click", event => {
  if (event.button === 0 && (event.target === stage || event.target === $("canvas"))) clearSelection();
});
// Panning starts past a small threshold, so a press that never moves
// stays a click rather than a nudge of the sheet; the click that ends a
// pan selects nothing.
let pan = null,
  panned = false;
stage.addEventListener("contextmenu", event => event.preventDefault());
stage.addEventListener("pointerdown", event => {
  panned = false;
  if (event.button > 2 || event.pointerType === "touch") return;
  if (event.button === 1) event.preventDefault();
  pan = {
    id: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    left: stage.scrollLeft,
    top: stage.scrollTop,
    moving: false,
  };
});
stage.addEventListener("pointermove", event => {
  if (!pan || event.pointerId !== pan.id) return;
  const dx = event.clientX - pan.x,
    dy = event.clientY - pan.y;
  if (!pan.moving) {
    if (Math.hypot(dx, dy) < PAN_THRESHOLD) return;
    pan.moving = true;
    stage.classList.add("panning");
    lastRelease = null;
    try {
      stage.setPointerCapture(pan.id);
    } catch (_) {
      /* The pointer may already be gone. */
    }
  }
  stage.scrollLeft = pan.left - dx;
  stage.scrollTop = pan.top - dy;
});
function endPan(event) {
  if (!pan || (event && event.pointerId !== pan.id)) return;
  if (pan.moving) {
    stage.classList.remove("panning");
    panned = true;
  }
  pan = null;
}
stage.addEventListener(
  "click",
  event => {
    if (!panned) return;
    panned = false;
    event.stopImmediatePropagation();
    event.preventDefault();
  },
  true,
);
stage.addEventListener("pointerup", endPan);
stage.addEventListener("pointercancel", endPan);
function setFreshness(next) {
  if (PF.stable(next) === PF.stable(freshness)) return;
  freshness = next;
  renderBottomBar();
  if (view === "validation") renderCanvas();
}
refreshIndex();
PFComments.start(ctx);
PFSource.start(ctx);
// A design may declare the lens it was written for. That chooses the
// schematic's domain once, at the door; from then on the switch says.
if (!PF.initialDomains(merged, design.root).has("electrical")) domain = "fluidic";
renderTree();
renderViewChoice();
renderDetail();
renderCanvas();
if (location.protocol === "http:" || location.protocol === "https:") {
  let content = PF.stable(design);
  async function readStatus() {
    const response = await fetch(new URL("build-status.json", location.href), {cache: "no-store"});
    if (response.status === 404) return null; // Static servers and older exporters.
    if (!response.ok) throw new Error(`Build status HTTP ${response.status}`);
    if (!response.headers.get("content-type")?.includes("application/json")) return null;
    const value = await response.json();
    if (
      value.version !== 1 ||
      !["ready", "building", "failed"].includes(value.state) ||
      typeof value.revision !== "string"
    )
      throw new Error("Invalid build status");
    return value;
  }
  async function poll() {
    try {
      const before = await readStatus();
      const response = await fetch(new URL("design.json", location.href), {cache: "no-store"});
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const next = await response.json();
      if (
        next.version !== PF.IR_VERSION ||
        next.root !== design.root ||
        !["instances", "ports", "nets"].every(kind => Array.isArray(next[kind]))
      )
        throw new Error("Invalid design graph");
      const after = before ? await readStatus() : null;
      if (before && (!after || before.revision !== after.revision)) {
        setFreshness({state: "building"});
        return;
      }
      const fingerprint = PF.stable(next);
      if (fingerprint !== content && (!after || after.state === "ready")) {
        try {
          const read = await fetch(new URL("sources.json", location.href), {cache: "no-store"});
          if (read.ok) sources = await read.json();
        } catch (_) {
          /* The sheets shown stay those of the last build read. */
        }
        design = next;
        content = fingerprint;
        rememberViewport();
        refreshIndex();
        renderTree();
        renderSearch();
        resetTrace();
        renderDetail();
        renderCanvas();
      }
      setFreshness(after || {state: "ready"});
    } catch (error) {
      setFreshness({state: "unavailable", error: String(error)});
    } finally {
      setTimeout(poll, 1000);
    }
  }
  setTimeout(poll, 1000);
}

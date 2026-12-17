/* The viewer: one build of a design, read from the page it was written
 * into, and, where `pf watch` serves it, every build after.
 *
 * This module starts the page: it reads the build into the state, starts
 * each part of the page (the drawing, the browser, the toolbar and bottom
 * bar, the sidebar), and keeps the build fresh. Everything shown is drawn
 * from the state (state.ts), which only actions (actions.ts) change.
 */
import {batch, effect} from "@preact/signals";
import * as Actions from "./actions.ts";
import * as Agent from "./agent.ts";
import * as Browser from "./browser.tsx";
import * as Canvas from "./canvas.ts";
import * as PFComments from "./comments.tsx";
import * as Controls from "./controls.ts";
import * as ScopeHistory from "./history.ts";
import {ctx, offered} from "./context.ts";
import type {Built} from "./design.gen.ts";
import * as Marks from "./marks.tsx";
import * as PF from "./model.ts";
import * as PFPrint from "./print.ts";
import * as Render from "./render.ts";
import * as Shell from "./shell.ts";
import * as PFSource from "./source.tsx";
import * as Sidebar from "./sidebar.tsx";
import * as S from "./state.ts";
import * as PFUI from "./ui.ts";
import type * as Workspace from "./workspace/viewer.ts";

const {$} = PFUI;
const json = (id: string) => JSON.parse($(id).textContent || "null");
// The controls' elements are defined before anything renders one.
Controls.define();

// --- The build the page holds ----------------------------------------------------
const design: Built = json("design");
Actions.loadBuild(design, json("sources") || {}, json("previous"));
S.scope.value = design.root;
S.expanded.value = new Set([design.root]);
S.freshness.value = {state: location.protocol === "file:" ? "offline" : "checking"};
// A design may declare the lens it was written for. That chooses the
// schematic's domain once, at the door; from then on the switch says.
if (!PF.initialDomains(S.indexes.value.merged, design.root).has("electrical")) S.domain.value = "fluidic";
effect(() => {
  document.title = `${S.build.value.design.root} — Pathfinder`;
});

// --- Ctrl-click goes to the source --------------------------------------------------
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
function toSource(kind: string, id: string) {
  if (!modified || kind !== "instances") return false;
  const at = PFSource.writtenAt(ctx, id);
  if (!at) return false;
  modified = false;
  PFSource.show(ctx, at, id);
  return true;
}
// A selection goes through the drawing's control, so it is reported as
// the reader's.
ctx.select = (kind, id, net = null) => {
  if (!toSource(kind, id)) Controls.selectThing(kind, id, net);
};
ctx.pick = (kind, id) => {
  if (!toSource(kind, id)) Controls.selectThing(kind, id, null, true);
};

// --- The page's parts ------------------------------------------------------------------
Sidebar.start();
Browser.start();
Shell.start();
PFComments.start(ctx);
PFSource.start(ctx);
Canvas.install();
Controls.bindDrawing();
Controls.onFit(Canvas.fit);
Marks.start();
Agent.bridge();
Agent.relay();
ScopeHistory.start();
Render.start();

// --- Keys ----------------------------------------------------------------------------
// Esc closes the trace first, then clears the highlight.
document.addEventListener("keydown", event => {
  Canvas.forgetRelease();
  const target = event.target as Element | null;
  // Esc in the browser puts it away (its popover does), and goes no further.
  if (event.key === "Escape" && !event.defaultPrevented && !target?.matches?.("input,select,textarea")) {
    if (S.traceOpen.value) Actions.closeTrace();
    else Controls.stopFollowingThing();
  }
  if (
    event.key.toLowerCase() === "t" &&
    !event.defaultPrevented &&
    !event.repeat &&
    !event.isComposing &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.altKey &&
    !event
      .composedPath()
      .some(
        el => el instanceof HTMLElement && (el.isContentEditable || el.matches("input,select,textarea,[role=textbox]")),
      )
  ) {
    const hovered = Canvas.hoveredTrace();
    if (hovered || S.followed.value) {
      event.preventDefault();
      Actions.traceShortcut(hovered, event.shiftKey);
    }
  }
  // A slash opens the browser on its search, as in most editors.
  if (event.key === "/" && !target?.matches?.("input,select,textarea") && !event.ctrlKey && !event.metaKey) {
    event.preventDefault();
    Browser.openBrowser();
  }
});

// --- Print ---------------------------------------------------------------------------
// Printing, the browser's own command, gives the assembly in scope as a
// bench builds it: whole A3 pages with a title block, its drawings first
// and its tables after. The drawings are its Layout, drawn for the page
// and cut to what each page shows: a harness's board; a cabinet's
// mounting plate and each face of its enclosure. Anything else prints as
// the screen shows it.
let printTheme: string | null = null;
function benchOf(path: string) {
  const {merged} = S.indexes.value;
  for (let at: string | null = path; at; at = merged.instances.get(at)?.parent ?? null) {
    const one = PFPrint.entry(at);
    if (one) return one;
  }
  return null;
}
const FACE_NAMES: Record<string, string> = {
  door: "Door",
  back: "Back wall",
  left: "Left wall",
  right: "Right wall",
  top: "Top wall",
  bottom: "Bottom wall",
};
function printDrawings(one: {assembly: string; kind: string}) {
  if (!offered("layout", one.assembly)) return [];
  return Canvas.drawForPrint(one.assembly, canvas => {
    const box = (elements: SVGGraphicsElement[]) => {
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
    const cut = (title: string, elements: SVGGraphicsElement[]) => {
      // The harness is one drawing. Measure its children in the sheet's
      // coordinates so translated names and plugs are inside the page.
      const at = box(one.kind === "harness" ? [canvas] : elements);
      if (!at) return null;
      const copy = canvas.cloneNode(false) as SVGSVGElement;
      for (const child of canvas.children)
        if (child.tagName === "defs" || elements.includes(child as SVGGraphicsElement))
          copy.append(child.cloneNode(true));
      for (const name of ["id", "style", "width", "height", "aria-label", "data-following"]) copy.removeAttribute(name);
      copy.setAttribute("viewBox", at.join(" "));
      copy.setAttribute("preserveAspectRatio", "xMidYMid meet");
      copy.setAttribute("class", "print-drawing");
      return {title, svg: copy};
    };
    const drawn = [...canvas.children].filter(child => child.tagName !== "defs") as SVGGraphicsElement[];
    // A rack prints each of its views on a page: what stands within a
    // view's width is on its page, and the list of what is not placed
    // goes with the first.
    if (one.kind === "rack") {
      const sheets = drawn.filter(child => child.matches("[data-sheet]"));
      const middle = (element: SVGGraphicsElement) => {
        const b = element.getBBox();
        return b.x + b.width / 2;
      };
      return sheets
        .map((sheet, n) => {
          const b = sheet.getBBox();
          const within = drawn.filter(
            child =>
              (n === 0 && child.matches("[data-unplaced]")) ||
              ((!child.matches("[data-sheet]") || child === sheet) &&
                middle(child) >= b.x - 40 &&
                middle(child) <= b.x + b.width + 40),
          );
          return cut(sheet.querySelector("text")?.textContent || sheet.dataset.sheet || "", within);
        })
        .filter(one => one !== null);
    }
    if (one.kind !== "cabinet") return [cut("Harness layout", drawn)].filter(one => one !== null);
    const faces = drawn.filter(child => child.matches("[data-face]"));
    return [
      cut(
        "Mounting plate",
        drawn.filter(child => !faces.includes(child)),
      ),
      ...faces.map(face => cut(FACE_NAMES[face.dataset.face || ""] || face.dataset.face || "", [face])),
    ].filter(one => one !== null);
  });
}
window.addEventListener("beforeprint", () => {
  $("print")?.remove();
  const one = benchOf(S.scope.value);
  if (!one) return;
  printTheme = document.documentElement.dataset.theme || null;
  document.documentElement.dataset.theme = "light";
  const {merged} = S.indexes.value,
    root = S.build.value.design.root;
  const project = PF.aspects(merged.instances.get(root)).assembly?.name || root;
  document.body.append(PFPrint.render(one, printDrawings(one), project));
});
window.addEventListener("afterprint", () => {
  $("print")?.remove();
  if (printTheme) {
    document.documentElement.dataset.theme = printTheme;
    printTheme = null;
  }
});

// --- In a workspace --------------------------------------------------------------
// `pf develop` shows this page in a frame of its workspace, which drives it
// through `pfViewer`: what it shows, what is selected and where a thing is
// written, so a change listed there is shown here.
const viewer: Workspace.Viewer = {
  root: () => S.build.value.design.root,
  select(kind, id) {
    const {merged} = S.indexes.value;
    const owner = S.owner(merged, kind as PF.Kind, id);
    const scope = kind === "instances" ? PF.sheetOf(merged.instances.get(id)) : owner;
    batch(() => {
      if (scope && scope !== S.scope.value && merged.instances.has(scope)) Actions.enter(scope);
      if (!REPORTS_SHOWN.has(S.view.value)) Actions.setView("schematic");
      // A thing drawn in one domain only is shown in that domain's schematic.
      const domains: readonly (string | undefined)[] =
        kind === "instances"
          ? PF.instanceDomains(merged, id)
          : kind === "nets"
            ? [merged.nets.get(id)?.domain]
            : kind === "ports"
              ? [merged.ports.get(id)?.domain]
              : [];
      const drawn = domains.filter((one): one is S.Domain => one !== undefined);
      if (drawn.length && !drawn.includes(S.shownDomain.value)) Actions.setDomain(drawn[0]);
      Controls.selectThing(kind as S.SelectionKind, id, kind === "nets" ? id : null, true);
    });
  },
  reveal: on => PFComments.reveal(on),
  enter: path => Actions.enter(path),
  view: name => Actions.setView(name),
  writtenAt(path) {
    const at = PFSource.writtenAt(ctx, path);
    return at ? {file: at.file, line: at.from} : null;
  },
  instanceAt(file, line) {
    const {merged} = S.indexes.value,
      sources = S.build.value.sources;
    for (const record of merged.instances.values()) {
      if (record.kind !== "module" || !record.type) continue;
      const sheet = sources[record.type];
      const layout = sheet?.layout ? sources[sheet.layout] : undefined;
      for (const one of [sheet, layout]) {
        if (one?.file !== file) continue;
        const at = one.writes?.find(written => written.from <= line && line <= written.to);
        const path = at && `${record.path}/${at.name}`;
        if (path && merged.instances.has(path)) return path;
      }
    }
    return null;
  },
  affected: () => [...S.indexes.value.affected],
};
const REPORTS_SHOWN = new Set<S.View>(["schematic", "layout", "scene"]);
(window as Window & {pfViewer?: Workspace.Viewer}).pfViewer = viewer;

// --- A build served live -------------------------------------------------------------
if (location.protocol === "http:" || location.protocol === "https:") {
  // The page already contains a graph and its sources. Checking a revision
  // costs a few bytes even for a drawing with tens of megabytes of meshes.
  let graph = document.querySelector<HTMLMetaElement>('meta[name="pf-graph"]')?.content;
  let baseline: string | null = null;
  let staticText: string | undefined;
  type Status = S.Freshness & {revision: string; graph?: string; baseline?: string | null};
  async function readJSON(file: string) {
    const response = await fetch(new URL(file, location.href), {cache: "no-store"});
    if (!response.ok) throw new Error(`${file} HTTP ${response.status}`);
    return response.json();
  }
  // The viewer this page was assembled with. A finished build naming
  // another one wrote a page with a newer viewer: this one reloads to it.
  const viewer = document.querySelector<HTMLMetaElement>('meta[name="pf-viewer"]')?.content;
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
    return value as Status;
  }
  async function poll() {
    try {
      const before = await readStatus();
      if (viewer && before?.state === "ready" && before.viewer && before.viewer !== viewer) {
        location.reload();
        return;
      }
      if (before && before.state !== "ready") {
        Actions.setFreshness(before);
        return;
      }

      // A new comparison can arrive independently of the current drawing.
      const revision = before?.graph ?? before?.revision;
      const base = before?.baseline ?? null;
      const reload = !before || revision !== graph;
      if (!reload && base === baseline) {
        Actions.setFreshness(before);
        return;
      }

      let next = S.build.value.design;
      let sources: S.Sources | null = null;
      let raw: string | undefined;
      let bench: PFPrint.Tables | null = null;
      if (reload) {
        if (before) next = await readJSON("design.json");
        else {
          // Older static hosts have no build status. Let the browser
          // revalidate the file and skip parsing an identical response.
          const response = await fetch(new URL("design.json", location.href), {cache: "no-cache"});
          if (!response.ok) throw new Error(`HTTP ${response.status}`);
          raw = await response.text();
          if (raw === staticText) {
            Actions.setFreshness({state: "ready"});
            return;
          }
          next = JSON.parse(raw);
        }
        if (
          next.version !== PF.IR_VERSION ||
          next.root !== S.build.value.design.root ||
          ![next.instances, next.ports, next.nets].every(Array.isArray)
        )
          throw new Error("Invalid design graph");
        if (before?.graph) {
          sources = await readJSON("sources.json");
          bench = await readJSON("bench.json").catch(() => null);
        } else sources = await readJSON("sources.json").catch(() => null);
      }

      let previous = S.build.value.previous;
      if (base !== baseline) previous = base ? await readJSON("baseline.json") : null;
      // Do not mix the drawing, sources and baseline of different builds.
      if (before && (await readStatus())?.revision !== before.revision) {
        Actions.setFreshness({state: "building"});
        return;
      }
      if (reload && before?.graph) PFPrint.replaceTables(bench);
      Actions.loadBuild(next, sources, previous);
      Canvas.forgetGone(path => S.indexes.value.merged.instances.has(path));
      graph = revision;
      baseline = base;
      staticText = raw;
      Actions.setFreshness(before || {state: "ready"});
    } catch (error) {
      Actions.setFreshness({state: "unavailable", error: String(error)});
    } finally {
      setTimeout(poll, 1000);
    }
  }
  setTimeout(poll, 1000);
}

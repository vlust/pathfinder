/* Rendering: the page drawn shot by shot for `pf render`, which drives it
 * headless and keeps a picture of each.
 *
 * A shot is one view of one scope: a schematic in one domain, a layout, or
 * the 3D scene from one named camera. `plan` says which shots a scope and
 * the assemblies inside it have, from what each view offers there; `show`
 * draws one in the light theme, nothing selected or followed, fitted to the
 * drawing, and says where on the page the drawing is. What a view says
 * where it cannot draw (no WebGL, no layout yet) is part of its picture.
 */
import {batch} from "@preact/signals";
import {WHY} from "./bars.tsx";
import * as Canvas from "./canvas.ts";
import {offered} from "./context.ts";
import * as PF from "./model.ts";
import * as PFScene from "./scene.ts";
import * as S from "./state.ts";
import {$} from "./ui.ts";

/** The views a picture is taken of: the drawings, not the reports. */
const DRAWN = ["schematic", "layout", "scene"] as const;
type Drawn = (typeof DRAWN)[number];
/** One picture: a view of a scope, in a domain or from a camera. */
export interface Shot {
  scope: string;
  view: Drawn;
  domain?: S.Domain;
  camera?: PFScene.CameraName;
}
/** Where the drawing is on the page, in CSS pixels. */
interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
type Failed = {error: string};

const merged = () => S.indexes.value.merged;
/** The scope itself, then every assembly inside it, in the build's order. */
function targets(scope: string) {
  return S.build.value.design.instances
    .filter(one => one.path === scope || (PF.within(one.path, scope) && PF.aspects(one).assembly))
    .map(one => one.path);
}
/** A schematic is a module's own sheet; a library's module has none. */
function hasSheet(path: string) {
  const instance = merged().instances.get(path);
  return instance?.kind === "module" && !PF.fromLibrary(instance);
}
function shotsOf(path: string, view: Drawn): Shot[] {
  if (view === "schematic") {
    if (!hasSheet(path)) return [];
    const domains = PF.instanceDomains(merged(), path) as S.Domain[];
    return (domains.length ? domains : (["electrical"] as const)).map(domain => ({scope: path, view, domain}));
  }
  if (!offered(view, path)) return [];
  if (view === "scene") return (["front", "iso"] as const).map(camera => ({scope: path, view, camera}));
  return [{scope: path, view}];
}
/** Every assembly of the build, for a scope that is not one of its paths. */
function assemblies() {
  return S.build.value.design.instances.filter(one => PF.aspects(one).assembly).map(one => one.path);
}

/** The shots `scope` and the assemblies inside it have, of `views` (all
 * three when none is named). A view named that nothing there has is an
 * error that says why. */
export function plan({scope, views}: {scope?: string; views?: string[]}): {shots: Shot[]} | Failed {
  const root = S.build.value.design.root;
  const at = scope || root;
  if (!merged().instances.has(at)) {
    const known = assemblies();
    return {
      error: `${at} is not an instance of this design. Its root is ${root}${
        known.length ? `; its assemblies are ${known.join(", ")}` : ""
      }.`,
    };
  }
  for (const one of views || [])
    if (!(DRAWN as readonly string[]).includes(one))
      return {error: `${one} is not a view a picture is taken of; those are ${DRAWN.join(", ")}.`};
  const asked = (views?.length ? views : DRAWN) as Drawn[];
  // Each scope's pictures together, in the order of the views asked.
  const shots = targets(at).flatMap(path => asked.flatMap(view => shotsOf(path, view)));
  for (const view of views?.length ? asked : []) {
    if (shots.some(shot => shot.view === view)) continue;
    const why =
      view === "schematic"
        ? `${at} is a part or a library's module, which has no sheet of its own`
        : WHY[view] || `${S.VIEWS[view]} is not offered here`;
    return {error: `${S.VIEWS[view]} applies to nothing in ${at}: ${why}.`};
  }
  if (!shots.length) return {error: `Nothing in ${at} can be drawn: it has no sheet, no layout and no 3D scene.`};
  return {shots};
}

const frame = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
/** The drawing's region of the page: what a picture is cut to. */
export function drawing(): Rect {
  const box = document.querySelector('[data-region="drawing"]')!.getBoundingClientRect();
  return {x: box.left, y: box.top, width: box.width, height: box.height};
}
/** The drawing for `shot` has finished, as the canvas records it. */
function drawn(shot: Shot) {
  const data = $("canvas").dataset;
  return (
    !!data.render &&
    data.scope === shot.scope &&
    data.view === shot.view &&
    (shot.view !== "schematic" || data.domains === shot.domain)
  );
}

/** Draw one shot and say where the drawing is. Resolves once the view has
 * finished drawing and is fitted; never resolves where it never finishes,
 * which `pf render` times out. */
export async function show(shot: Shot): Promise<Rect | Failed> {
  if (!merged().instances.has(shot.scope)) return {error: `${shot.scope} is not an instance of this design.`};
  if (shot.view !== "schematic" && !offered(shot.view, shot.scope))
    return {error: `${S.VIEWS[shot.view]} is not offered for ${shot.scope}.`};
  batch(() => {
    S.theme.value = "light";
    S.selected.value = S.NOTHING;
    S.followed.value = null;
    S.marked.value = new Set();
    S.scope.value = shot.scope;
    if (shot.domain) S.domain.value = shot.domain;
    S.view.value = S.lastDrawing.value = shot.view;
  });
  while (!drawn(shot)) await frame();
  // A scene this browser cannot draw says nothing of the design.
  if (shot.view === "scene" && $("canvas").dataset.provider === "unavailable")
    return {error: `the 3D view of ${shot.scope} could not be drawn: ${$("view-note").textContent}`};
  if (shot.view === "scene") {
    const board = PF.aspects(merged().instances.get(shot.scope)).assembly?.kind === "board";
    PFScene.look(shot.camera || "iso", board);
    // The camera's buttons are the reader's, not the picture's; what the
    // scene leaves out is part of it.
    $("view-controls").hidden = true;
    for (const notes of document.querySelectorAll<HTMLDetailsElement>("#view-notes details")) notes.open = true;
  } else Canvas.fit();
  await frame();
  return drawing();
}

declare global {
  interface Window {
    /** What `pf render` drives the page with. */
    pfRender?: {plan: typeof plan; show: typeof show; drawing: typeof drawing};
  }
}
/** Offer the page to `pf render`. */
export function start() {
  window.pfRender = {plan, show, drawing};
}

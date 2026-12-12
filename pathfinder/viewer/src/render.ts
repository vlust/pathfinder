/* Rendering: the page drawn shot by shot for `pf render`, which drives it
 * headless and keeps a picture of each.
 *
 * A shot is one view of one scope: a schematic in one domain, a layout, or
 * the 3D scene from one named camera. `plan` says which shots a scope and
 * the assemblies inside it have, from what each view offers there; `show`
 * draws one in the light theme, nothing selected or followed, fitted to the
 * drawing, and says where on the page the drawing is. What a view says
 * where it cannot draw (no WebGL, no layout yet) is part of its picture.
 *
 * A schematic fitted whole is an overview: a sheet of a hundred parts
 * fitted into one picture has lettering nobody can read. A schematic is
 * read block by block, each a circuit to follow: a function's frame, or
 * the whole sheet of a module whose sheet names no function. Each block is
 * a shot of its own, drawn at one scale, `READABLE`, and as large as the
 * block is, which `show` says the drawing has to be.
 */
import {batch} from "@preact/signals";
import {WHY} from "./bars.tsx";
import * as Canvas from "./canvas.ts";
import {offered} from "./context.ts";
import * as PF from "./model.ts";
import * as PFScene from "./scene.ts";
import * as PFSchematic from "./schematic.ts";
import * as S from "./state.ts";
import * as PFUI from "./ui.ts";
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
  /** A block of the scope's sheet, drawn alone at a scale that reads: what
   * it is called, which its picture is named by. */
  block?: string;
  /** The function's frame the block is, by the sheet's id of it; none
   * where the block is the whole sheet. */
  frame?: string;
}
/** What a block is drawn at, in pixels to the drawing's unit: the sheet's
 * smallest lettering, 9.5 units, about 14 pixels high. */
const READABLE = 1.5;
/** The most pixels a block's picture is across or down; a block larger
 * than that at `READABLE` is drawn smaller to fit. */
const LARGEST = 8000;
/** The paper round a block, in pixels. */
const PAD = 16;
/** The least drawing the page is laid out for; narrower, its toolbar wraps
 * and its sidebar stands under the drawing. A smaller block is cut out of
 * its corner. */
const LEAST = {width: 600, height: 300};
/** Where the drawing is on the page, in CSS pixels. */
interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
type Failed = {error: string};

const merged = () => S.indexes.value.merged;
/** A schematic is a module's own sheet. */
const hasSheet = (path: string) => merged().instances.get(path)?.kind === "module";
const isAssembly = (path: string) => !!PF.aspects(merged().instances.get(path)).assembly;
/** The scope itself, then every assembly and every module with a sheet of
 * its own inside it, in the build's order. */
function targets(scope: string) {
  return S.build.value.design.instances
    .filter(one => one.path === scope || (PF.within(one.path, scope) && (isAssembly(one.path) || hasSheet(one.path))))
    .map(one => one.path);
}
/** A name as a file is called by it, as `pf render` writes it. */
const fileKey = (name: string) => name.replace(/[^\p{L}\p{N}\-_.]/gu, "_").toLowerCase();
/** The blocks of a sheet in a domain: each function framed there, or the
 * whole sheet where it frames none. Two whose files would be called alike
 * are told apart by the module whose sheet names them, then by number. */
function blocksOf(path: string, domain: S.Domain): Shot[] {
  const frames = PF.projectSchematic(merged(), path, domain).frames.filter(frame => frame.function);
  if (!frames.length) return [{scope: path, view: "schematic", domain, block: PFUI.localName(path)}];
  const taken = new Set<string>();
  return frames.map(frame => {
    const {name, host} = frame.function!;
    let block = name;
    if (taken.has(fileKey(block)) && host !== path) block = `${PFUI.localName(host)} ${name}`;
    for (let n = 2; taken.has(fileKey(block)); n++) block = `${name} ${n}`;
    taken.add(fileKey(block));
    return {scope: path, view: "schematic", domain, block, frame: frame.id};
  });
}
/** A sheet's shots in each of its domains: the sheet fitted whole, for the
 * scope and each assembly, then each of its blocks. */
function shotsOf(path: string, view: Drawn, scope: string): Shot[] {
  if (view === "schematic") {
    if (!hasSheet(path)) return [];
    const domains = PF.instanceDomains(merged(), path) as S.Domain[];
    const overview = path === scope || isAssembly(path);
    return (domains.length ? domains : (["electrical"] as const)).flatMap(domain => [
      ...(overview ? [{scope: path, view, domain}] : []),
      ...blocksOf(path, domain),
    ]);
  }
  if (!offered(view, path)) return [];
  if (view === "scene") return (["front", "iso"] as const).map(camera => ({scope: path, view, camera}));
  return [{scope: path, view}];
}
/** Every assembly of the build, for a scope that is not one of its paths. */
function assemblies() {
  return S.build.value.design.instances.filter(one => PF.aspects(one).assembly).map(one => one.path);
}

/** The shots `scope` and the assemblies and modules inside it have, of
 * `views` (all three when none is named); of one `block` alone where one is
 * named. A view named that nothing there has is an error that says why, and
 * so is a block no sheet there has, which names the blocks there are. */
export function plan({
  scope,
  views,
  block,
}: {
  scope?: string;
  views?: string[];
  block?: string;
}): {shots: Shot[]} | Failed {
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
  let shots = targets(at).flatMap(path => asked.flatMap(view => shotsOf(path, view, at)));
  if (block) {
    if (!asked.includes("schematic")) return {error: `a block is a block of a schematic; ask for --view schematic.`};
    const blocks = shots.filter(shot => shot.block);
    // By its name, in any case, or as its picture is called.
    const wanted = (one: Shot) => fileKey(one.block!) === fileKey(block);
    shots = blocks.filter(wanted);
    if (!shots.length) {
      const names = [...new Set(blocks.map(one => `${one.block} (${one.scope})`))];
      return {error: `No sheet in ${at} has a block called ${block}. Its blocks are ${names.join(", ")}.`};
    }
    return {shots};
  }
  for (const view of views?.length ? asked : []) {
    if (shots.some(shot => shot.view === view)) continue;
    const why =
      view === "schematic"
        ? `${at} is a part, which has no sheet of its own`
        : WHY[view] || `${S.VIEWS[view]} is not offered here`;
    return {error: `${S.VIEWS[view]} applies to nothing in ${at}: ${why}.`};
  }
  if (!shots.length) return {error: `Nothing in ${at} can be drawn: it has no sheet, no layout and no 3D scene.`};
  return {shots};
}

let fontsLoaded = false;
/** Load every font the page has, once, before the first shot: a sheet is
 * laid out by the width of its text, and a picture is the same whichever
 * shot comes first. Says whether text measured before has to be measured
 * again. */
async function loadFonts() {
  if (fontsLoaded) return false;
  fontsLoaded = true;
  const faces = [...document.fonts];
  if (faces.every(face => face.status === "loaded")) return false;
  await Promise.all(faces.map(face => face.load().catch(() => null)));
  PFSchematic.forgetMeasures();
  return true;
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

/** Where a drawn block is on the sheet, in the sheet's own units: its
 * function's frame, or everything drawn. Read off the drawing itself, not
 * the screen, so a block measures the same at whatever zoom it was found. */
function regionOf(shot: Shot) {
  const canvas = $("canvas") as unknown as SVGSVGElement;
  if (!shot.frame) {
    const all = canvas.getBBox();
    return {x: all.x, y: all.y, width: all.width, height: all.height};
  }
  const group = canvas.querySelector<SVGGElement>(`[data-function-id="${CSS.escape(shot.frame)}"]`);
  const frame = group?.querySelector<SVGRectElement>(".function-frame");
  const at = group?.transform.baseVal.consolidate()?.matrix;
  if (!frame || !at) return null;
  return {x: at.e, y: at.f, width: frame.width.baseVal.value, height: frame.height.baseVal.value};
}
/** A block drawn alone: its region at `READABLE`, in the view's top left
 * corner, `PAD` round it. Says the drawing it is cut from, the cut, and how
 * large the drawing has to be to hold it. */
function showBlock(shot: Shot): (Rect & {clip: Rect; wanted: {width: number; height: number}}) | Failed {
  const region = regionOf(shot);
  if (!region) return {error: `${shot.block} of ${shot.scope} is not drawn on its sheet.`};
  const scale = Math.min(
    READABLE,
    (LARGEST - 2 * PAD) / Math.max(region.width, 1),
    (LARGEST - 2 * PAD) / Math.max(region.height, 1),
  );
  Canvas.showRegion(region, scale, PAD);
  const whole = drawing(),
    stage = $("components").getBoundingClientRect();
  const clip = {
    x: stage.left,
    y: stage.top,
    width: Math.ceil(region.width * scale + 2 * PAD),
    height: Math.ceil(region.height * scale + 2 * PAD),
  };
  // The drawing round the stage, the bars a view brings, stays as wide
  // whatever the page's size.
  const room = {width: whole.width - stage.width, height: whole.height - stage.height};
  const wanted = {
    width: Math.max(LEAST.width, clip.width + Math.ceil(room.width)),
    height: Math.max(LEAST.height, clip.height + Math.ceil(room.height)),
  };
  return {...whole, clip, wanted};
}

/** Draw one shot and say where the drawing is. Resolves once the view has
 * finished drawing and is fitted; never resolves where it never finishes,
 * which `pf render` times out. A block says too where its picture is cut,
 * and how large the drawing has to be for the cut to fit. */
export async function show(shot: Shot): Promise<Rect | Failed> {
  if (!merged().instances.has(shot.scope)) return {error: `${shot.scope} is not an instance of this design.`};
  if (shot.view !== "schematic" && !offered(shot.view, shot.scope))
    return {error: `${S.VIEWS[shot.view]} is not offered for ${shot.scope}.`};
  const remeasure = await loadFonts();
  batch(() => {
    S.theme.value = "light";
    S.selected.value = S.NOTHING;
    S.followed.value = null;
    // Only where it is not already: every shot of a sheet is cut from
    // the drawing it first got, the one a reader opening it sees.
    if (S.marked.value.size) S.marked.value = new Set();
    // Every module closed that its sheet does not open, with no redraw
    // where none is: a sheet drawn again is arranged from where it was.
    if (S.openInterfaces.value.size) S.openInterfaces.value = new Set();
    if (S.opened.value.size) S.opened.value = new Map();
    S.scope.value = shot.scope;
    if (shot.domain) S.domain.value = shot.domain;
    S.view.value = S.lastDrawing.value = shot.view;
  });
  if (remeasure) void Canvas.draw();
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
  }
  // A block is read alone; the breadcrumb would stand over its corner.
  $("breadcrumb").hidden = !!shot.block;
  if (shot.block) {
    const shown = showBlock(shot);
    await frame();
    return shown;
  }
  if (shot.view !== "scene") Canvas.fit();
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

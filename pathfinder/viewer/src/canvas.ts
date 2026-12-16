/* The drawing: one view of one scope, laid on paper the reader zooms and
 * pans, or a report in its place.
 *
 * What is drawn follows from the state alone: `draw` runs inside an
 * effect over every signal a drawing reads, and a drawing finishes by
 * saying what it drew on the canvas's data attributes. The paper itself,
 * where it stands and at what zoom, is the drawing's own and is kept per
 * scope, view and domain, so coming back to a sheet returns to the part
 * of it that was being read.
 */
import {computed, effect, untracked} from "@preact/signals";
import * as Actions from "./actions.ts";
import {ctx} from "./context.ts";
import * as BomReport from "./bom-report.tsx";
import {applyMarks} from "./marks.tsx";
import * as PFLayout from "./layout.ts";
import * as PF from "./model.ts";
import * as PFScene from "./scene.ts";
import * as PFSchematic from "./schematic.ts";
import * as PFSource from "./source.tsx";
import * as S from "./state.ts";
import * as PFUI from "./ui.ts";
import * as ValidationReport from "./validation-report.tsx";

const {$} = PFUI;
const reportProviders = {bom: BomReport, source: PFSource, validation: ValidationReport};
const isReport = (name = S.view.value) => S.REPORTS.has(name);

const MIN_ZOOM = 0.1,
  MAX_ZOOM = 4,
  PAN_THRESHOLD = 4;
// Opening a sheet fits it, but not below the size at which its lettering can
// still be read: a sheet too large for that opens at this scale instead, and
// Fit remains the way to see all of it at once.
const OPEN_ZOOM = 0.4;

let refresh: (() => void) | undefined;
let generation = 0,
  zoom = 1,
  shownZoom = 1,
  settleZoom: ReturnType<typeof setTimeout> | undefined,
  lastLayout: {width: number; height: number} | null = null;
// One viewport per drawing of one scope in one domain set. A table's scroll
// and a sheet's pan answer to different gestures, so they never share a slot.
const viewports = new Map<string, {zoom: number; left: number; top: number; margins: Record<string, string>}>();
let shownViewport: string | null = null;
// Each domain's Schematic is a sheet of its own, arranged on its own, so
// each keeps its own place on the paper.
const viewportKey = () =>
  `${S.scope.value}|${S.view.value}|${S.view.value === "schematic" ? S.shownDomain.value : ""}|current`;
// What was drawn last: a switch of domain on the same sheet keeps the
// selected part where it was on the screen.
let drawn: {scope: string; view: S.View; domain: S.Domain} | null = null;
let reveal: {zoom: number; at: {x: number; y: number} | null} | null = null;
const domainMask = () => PF.DOMAINS.filter((d: S.Domain) => S.shownDomains.value.has(d)).join("+");

// Resolve the innermost mark only when a shortcut is pressed. Hovering
// alone never changes the drawing, and a redrawn sheet leaves no stale pick.
export function hoveredTrace() {
  const canvas = $("canvas");
  if (!canvas.matches(":hover")) return;
  for (const mark of [...canvas.querySelectorAll<SVGElement>(":hover")].reverse()) {
    const target = PFSchematic.traceTargets.get(mark);
    if (target?.kind === "port") return Actions.portTrace(target.net, target.pins, target.visible);
    if (target) return Actions.traceOfPick(target.kind, target.id);
    const data = mark.dataset;
    const port = data.portId && ctx.merged.ports.get(data.portId);
    if (port) return Actions.portTrace(port.net, [port.id]);
    const wire = data.flagConductor || data.conductor || data.wire || data.run || data.placed;
    if (wire && ctx.merged.conductors.has(wire)) return Actions.traceOfPick("connections", wire);
    if (data.interruption) return Actions.traceOfPick("nets", data.interruption);
    const part = data.instance || data.placed || data.onFace;
    if (part) return Actions.traceOfPick("instances", part);
  }
  const net = canvas.querySelector<SVGElement>("#board-hover")?.dataset.net;
  if (net) return Actions.traceOfPick("nets", net);
}

/** The drawing's hooks into the page, which every renderer calls back. */
export function install() {
  ctx.stale = ticket => ticket !== generation;
  ctx.redraw = () => draw();
  ctx.locate = () => {
    const frame = $("canvas").querySelector(".pick-frame");
    if (frame) centreOn(frame);
  };
  ctx.setLayout = size => {
    lastLayout = size;
    restoreViewport();
  };
  ctx.finish = (ticket, data, update) => {
    if (ticket !== generation) return;
    refresh = update;
    Object.assign($("canvas").dataset, {
      scope: S.scope.value,
      view: S.view.value,
      domains: domainMask(),
      designSnapshot: "current",
      ...data,
    });
    if (reveal) {
      const kept = reveal;
      reveal = null;
      revealSelection(kept);
    }
    showFocus();
  };
  wire();
  // A pick can arrive together with a change of sheet. In that case draw
  // just once, with the new focus, and retire the old sheet's updater.
  const sheet = computed(() => [
    S.view.value,
    S.scope.value,
    S.view.value === "schematic" && S.shownDomain.value,
    S.view.value === "schematic" && S.opened.value,
    S.view.value === "schematic" && S.openInterfaces.value,
    S.indexes.value,
    S.build.value.sources,
    isReport() && S.reportsChanged.value,
    S.view.value === "validation" && S.freshness.value,
  ]);
  let previous: unknown[] | undefined;
  effect(() => {
    const next = sheet.value;
    void [S.selected.value, S.followed.value];
    const same = next === previous;
    previous = next;
    untracked(() => {
      if (!same || !refresh) return draw();
      refresh();
      showFocus();
    });
  });
  effect(() => applyMarks($("canvas")));
}

// Keep the drawing's public state and the single selection outline in
// sync on both full renders and in-place updates.
function showFocus() {
  const canvas = $("canvas"),
    selected = S.selected.value,
    followed = S.followed.value;
  Object.assign(canvas.dataset, {
    render: String(generation),
    highlighted: String(followed?.ports.size || 0),
    snapshot: followed?.snapshot || "current",
    selected:
      selected.kind === "none" ? "" : selected.kind === "instances" ? selected.id : `${selected.kind}:${selected.id}`,
    followed: followed?.id || "",
  });
  if (!!followed !== canvas.hasAttribute("data-following")) {
    if (followed) canvas.dataset.following = "true";
    else delete canvas.dataset.following;
  }
  // Layouts may add new wires when a trace changes.
  if (S.marked.value.size) applyMarks(canvas);
  const path = selected.kind === "instances" && !$("components").hidden ? selected.id : null;
  const outline = canvas.querySelector(":scope > .picked-part");
  if (outline && path && path === S.drawnPart.value) return;
  outline?.remove();
  const target = path && partShape(path);
  S.drawnPart.value = path && target && outlinePart(target, path) ? path : null;
}

/** Draw the view from the state as it is. */
export async function draw() {
  refresh = undefined;
  const ticket = ++generation;
  const view = S.view.value,
    scope = S.scope.value,
    domain = S.shownDomain.value;
  // The sheet being left keeps where it was read, and a switch of domain on
  // the same sheet keeps the selection where it stood on the screen.
  if (viewportKey() !== shownViewport) rememberViewport();
  if (drawn && drawn.scope === scope && drawn.view === view && view === "schematic" && drawn.domain !== domain) {
    const before = drawnSelection()?.getBoundingClientRect();
    reveal = {
      zoom: shownZoom,
      at: before?.width ? {x: before.left + before.width / 2, y: before.top + before.height / 2} : null,
    };
  }
  // Cross-probe at the destination's own zoom. Only pan if the selected
  // part would be outside the drawing, leaving ordinary picks in place.
  if (
    drawn &&
    (drawn.scope !== scope || drawn.view !== view) &&
    (view === "layout" || view === "schematic") &&
    S.selected.value.kind === "instances"
  ) {
    reveal = {zoom: shownZoom, at: null};
  }
  drawn = {scope, view, domain};
  delete $("canvas").dataset.render;
  delete $("canvas").dataset.borrowed;
  const report = isReport(view),
    inSpace = view === "scene";
  $("components").hidden = report || inSpace;
  $("report").hidden = !report;
  $("scene").hidden = !inSpace;
  // What a drawing lays over itself, its controls, a note, the words under
  // the pointer, is its own: each view puts back what it has.
  for (const id of ["view-controls", "view-note", "view-notes", "view-tip"]) {
    $(id).hidden = true;
    $(id).replaceChildren();
  }
  if (report) {
    // The canvas's viewport slot is let go, so coming back restores the
    // saved drawing even if no other drawing ran in between.
    shownViewport = null;
    return reportProviders[view as "bom"].render(ctx, ticket);
  }
  if (view === "layout") return PFLayout.render(ctx, ticket);
  if (inSpace) {
    shownViewport = null;
    return PFScene.render(ctx, ticket);
  }
  await PFSchematic.render(ctx, ticket);
}

// --- The paper -------------------------------------------------------------
// A sheet stands off its edge to keep a part in place across a domain
// switch, or to stand in the middle of the view once fitted, until another
// sheet is shown or it is fitted again.
const settle = () =>
  Object.assign($("canvas").style, {marginLeft: "", marginTop: "", marginRight: "", marginBottom: ""});
// Match the exact instance. A borrowed layout can also mark every part
// of the open module as selected, and only one of those is the actual pick.
function partShape(path: string) {
  const id = CSS.escape(path);
  return $("canvas").querySelector<SVGGraphicsElement>(
    `:is([data-instance="${id}"],[data-placed="${id}"],[data-frame="${id}"],[data-part="${id}"],[data-equipment="${id}"]) > :is(.box,.frame,.junction-dot),
     .board-part[data-instance="${id}"],[data-on-face="${id}"],[data-unplaced-part="${id}"],
     [data-place="${id}"] > .boundary-hit,[data-plug="${id}"]`,
  );
}

// Draw above the artwork, even on a narrow terminal behind other parts or
// a traced wire. The frame scales with the part, its ink and tag with the screen.
function outlinePart(target: SVGGraphicsElement, path: string) {
  const canvas = $("canvas") as unknown as SVGSVGElement;
  const matrix = canvas.getScreenCTM();
  const box = target.getBoundingClientRect();
  if (!matrix || !box.width || !box.height) return false;
  const x = (box.left - matrix.e) / matrix.a,
    y = (box.top - matrix.f) / matrix.d;
  const width = box.width / matrix.a,
    height = box.height / matrix.d;
  const {svg} = PFUI;
  const layer = svg("g", {class: "picked-part", "aria-hidden": true, transform: `translate(${x} ${y})`});
  layer.append(svg("rect", {width, height, class: "pick-casing"}), svg("rect", {width, height, class: "pick-frame"}));
  const name = PFUI.short(PFUI.localName(path), 24);
  // Symbols have their own caption above the drawing. Keep it readable.
  const caption = target.parentElement?.querySelector(":scope > .node-title.caption");
  const above = caption ? (caption.getBoundingClientRect().top - box.top) / matrix.d : 0;
  const anchor = svg("g", {transform: `translate(${width / 2} ${Math.min(0, above)})`});
  const tag = svg("g", {class: "pick-tag"});
  const w = 16 + 7.5 * name.length;
  tag.append(
    svg("path", {d: `M${-w / 2},-29h${w}v21H5L0,-2L-5,-8H${-w / 2}Z`}),
    svg("text", {y: -14, "text-anchor": "middle"}, name),
  );
  anchor.append(tag);
  layer.append(anchor);
  canvas.append(layer);
  return true;
}

/** The selected part or line, where the sheet shown draws it. */
function drawnSelection(): Element | null | undefined {
  const canvas = $("canvas"),
    selected = S.selected.value;
  return selected.kind === "instances"
    ? (canvas.querySelector(`g[data-instance="${CSS.escape(selected.id)}"]`) ?? partShape(selected.id))
    : selected.kind === "connections"
      ? [...canvas.querySelectorAll<SVGGElement>("g[data-connections]")].find(one =>
          one.dataset.connections?.split(" ").includes(selected.id),
        )
      : null;
}
function revealSelection(kept: NonNullable<typeof reveal>) {
  const stage = $("components"),
    target = drawnSelection();
  if (!target) return;
  if (kept.at) {
    const at = kept.at;
    // The part's place on the screen decides where the sheet stands, not
    // where this sheet was left: whatever margins it came back with go.
    settle();
    zoom = shownZoom = kept.zoom;
    applyZoom();
    const canvas = $("canvas"),
      shift = () => {
        const box = target.getBoundingClientRect();
        return [at.x - (box.left + box.width / 2), at.y - (box.top + box.height / 2)];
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
  centreOn(target);
}
function centreOn(target: Element) {
  const stage = $("components"),
    box = target.getBoundingClientRect(),
    view = stage.getBoundingClientRect();
  stage.scrollLeft += box.left + box.width / 2 - (view.left + stage.clientWidth / 2);
  stage.scrollTop += box.top + box.height / 2 - (view.top + stage.clientHeight / 2);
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
  canvas.style.setProperty("--sheet-zoom", String(zoom));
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
function zoomTo(next: number, clientX?: number, clientY?: number, preview = false) {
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
  // Read the scroll position and bounds together. A preview scales about
  // the top left, so its far corner and the scroll needed to hold the
  // pointer are known before writing any styles.
  const left = stage.scrollLeft,
    top = stage.scrollTop;
  const scale = next / shownZoom;
  if (preview) {
    // Mark the far corner in the layout so Chromium doesn't clamp the
    // scroll to the unscaled sheet.
    Object.assign($("zoom-extent").style, {
      left: `${before.left + before.width * scale - bounds.left - stage.clientLeft + left - 1}px`,
      top: `${before.top + before.height * scale - bounds.top - stage.clientTop + top - 1}px`,
    });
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
  stage.scrollTo(left + (x - before.left) * (scale - 1), top + (y - before.top) * (scale - 1));
}
// The picture and the redrawn sheet share their top-left corner, so the
// redraw lands exactly where the picture was.
function commitZoom() {
  if (shownZoom === zoom) return applyZoom();
  const stage = $("components"),
    canvas = $("canvas");
  const before = canvas.getBoundingClientRect();
  zoom = shownZoom;
  applyZoom();
  const after = canvas.getBoundingClientRect();
  stage.scrollLeft += after.left - before.left;
  stage.scrollTop += after.top - before.top;
}
// A sheet keeps where it was left, per scope, drawing, and domain set. A
// sheet seen for the first time opens whole where it can be read whole,
// never above actual size, so the first look is all of it, not one corner.
export function rememberViewport() {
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
/** Fit the drawing to the view. */
export function fitToView(floor = MIN_ZOOM) {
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
/** Show `region` of the drawing, in its own units, at `scale` pixels to
 * the unit, `pad` pixels in from the view's top left corner: one block of a
 * sheet at a scale that reads, as `pf render` draws it. */
export function showRegion(region: {x: number; y: number}, scale: number, pad: number) {
  if (!lastLayout) return;
  const stage = $("components");
  zoom = scale;
  applyZoom();
  // Paper past the sheet's far edges, so a region there scrolls to the
  // corner as one near the sheet's origin does.
  Object.assign($("canvas").style, {
    marginLeft: `${pad}px`,
    marginTop: `${pad}px`,
    marginRight: `${stage.clientWidth}px`,
    marginBottom: `${stage.clientHeight}px`,
  });
  stage.scrollTo(region.x * scale, region.y * scale);
}
/** Fit what is shown: the paper, or the 3D scene's camera. */
export const fit = () => (S.view.value === "scene" ? PFScene.fit() : fitToView());
/** Zoom in (a factor above one) or out, about the middle of the view. */
export const zoomBy = (factor: number) =>
  S.view.value === "scene" ? PFScene.zoomBy(1 / factor) : zoomTo(shownZoom * factor);
// Drop the viewports of scopes the build no longer has.
export function forgetGone(has: (path: string) => boolean) {
  for (const key of viewports.keys()) if (!has(key.split("|")[0])) viewports.delete(key);
}

/** Draw a layout of another scope for print, from the same state, then the
 * view again as it was. */
export function drawForPrint<T>(assembly: string, cut: (canvas: SVGSVGElement) => T): T {
  rememberViewport();
  const hidden = $("components").hidden;
  const printing = Object.create(ctx, {
    scope: {value: assembly},
    view: {value: "layout"},
    selected: {value: S.NOTHING},
    finish: {value: () => {}},
  });
  $("components").hidden = false;
  try {
    PFLayout.render(printing, ++generation);
    return cut($("canvas") as unknown as SVGSVGElement);
  } finally {
    $("components").hidden = hidden;
    shownViewport = null;
    draw();
  }
}

// --- Gestures --------------------------------------------------------------
// A double click on a module or an assembly, anything drawn with
// data-open, enters it. The pair of clicks is recognised here rather than
// taken from the browser: the first click can replace the element the
// reader pressed. Two releases count as a double click when they come
// close together in time and place on the same module and drawing. The
// click that follows an entering release is swallowed, so it does not
// also select something in the drawing just opened.
const DOUBLE_MS = 500,
  DOUBLE_PX = 6;
let lastRelease: {path: string; scope: string; view: S.View; time: number; x: number; y: number} | null = null,
  entered = false;
/** A key pressed between two clicks makes them two clicks. */
export const forgetRelease = () => {
  lastRelease = null;
};
function wire() {
  const stage = $("components"),
    canvas = $("canvas");
  $("report").addEventListener("scroll", () => {
    if (isReport()) Object.assign(Actions.reportState(), {top: $("report").scrollTop, left: $("report").scrollLeft});
  });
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
  const openable = (event: PointerEvent) => {
    // A frame's toggle opens nothing: two clicks on it open and close it.
    const at = (target: EventTarget | null) => {
      const element = target as Element | null;
      return element?.closest?.("[data-frame-toggle]")
        ? undefined
        : (element?.closest?.("[data-open]") as HTMLElement | null)?.dataset.open;
    };
    return (
      ((event.target as Node).isConnected && at(event.target)) ||
      at(document.elementFromPoint(event.clientX, event.clientY))
    );
  };
  canvas.addEventListener(
    "pointerup",
    event => {
      if (event.button !== 0) return;
      const path = openable(event),
        previous = lastRelease,
        {merged} = S.indexes.value;
      lastRelease = path
        ? {path, scope: S.scope.value, view: S.view.value, time: event.timeStamp, x: event.clientX, y: event.clientY}
        : null;
      if (
        !path ||
        merged.instances.get(path)?.kind !== "module" ||
        !previous ||
        previous.path !== path ||
        previous.scope !== S.scope.value ||
        previous.view !== S.view.value ||
        event.timeStamp - previous.time > DOUBLE_MS ||
        Math.hypot(event.clientX - previous.x, event.clientY - previous.y) > DOUBLE_PX
      )
        return;
      lastRelease = null;
      entered = true;
      Actions.enter(path);
    },
    true,
  );
  canvas.addEventListener(
    "click",
    event => {
      if (!entered) return;
      entered = false;
      event.stopPropagation();
    },
    true,
  );
  // A release that enters nothing must not leave the next click swallowed.
  canvas.addEventListener(
    "pointerdown",
    () => {
      entered = false;
    },
    true,
  );
  // A click on the paper, on nothing drawn, clears the selection.
  stage.addEventListener("click", event => {
    if (event.button === 0 && (event.target === stage || event.target === canvas)) Actions.clearSelection();
  });
  // The drawing is browsed the way any graphical canvas is: the wheel zooms
  // about the pointer, and a drag with any button pans. Panning starts past
  // a small threshold, so a press that never moves stays a click; the click
  // that ends a pan selects nothing.
  let pan: {id: number; x: number; y: number; left: number; top: number; moving: boolean} | null = null,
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
    stage.scrollTo(pan.left - dx, pan.top - dy);
  });
  const endPan = (event?: PointerEvent) => {
    if (!pan || (event && event.pointerId !== pan.id)) return;
    if (pan.moving) {
      stage.classList.remove("panning");
      panned = true;
    }
    pan = null;
  };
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
}

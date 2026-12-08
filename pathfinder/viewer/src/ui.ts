/* Shared DOM and SVG helpers for the viewer's panels.
 *
 * Nothing here knows about the design. These are the small building blocks the
 * canvas, the loom, and the inspector all use, kept in one place so a panel is
 * about its own subject rather than about creating elements.
 */
import * as PF from "./model.ts";
import type {DrawnWord, Region, Stroke, ViewDef} from "./model.ts";
// What an element shows as its text: a number is written as text, and null
// leaves it empty.
export type Content = string | number | null;
// An element of the page the viewer's markup always has.
const $ = (id: string): HTMLElement => document.getElementById(id)!;
const el = <K extends keyof HTMLElementTagNameMap>(
  tag: K,
  text?: Content,
  className?: string | null,
): HTMLElementTagNameMap[K] => {
  const element = document.createElement(tag);
  if (text !== undefined) element.textContent = text === null ? null : String(text);
  if (className) element.className = className;
  return element;
};
function button(text: Content | undefined, action: (event: MouseEvent) => void, className = "link"): HTMLButtonElement {
  const item = el("button", text, className);
  item.type = "button";
  item.addEventListener("click", action);
  return item;
}
// The pictures a control can be, drawn as the toolbar's are: strokes on a
// 16-unit square.
const ICONS = {
  back: "M7 3.5 2.5 8 7 12.5M2.5 8h11",
  code: "M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5M9 3 7 13",
  // A plate with rails across it: where a part is built.
  layout: "M2.5 2.5h11v11h-11ZM2.5 6.5h11M2.5 10h11M6 6.5V10",
  comment: "M2.5 3h11v7.5H8L5 13v-2.5H2.5Z",
  editor: "M9.5 2.5h4v4M13.5 2.5l-6 6M11.5 9.5v4h-9v-9h4",
  clear: "M4 4l8 8M12 4l-8 8",
  plus: "M8 3.5v9M3.5 8h9",
  // A module drawn open in place, or closed again, as the toolbar's
  // Expand all and Collapse all draw it.
  expand: "M4 6 8 2.5 12 6M4 10l4 3.5 4-3.5",
  collapse: "M4 2.5 8 6l4-3.5M4 13.5 8 10l4 3.5",
  // How fresh the build is: in step, building, not answering, or saved.
  ready: "M3.5 8.5l3 3 6-6.5",
  building: "M13 8a5 5 0 0 1-8.5 3.5M3 8a5 5 0 0 1 8.5-3.5M11.5 2v2.5H9M4.5 14v-2.5H7",
  unavailable: "M8 2.5a5.5 5.5 0 1 1 0 11a5.5 5.5 0 1 1 0-11ZM4.1 4.1l7.8 7.8",
  saved: "M4 2.5h5l3 3v8H4ZM9 2.5v3h3",
  // The drawing's own: zoom, fit the whole in view, and open in the drawing.
  zoomIn: "M3.5 8h9M8 3.5v9",
  zoomOut: "M3.5 8h9",
  fit: "M2.5 6V2.5H6M10 2.5h3.5V6M13.5 10v3.5H10M6 13.5H2.5V10",
  enter: "M7 2.5h6.5v11H7M2.5 8h7M7 5.5 9.5 8 7 10.5",
  // A mark set on things to be seen together.
  mark: "M8 2.5 13.5 8 8 13.5 2.5 8Z",
};
// The pictures a control can be.
export type IconName = keyof typeof ICONS;
// What a check found, as a mark beside its word, so an outcome reads at a
// glance without its colour: a cross failed, a warning wants information,
// a tick passed, a bar did not apply.
const MARKS = {
  fail: "M8 2.5a5.5 5.5 0 1 1 0 11a5.5 5.5 0 1 1 0-11ZM6 6l4 4M10 6l-4 4",
  insufficient: "M8 2.5 13.75 13H2.25ZM8 6.5v3M8 11v.5",
  pass: "M3.5 8.5l3 3 6-6.5",
  "not-applicable": "M8 2.5a5.5 5.5 0 1 1 0 11a5.5 5.5 0 1 1 0-11ZM5.5 8h5",
};
// Either table by any name, for a name that may be neither.
const ICON_PATHS: Readonly<Record<string, string>> = ICONS,
  MARK_PATHS: Readonly<Record<string, string>> = MARKS;
// A picture on its own, for a word or a count beside it to name.
function picture(name: string, className?: string): SVGSVGElement | Text {
  const d = ICON_PATHS[name] || MARK_PATHS[name];
  if (!d) return document.createTextNode("");
  const drawn = svg("svg", {viewBox: "0 0 16 16", "aria-hidden": "true", class: className});
  drawn.appendChild(svg("path", {d}));
  return drawn;
}
const mark = (outcome: string): SVGSVGElement | Text =>
  MARK_PATHS[outcome] ? picture(outcome, "outcome-mark") : document.createTextNode("");
// A control that is a picture, named for a reader who cannot see it; any
// `text` is shown beside it, as a count.
function icon(
  name: IconName,
  label: string,
  action: (event: MouseEvent) => void,
  className = "",
  text?: Content,
): HTMLButtonElement {
  const item = button(undefined, action, `icon ${className}`.trim());
  item.setAttribute("aria-label", label);
  item.title = label;
  const picture = svg("svg", {viewBox: "0 0 16 16", "aria-hidden": "true"});
  picture.appendChild(svg("path", {d: ICONS[name]}));
  item.appendChild(picture);
  if (text !== undefined) item.appendChild(el("span", text));
  return item;
}
// An SVG element's attributes, each written as text.
export type Attrs = Readonly<Record<string, string | number | boolean | null | undefined>>;
function svg<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Attrs = {}, text?: Content): SVGElementTagNameMap[K] {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, String(value));
  if (text !== undefined) node.textContent = text === null ? null : String(text);
  return node;
}
// Anything clickable in a drawing is reachable from the keyboard too: a
// port, a wire, and a run of harness are all buttons that happen to be
// shaped like the hardware they stand for.
function activate(node: Element & GlobalEventHandlers, action: () => void) {
  node.setAttribute("tabindex", "0");
  node.setAttribute("role", "button");
  node.addEventListener("click", action);
  node.addEventListener("keydown", (e: KeyboardEvent) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      action();
    }
  });
}
const short = (value: string, n = 42) => (value.length > n ? `${value.slice(0, n - 1)}…` : value);
// A split always has a last piece.
const localName = (path: string): string => String(path).split("/").at(-1)!;
const quantity = (value: unknown): string =>
  value && typeof value === "object" && "value" in value
    ? `${value.value} ${("unit" in value && value.unit) || ""}`.trim()
    : "";
// A domain by its name, from the table of words.
const domainLabel = (domain: string) => PF.words(domain).name;
const round = (value: number) => String(Math.round(value * 100) / 100);
function wrapText(text: string, limit: number): string[] {
  const lines: string[] = [];
  for (const word of text.split(/\s+/)) {
    if (lines.length && lines.at(-1)!.length + word.length + 1 <= limit) lines[lines.length - 1] += ` ${word}`;
    else lines.push(word);
  }
  return lines;
}
// An orthogonal route turns its corners on a small arc instead of a mitre.
// The arc is clamped to half of either leg, so a short jog stays a jog and
// never overshoots into a loop, and collinear points pass straight through.
function roundedPath(points: readonly {x: number; y: number}[], radius = 8): string {
  const pts = points.filter((p, i) => !i || p.x !== points[i - 1].x || p.y !== points[i - 1].y);
  if (!pts.length) return "";
  let d = `M${round(pts[0].x)},${round(pts[0].y)}`;
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1],
      b = pts[i],
      c = pts[i + 1];
    if (!c) {
      d += ` L${round(b.x)},${round(b.y)}`;
      break;
    }
    const inLen = Math.hypot(b.x - a.x, b.y - a.y),
      outLen = Math.hypot(c.x - b.x, c.y - b.y);
    const cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
    const r = Math.min(radius, inLen / 2, outLen / 2);
    if (!cross || r < 0.5) {
      d += ` L${round(b.x)},${round(b.y)}`;
      continue;
    }
    const p = {x: b.x - ((b.x - a.x) / inLen) * r, y: b.y - ((b.y - a.y) / inLen) * r};
    const q = {x: b.x + ((c.x - b.x) / outLen) * r, y: b.y + ((c.y - b.y) / outLen) * r};
    d += ` L${round(p.x)},${round(p.y)} Q${round(b.x)},${round(b.y)} ${round(q.x)},${round(q.y)}`;
  }
  return d;
}
// Laying out a sheet is the slow part of drawing it, and the layout depends
// only on the graph handed to ELK. Selecting, following a node, or the
// first click of a double-click redraw the sheet without changing that
// graph, so they reuse the layout instead of waiting on it again. A drawing
// decorates the layout it is given, so every caller gets its own copy.
function cachedLayout<G, L>(elk: {layout(graph: G): Promise<L>}, limit = 16): (graph: G) => Promise<L> {
  const cache = new Map<string, Promise<L>>();
  return graph => {
    const key = JSON.stringify(graph);
    let pending = cache.get(key);
    if (pending) cache.delete(key);
    else {
      pending = elk.layout(graph);
      pending.catch(() => cache.delete(key));
    }
    cache.set(key, pending);
    if (cache.size > limit) cache.delete(cache.keys().next().value!);
    return pending.then(layout => structuredClone(layout));
  };
}
// A region of the library explorer whose size is the reader's (the
// viewer's edges are the resizable groups of edges.ts): dragging its edge
// sets a length on the document, kept between selections and reloads under
// `key`. The new length is `size()` plus the pointer's travel along the axis
// (times `sign`), within what `limits` says the room allows.
const stored = (key: string) => {
  try {
    return Number(localStorage.getItem(key)) || 0;
  } catch (_) {
    return 0;
  }
};
export interface Sizing {
  // Where the length is kept between selections and reloads.
  key: string;
  // The custom property the length is set on.
  property: string;
  axis: "x" | "y";
  // The region's length now.
  size: () => number;
  // The least and the most the room allows.
  limits: () => readonly [number, number];
  sign?: number;
}
function sizeBy(handle: HTMLElement, {key, property, axis, size, limits, sign = 1}: Sizing) {
  const apply = (value: number) => {
    const [low, high] = limits();
    const next = Math.round(Math.min(Math.max(value, low), Math.max(low, high)));
    document.documentElement.style.setProperty(property, `${next}px`);
    return next;
  };
  handle.addEventListener("pointerdown", event => {
    if (event.button !== 0) return;
    event.preventDefault();
    const start = axis === "x" ? event.clientX : event.clientY,
      from = size();
    let last = from;
    handle.setPointerCapture(event.pointerId);
    handle.classList.add("dragging");
    const move = (moved: PointerEvent) => {
      last = apply(from + sign * ((axis === "x" ? moved.clientX : moved.clientY) - start));
    };
    const end = () => {
      handle.removeEventListener("pointermove", move);
      handle.classList.remove("dragging");
      try {
        localStorage.setItem(key, String(last));
      } catch (_) {
        /* Storage is optional. */
      }
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end, {once: true});
    handle.addEventListener("pointercancel", end, {once: true});
  });
  // A length kept from a wider window is brought inside this one.
  if (stored(key)) apply(stored(key));
}
// A drawing the reader frames inside a window of fixed size, as the
// sidebar's picture of a part and the trace's drawing are: the wheel
// zooms about the pointer, a drag with any button pans, and `fit` shows
// the whole drawing again. Zoomed all the way out the drawing is whole;
// zoomed in, a fortieth of it fills the window; `zoom` zooms about the
// window's middle. `show` frames the drawing
// just put in the window: whole when it is a different drawing, as it was
// framed when `key` says it is the same one redrawn. `changed` is told
// each time the framing changes.
// A view box, `[x, y, width, height]`.
export type ViewBox = [number, number, number, number];
export interface Framing {
  show(next: unknown, size: ViewBox): void;
  fit(): void;
  zoom(factor: number): void;
  clear(): void;
}
function framed(frame: HTMLElement, changed: () => void = () => {}): Framing {
  let key: unknown = null,
    box: ViewBox | null = null,
    whole: ViewBox | null = null;
  const canvas = () => frame.querySelector("svg");
  const to = (next: ViewBox) => {
    box = next;
    canvas()?.setAttribute("viewBox", next.join(" "));
    changed();
  };
  // The point of the drawing under a point of the screen.
  const under = (svg: SVGSVGElement, x: number, y: number) => {
    const point = svg.createSVGPoint();
    point.x = x;
    point.y = y;
    return point.matrixTransform(svg.getScreenCTM()!.inverse());
  };
  // Zooming holds the point under the pointer still.
  frame.addEventListener(
    "wheel",
    event => {
      const svg = canvas();
      if (!svg || !box || !event.deltaY) return;
      event.preventDefault();
      const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? frame.clientHeight : 1;
      const [x, y, w, h] = box,
        [, , W] = whole!;
      const width = Math.min(W, Math.max(W / 40, w * Math.exp(event.deltaY * unit * 0.0015)));
      if (width >= W) return to([...whole!]);
      const scale = width / w,
        at = under(svg, event.clientX, event.clientY);
      to([at.x - (at.x - x) * scale, at.y - (at.y - y) * scale, width, h * scale]);
    },
    {passive: false},
  );
  // A drag moves the drawing with the pointer, with any button, as on the
  // sheet. It becomes a drag only once the pointer has moved, so a click
  // on a port stays a click.
  frame.addEventListener("contextmenu", event => event.preventDefault());
  frame.addEventListener("pointerdown", event => {
    const svg = canvas();
    if (event.button > 2 || !svg || !box) return;
    if (event.button === 1) event.preventDefault();
    const start = {x: event.clientX, y: event.clientY, box: [...box], scale: svg.getScreenCTM()!.a};
    let dragging = false;
    const move = (moved: PointerEvent) => {
      if (!dragging) {
        if (Math.hypot(moved.clientX - start.x, moved.clientY - start.y) < 4) return;
        dragging = true;
        frame.setPointerCapture(event.pointerId);
        frame.classList.add("panning");
      }
      const [x, y, w, h] = start.box;
      to([x - (moved.clientX - start.x) / start.scale, y - (moved.clientY - start.y) / start.scale, w, h]);
    };
    const end = () => {
      frame.removeEventListener("pointermove", move);
      frame.classList.remove("panning");
    };
    frame.addEventListener("pointermove", move);
    frame.addEventListener("pointerup", end, {once: true});
    frame.addEventListener("pointercancel", end, {once: true});
  });
  return {
    show(next, size) {
      const same = next === key && box;
      key = next;
      whole = size;
      // `same` is the box itself where it is the same drawing.
      to(same || [...size]);
    },
    fit() {
      if (whole) to([...whole]);
    },
    // Zoom about the middle of the window, as a toolbar's buttons do.
    zoom(factor) {
      if (!box) return;
      const [x, y, w, h] = box,
        [, , W] = whole!;
      const width = Math.min(W, Math.max(W / 40, w * factor));
      if (width >= W) return to([...whole!]);
      const height = (h * width) / w;
      to([x + (w - width) / 2, y + (h - height) / 2, width, height]);
    },
    clear() {
      key = box = whole = null;
    },
  };
}
const OUTCOMES: Readonly<Record<string, string>> = {
  pass: "Pass",
  fail: "Fail",
  insufficient: "Insufficient information",
  "not-applicable": "Not applicable",
};
const STATES: Readonly<Record<string, string>> = {added: "+", removed: "−", changed: "~"};
// A mark explains itself where it is drawn, in its hover text, rather than
// in a key elsewhere: what a comparison found about a thing, in words.
const CHANGES: Readonly<Record<string, string>> = {
  added: "Added since the previous build",
  removed: "Removed since the previous build",
  changed: "Changed since the previous build",
};
const said = (...lines: (string | null | undefined | false)[]) => lines.filter(Boolean).join("\n");
// Registration marks on a card's four corners, as the test tooling marks
// what stands apart from the sheet it lies on.
const ticks = (width: number, height: number, size = 10) =>
  [
    `M0,${size} V0 H${size}`,
    `M${width - size},0 H${width} V${size}`,
    `M${width},${height - size} V${height} H${width - size}`,
    `M${size},${height} H0 V${height - size}`,
  ].join(" ");
// A symbol's art, as every drawing paints it: its paths, a fill of its
// own colour where it has one, an LED's light, and its words, a pin's
// name and number where the drawing places them. A word reading upward
// is turned; a bar over part of a name is drawn over those letters.
const BASELINE: Record<NonNullable<DrawnWord["valign"]>, string> = {
  top: "hanging",
  middle: "central",
  bottom: "alphabetic",
};
function paint(
  def: {draw: readonly Stroke[]; text?: readonly DrawnWord[]},
  target: Element,
  classes = "",
  attrs: Attrs = {},
): SVGGElement {
  const art = svg("g", {...attrs, class: `symbol ${classes}`});
  for (const stroke of def.draw) {
    const own = /^#[0-9a-f]{6}$/.test(stroke.fill || "");
    art.appendChild(
      svg("path", {
        d: stroke.d,
        class: own ? "fill-colour" : stroke.fill && stroke.fill !== "none" ? `fill-${stroke.fill}` : "",
        ...(own ? {style: `--fill:${stroke.fill}`} : {}),
      }),
    );
  }
  for (const word of def.text || []) {
    const [x, y] = word.at;
    const text = svg("text", {
      x,
      y,
      "font-size": word.size,
      "text-anchor": word.align || "middle",
      "dominant-baseline": (word.valign && BASELINE[word.valign]) || "central",
      class: `symbol-text symbol-${word.kind || "text"}`,
      ...(word.angle === 90 ? {transform: `rotate(-90 ${x} ${y})`} : {}),
    });
    let at = 0;
    for (const [from, to] of [...(word.bars || [])].sort((a, b) => a[0] - b[0])) {
      if (from > at) text.appendChild(svg("tspan", {}, word.text.slice(at, from)));
      text.appendChild(svg("tspan", {class: "symbol-bar"}, word.text.slice(from, to)));
      at = to;
    }
    if (at < word.text.length) text.appendChild(svg("tspan", {}, word.text.slice(at)));
    art.appendChild(text);
  }
  target.appendChild(art);
  return art;
}
// A physical view, as every drawing paints it: its art, its landmarks,
// and a region per port with its label. `each(region)` says how a region
// is shown: null leaves it out, a function finishes its shape (classes,
// what clicking it does) before it is placed.
// How a region of a view is shown: left out, or finished before it is placed.
export type RegionFinish = ((shape: SVGElement) => void) | null | undefined;
function paintView(view: ViewDef, canvas: Element, each: (region: Region) => RegionFinish = () => () => {}): void {
  for (const stroke of view.draw)
    canvas.appendChild(
      svg("path", {
        d: stroke.d,
        class: `view-art ${stroke.fill && stroke.fill !== "none" ? `fill-${stroke.fill}` : ""}`,
      }),
    );
  const size = Math.min(view.width, view.height);
  for (const landmark of view.landmarks || []) {
    const [x, y] = landmark.at,
      tick = size * 0.06;
    canvas.appendChild(
      svg("path", {
        d: `M ${x - tick} ${y} L ${x + tick} ${y} M ${x} ${y - tick} L ${x} ${y + tick}`,
        class: "landmark",
      }),
    );
  }
  for (const region of view.regions || []) {
    const finish = each(region);
    if (!finish) continue;
    const shape =
      region.shape === "circle"
        ? svg("circle", {cx: region.cx, cy: region.cy, r: region.r})
        : svg("rect", {x: region.x, y: region.y, width: region.width, height: region.height});
    shape.setAttribute("class", "pin-region");
    shape.dataset.port = region.port;
    shape.dataset.region = region.id;
    finish(shape);
    canvas.appendChild(shape);
    const at =
      region.shape === "circle" ? [region.cx, region.cy] : [region.x + region.width / 2, region.y + region.height / 2];
    const room = region.shape === "circle" ? region.r : Math.min(region.width, region.height) / 2;
    canvas.appendChild(
      svg("text", {x: at[0], y: at[1], class: "region-label", "font-size": room * 0.9}, region.label || region.id),
    );
  }
}

export {
  $,
  el,
  ICONS,
  MARKS,
  button,
  icon,
  picture,
  mark,
  svg,
  activate,
  short,
  localName,
  quantity,
  domainLabel,
  round,
  wrapText,
  roundedPath,
  cachedLayout,
  sizeBy,
  framed,
  OUTCOMES,
  STATES,
  CHANGES,
  said,
  ticks,
  paint,
  paintView,
};

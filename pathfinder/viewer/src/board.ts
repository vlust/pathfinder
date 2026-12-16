/* The board sheet: a printed circuit board as it is laid out, to scale.
 *
 * What is drawn is what pf-board read back from the KiCad file, already in
 * board coordinates: the outline, each copper layer's pads, tracks, vias and
 * poured zones, and the parts' silkscreen, fabrication drawing and
 * courtyard. Nothing is placed or routed here, and no net is matched by
 * name: every pad, track, via and zone already names the node of the design
 * it is, and every footprint the instance.
 *
 * A part is named as the sheet names it, by its path below the board
 * (`LOX-P/R1`): `pcb` renumbers KiCad's references, so they say nothing a
 * reader of the sheet knows. Silkscreen is what will be printed, so its text
 * stays KiCad's.
 *
 * The board is read from one side at a time. From the front, the front
 * copper lies on top and the back shows through it, stepped back; from the
 * back the board is turned over, mirrored as a board in the hand is, and
 * the back copper is on top. Silkscreen, fabrication and courtyard are
 * drawn for the side being read only, as only that side's are seen.
 *
 * A board is browsed by geometry, not by element: a click or a hover asks
 * what lies under the pointer, nearest side first ([`hit`]), so a 0.2 mm
 * track is as easy to point at as a pad. A pad, a track, a via or a zone
 * follows its node, and a part selects its instance, through the shell's
 * own state, so the same node and the same part light up in every view.
 */
import type {
  BoardFootprint,
  BoardLayout,
  BoardSide,
  Drawn,
  Drill,
  Finding,
  Graphic,
  Pad,
  Track,
  Via,
  Zone,
} from "./design.gen.ts";
import * as PF from "./model.ts";
import type {Selection} from "./state.ts";
import * as PFUI from "./ui.ts";
// Drawing units per millimetre: at the viewer's largest zoom a millimetre
// is 80 px, enough to read a pad of a 0.4 mm pitch.
const SCALE = 20;
// Paper around the board, in mm: room for its caption above it.
const MARGIN = 7;

// --- What the board is: pure, and tested without a browser ---------------

/** A point of the board, `[x, y]` in mm, y down. */
type Point = [number, number];
/** A box as `[x0, y0, x1, y1]`. */
type Box = [number, number, number, number];
type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;
/** What the file draws, whatever it is drawn on: a line, an arc, a circle,
 * a polygon, a curve or a text. */
type Shape = DistributiveOmit<Drawn, "width" | "fill">;
type Arc = Extract<Shape, {shape: "arc"}>;
/** Text the file draws. */
type Lettering = Extract<Graphic, {shape: "text"}>;
/** A pad's copper as a shape: where it is, its size, its turn and its form. */
type PadShape = DistributiveOmit<Pad, "number" | "kind" | "layers" | "plated" | "net" | "port" | "node" | "drill">;
/** Where a box stands on the board, turned. */
type Placement = Pick<Pad, "at" | "size" | "rotation">;
/** What a copper layer is to a reader. */
type CopperRole =
  | {role: "front"; inner?: undefined}
  | {role: "back"; inner?: undefined}
  | {role: "inner"; inner: number};
/** A layer a reader can switch on and off. */
type LayerSwitch = {key: string; label: string} & (
  | ({kind: "copper"} & CopperRole)
  | {kind: "silkscreen" | "fabrication" | "courtyard" | "names" | "ratsnest"; role?: undefined; inner?: undefined}
);

const within = (path: string, scope: string) => path === scope || path.startsWith(`${scope}/`);
// A part as the sheet names it: its path below the board. A footprint
// that is no instance (a logo, a hole placed in KiCad) has no name.
function partName(board: BoardLayout, footprint: BoardFootprint): string | null {
  const path = footprint.instance;
  if (!path) return null;
  return path.startsWith(`${board.assembly}/`) ? path.slice(board.assembly.length + 1) : path;
}
// What a copper layer is to a reader: the front, the back, or one of the
// inner layers between, counted from the front.
function copperRole(board: BoardLayout, name: string): CopperRole {
  const at = board.copper.indexOf(name);
  if (at === 0) return {role: "front"};
  if (at === board.copper.length - 1) return {role: "back"};
  return {role: "inner", inner: at - 1};
}
// The copper layers from the one farthest from the reader to the nearest:
// the order they are drawn in, each over the one before.
const stack = (board: BoardLayout, side: BoardSide) =>
  side === "back" ? [...board.copper] : [...board.copper].reverse();
// How far a copper layer is from the side being read: 0 for the nearest.
const depth = (board: BoardLayout, side: BoardSide, layer: string) => {
  const at = board.copper.indexOf(layer);
  return at < 0 ? Infinity : side === "back" ? board.copper.length - 1 - at : at;
};
// The layer of a kind on a side, by the file's own declaration.
const layerOf = (board: BoardLayout, kind: string, side: BoardSide) =>
  board.layers.find(one => one.kind === kind && one.side === side)?.name;

// Every layer a reader can switch, in the order the card lists them.
function switches(board: BoardLayout): LayerSwitch[] {
  return [
    ...board.copper.map(name => ({key: name, kind: "copper" as const, label: name, ...copperRole(board, name)})),
    {key: "silkscreen", kind: "silkscreen", label: "Silkscreen"},
    {key: "fabrication", kind: "fabrication", label: "Fabrication"},
    {key: "courtyard", kind: "courtyard", label: "Courtyard"},
    {key: "names", kind: "names", label: "Part names"},
    {key: "ratsnest", kind: "ratsnest", label: "Ratsnest"},
  ];
}
// What is shown at first: the outer copper, any inner layer that carries
// tracks and no pour, the parts' drawings and names, and the connections
// copper does not make yet. An inner plane is one sheet of copper across
// the board: shown at once, it would lie under everything and say only
// that it is there, so it waits to be asked for.
function defaults(board: BoardLayout): Set<string> {
  const shown = new Set([board.copper[0], board.copper.at(-1)!, "fabrication", "names", "ratsnest"]);
  for (const name of board.copper.slice(1, -1)) {
    const routed = board.tracks.some(track => track.layer === name);
    const poured = board.zones.some(zone => !zone.keepout && zone.fills.some(fill => fill.layer === name));
    if (routed && !poured) shown.add(name);
  }
  return shown;
}

// An arc by its three points, as points along it, in either sense: the
// way that passes through `mid`.
function arcPoints(
  {start, mid, end, centre, radius}: Pick<Arc, "start" | "mid" | "end" | "centre" | "radius">,
  step = Math.PI / 24,
): Point[] {
  const angle = ([x, y]: Point) => Math.atan2(y - centre[1], x - centre[0]);
  const a0 = angle(start),
    am = angle(mid),
    a1 = angle(end);
  const turn = (a: number) => ((a % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  // Counter-clockwise in these coordinates when mid is met first that way.
  let span = turn(a1 - a0);
  if (turn(am - a0) > span) span -= 2 * Math.PI;
  const n = Math.max(2, Math.ceil(Math.abs(span) / step));
  return Array.from({length: n + 1}, (_, i) => {
    const a = a0 + (span * i) / n;
    return [centre[0] + radius * Math.cos(a), centre[1] + radius * Math.sin(a)];
  });
}
// A shape's points, for its extent and for pointing at it: a line's two
// ends, an arc's points along it, a circle's four extremes.
function shapePoints(shape: Shape): Point[] {
  switch (shape.shape) {
    case "line":
      return [shape.start, shape.end];
    case "arc":
      return arcPoints(shape);
    case "circle":
      return [
        [-1, 0],
        [1, 0],
        [0, -1],
        [0, 1],
      ].map(([dx, dy]): Point => [shape.centre[0] + dx * shape.radius, shape.centre[1] + dy * shape.radius]);
    case "polygon":
      return shape.points;
    case "curve":
      return shape.points;
    default:
      return [];
  }
}
// A point of a pad's own frame, in the board's. A pad turns
// counter-clockwise as seen from the front, which with y down is the
// other way round from the screen's sense.
function padToBoard(pad: Placement, [u, v]: Point): Point {
  const a = (pad.rotation * Math.PI) / 180,
    c = Math.cos(a),
    s = Math.sin(a);
  return [pad.at[0] + u * c + v * s, pad.at[1] - u * s + v * c];
}
function boardToPad(pad: Placement, [x, y]: Point): Point {
  const a = (pad.rotation * Math.PI) / 180,
    c = Math.cos(a),
    s = Math.sin(a);
  const dx = x - pad.at[0],
    dy = y - pad.at[1];
  return [dx * c - dy * s, dx * s + dy * c];
}
// A pad's copper as a polygon in its own frame, for the shapes a rectangle
// with rounded corners does not draw.
function padPolygon(pad: PadShape): Point[] {
  const [w, h] = pad.size,
    a = w / 2,
    b = h / 2;
  if (pad.shape === "trapezoid") {
    const [d0, d1] = pad.delta;
    const left = (h + d0 / 2) / 2,
      right = (h - d0 / 2) / 2,
      top = (w - d1 / 2) / 2,
      bottom = (w + d1 / 2) / 2;
    return [
      [-top, -left],
      [top, -right],
      [bottom, right],
      [-bottom, left],
    ];
  }
  if (pad.shape === "chamfered") {
    const cut = pad.chamfer * Math.min(w, h),
      corners = pad.corners,
      has = (corner: string) => corners.includes(corner);
    const corner = (name: string, [x, y]: Point, [dx, dy]: Point): Point[] =>
      has(name)
        ? [
            [x + dx * cut, y],
            [x, y + dy * cut],
          ]
        : [[x, y]];
    return [
      ...corner("top_left", [-a, -b], [1, 1]).reverse(),
      ...corner("top_right", [a, -b], [-1, 1]),
      ...corner("bottom_right", [a, b], [-1, -1]).reverse(),
      ...corner("bottom_left", [-a, b], [1, -1]),
    ];
  }
  return [
    [-a, -b],
    [a, -b],
    [a, b],
    [-a, b],
  ];
}
// The corners of the box around a pad's copper, in the board's frame.
function padCorners(pad: Placement): Point[] {
  const [w, h] = pad.size;
  return (
    [
      [-w / 2, -h / 2],
      [w / 2, -h / 2],
      [w / 2, h / 2],
      [-w / 2, h / 2],
    ] as Point[]
  ).map(point => padToBoard(pad, point));
}
// Whether a point is on a pad's copper, within `tolerance` mm.
function onPad(pad: Pad, point: Point, tolerance = 0): boolean {
  const [u, v] = boardToPad(pad, point),
    [w, h] = pad.size;
  if (pad.shape === "circle") return Math.hypot(u, v) <= w / 2 + tolerance;
  if (pad.shape === "oval") {
    const r = Math.min(w, h) / 2,
      along = Math.max(0, (w > h ? Math.abs(u) : Math.abs(v)) - (Math.max(w, h) / 2 - r));
    return Math.hypot(along, w > h ? v : u) <= r + tolerance;
  }
  if (pad.shape === "custom" && pad.primitives.some(one => one.shape === "polygon" && inside(one.points, point)))
    return true;
  return Math.abs(u) <= w / 2 + tolerance && Math.abs(v) <= h / 2 + tolerance;
}
// The distance from a point to a segment.
function toSegment([px, py]: Point, [ax, ay]: Point, [bx, by]: Point): number {
  const dx = bx - ax,
    dy = by - ay,
    length = dx * dx + dy * dy;
  const t = length ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / length)) : 0;
  return Math.hypot(px - ax - t * dx, py - ay - t * dy);
}
// Whether a point is inside a ring, by the even-odd rule: a zone's fill
// joins its holes to its outside by slits, which this reads as holes.
function inside(points: readonly Point[], [x, y]: Point): boolean {
  let odd = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const [xi, yi] = points[i],
      [xj, yj] = points[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) odd = !odd;
  }
  return odd;
}
const boxOf = (points: readonly (readonly number[])[]): Box =>
  points.reduce<Box>(
    ([x0, y0, x1, y1], [x, y]) => [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)],
    [Infinity, Infinity, -Infinity, -Infinity],
  );
const inBox = ([x0, y0, x1, y1]: Box, [x, y]: Point, margin = 0) =>
  x >= x0 - margin && x <= x1 + margin && y >= y0 - margin && y <= y1 + margin;

// The board made ready to draw and to point at: each piece of copper with
// the node it is, each part with its name and the box it stands in, and
// the extent of the sheet. Made once per board read.
function prepare(board: BoardLayout) {
  const nodeOfNet = new Map(board.nets.map(net => [net.name, net.node]));
  const node = (net: string | undefined): string | null => (net ? (nodeOfNet.get(net) ?? null) : null);
  const parts = board.footprints.map((footprint, index) => {
    const drawn = footprint.graphics.filter(
      one =>
        one.shape !== "text" &&
        ["courtyard", "fabrication"].includes(board.layers.find(layer => layer.name === one.layer)?.kind ?? ""),
    );
    const points = [...footprint.pads.flatMap(padCorners), ...drawn.flatMap(shapePoints)];
    const box: Box = points.length
      ? boxOf(points)
      : [footprint.at[0] - 0.5, footprint.at[1] - 0.5, footprint.at[0] + 0.5, footprint.at[1] + 0.5];
    return {index, footprint, name: partName(board, footprint), box, side: footprint.side};
  });
  const pads = parts.flatMap(part =>
    part.footprint.pads.map(pad => ({
      pad,
      part,
      copper: pad.layers.filter(layer => board.copper.includes(layer)),
      node: pad.node ?? node(pad.net),
    })),
  );
  const tracks = board.tracks.map(track => ({
    track,
    node: node(track.net),
    // A track is a line or an arc; a line is its two ends.
    points: track.shape === "line" ? [track.start, track.end] : shapePoints(track),
  }));
  const vias = board.vias.map(via => {
    const [first, last] = via.layers.map(layer => board.copper.indexOf(layer));
    return {via, node: node(via.net), copper: board.copper.slice(Math.min(first, last), Math.max(first, last) + 1)};
  });
  const fills = board.zones
    .filter(zone => !zone.keepout)
    .flatMap(zone =>
      zone.fills.map(fill => ({
        zone,
        layer: fill.layer,
        points: fill.points,
        box: boxOf(fill.points),
        node: node(zone.net),
      })),
    );
  const outline = board.outline.filter(one => !one.hole).flatMap(one => one.points);
  const extent = boxOf(
    outline.length
      ? outline
      : [
          ...parts.flatMap(part => [part.box.slice(0, 2), part.box.slice(2)]),
          ...tracks.flatMap(one => one.points),
          ...vias.map(one => one.via.at),
        ],
  );
  if (!Number.isFinite(extent[0])) extent.splice(0, 4, 0, 0, 10, 10);
  return {board, parts, pads, tracks, vias, fills, extent};
}
/** A board made ready to draw and to point at. */
type BoardModel = ReturnType<typeof prepare>;
/** A part on the board: its footprint, its name and its box. */
type PartEntry = BoardModel["parts"][number];
/** A pad with the part it is on, its copper layers and its node. */
type PadEntry = BoardModel["pads"][number];

/** What lies under a point of the board: copper with the node it is on,
 * or a part. */
type Found =
  | {
      kind: "pad";
      node: string | null;
      port?: string;
      instance?: string;
      layer: string | undefined;
      pad: Pad;
      part: PartEntry;
    }
  | {kind: "via"; node: string | null; via: Via}
  | {kind: "track"; node: string | null; layer: string; track: Track}
  | {kind: "zone"; node: string | null; layer: string; zone: Zone}
  | {kind: "part"; instance: string; part: PartEntry};

/** How the reader is looking at a board: from which side, and which
 * layers are shown. */
interface BoardView {
  side: BoardSide;
  shown: Set<string>;
}
/** What makes a pad more than copper where it is drawn to be pressed. */
type PadControl = (element: SVGElement, one: PadEntry) => void;

/** What the board view reads of the shell. The viewer hands it the whole
 * context; the library explorer, a part's footprint as one scope. */
export interface BoardContext {
  readonly scope: string;
  readonly merged: Pick<PF.Index, "ports" | "nodes" | "netNode">;
  readonly current: {readonly findings?: readonly Finding[]};
  readonly selected: Selection;
  /** Whether a part is lit as selected beyond the selection itself: the
   * open module's, where the board is its parent's layout. */
  selects?(path: string): boolean;
  readonly highlight: {readonly nets: Iterable<string>; readonly ports: ReadonlySet<string>};
  setLayout(size: {width: number; height: number}): void;
  finish(ticket: number, data?: Record<string, string | undefined>, refresh?: () => void): void;
  redraw(): void;
  pick(kind: "instances", id: string): void;
  clearSelection(): void;
  followNet(net: string): void;
  netLabel(net: string): string;
}
/** The board the Layout shows for a scope, or why there is none. */
export interface BoardChoice {
  board?: BoardLayout | null;
  availability?: string;
  reason?: string;
}

// What lies under a point of the board, in mm: the copper nearest the side
// being read on a layer that is shown, else the part the point is on, else
// nothing. Copper on one layer is ranked pad, via, track, zone, so a pad
// in a plane is the pad. `tolerance` is how far, in mm, a thin thing may
// be missed by and still be pointed at.
function hit(
  model: BoardModel,
  point: Point,
  {shown, side = "front", tolerance = 0}: {shown: ReadonlySet<string>; side?: BoardSide; tolerance?: number},
): Found | null {
  const {board} = model;
  const seen = (layer: string) => shown.has(layer);
  const near = (layers: string[]) => Math.min(...layers.filter(seen).map(layer => depth(board, side, layer)));
  // Asserted, not inferred: `consider` sets it, which narrowing does not see.
  let best = null as {rank: number; at: number; found: Found} | null;
  const consider = (rank: number, at: number, found: Found) => {
    if (!Number.isFinite(at)) return;
    if (!best || at < best.at || (at === best.at && rank < best.rank)) best = {rank, at, found};
  };
  for (const one of model.pads)
    if (one.copper.some(seen) && onPad(one.pad, point, tolerance))
      consider(0, near(one.copper), {
        kind: "pad",
        node: one.node,
        port: one.pad.port,
        instance: one.part.footprint.instance,
        layer: one.copper.filter(seen).sort((a, b) => depth(board, side, a) - depth(board, side, b))[0],
        pad: one.pad,
        part: one.part,
      });
  for (const one of model.vias)
    if (
      one.copper.some(seen) &&
      Math.hypot(point[0] - one.via.at[0], point[1] - one.via.at[1]) <= one.via.diameter / 2 + tolerance
    )
      consider(1, near(one.copper), {kind: "via", node: one.node, via: one.via});
  for (const one of model.tracks) {
    if (!seen(one.track.layer)) continue;
    const reach = one.track.width / 2 + tolerance;
    for (let i = 1; i < one.points.length; i++)
      if (toSegment(point, one.points[i - 1], one.points[i]) <= reach) {
        consider(2, depth(board, side, one.track.layer), {
          kind: "track",
          node: one.node,
          layer: one.track.layer,
          track: one.track,
        });
        break;
      }
  }
  for (const one of model.fills)
    if (seen(one.layer) && inBox(one.box, point) && inside(one.points, point))
      consider(3, depth(board, side, one.layer), {kind: "zone", node: one.node, layer: one.layer, zone: one.zone});
  if (best) return best.found;
  // A part is pointed at anywhere in its box, the smallest box first, its
  // own side first.
  const parts = model.parts
    .filter(part => part.footprint.instance && inBox(part.box, point, tolerance))
    .sort(
      (a, b) =>
        (a.side === side ? 0 : 1) - (b.side === side ? 0 : 1) ||
        (a.box[2] - a.box[0]) * (a.box[3] - a.box[1]) - (b.box[2] - b.box[0]) * (b.box[3] - b.box[1]),
    );
  // Only an instance's part is pointed at.
  return parts.length ? {kind: "part", instance: parts[0].footprint.instance!, part: parts[0]} : null;
}

// The parts the selection marks: the part selected, every part of a
// module selected, or the part whose port is selected. Selecting the board
// itself marks none of them: that is the sheet being read.
function selectedParts(board: BoardLayout, selected: Selection, idx?: Pick<PF.Index, "ports"> | null): Set<number> {
  const marked = new Set<number>();
  if (selected.kind === "instances" && selected.id !== board.assembly && within(selected.id, board.assembly)) {
    board.footprints.forEach((footprint, n) => {
      if (footprint.instance && within(footprint.instance, selected.id)) marked.add(n);
    });
  } else if (selected.kind === "ports") {
    const owner = idx?.ports.get(selected.id)?.instance;
    board.footprints.forEach((footprint, n) => {
      if (owner && footprint.instance === owner) marked.add(n);
    });
  }
  return marked;
}
// What a thing under the pointer is, in words: what it is, the part and
// port where it is a pad, and the node it is on.
function describe(
  found: Found | null,
  {
    netLabel = net => net,
    nodeNet = () => null,
    portName = port => port,
  }: {
    netLabel?: (net: string) => string;
    nodeNet?: (node: string) => string | null;
    portName?: (port: string) => string | undefined;
  } = {},
): {title: string | null; lines: string[]} | null {
  if (!found) return null;
  const net = found.kind !== "part" && found.node ? nodeNet(found.node) : null;
  const node = found.kind !== "part" && found.node ? (net ? netLabel(net) : found.node) : "no node";
  if (found.kind === "part") {
    const footprint = found.part.footprint;
    return {
      title: found.part.name,
      lines: [[footprint.value, footprint.library.split(":").at(-1)].filter(Boolean).join(" · ")],
    };
  }
  if (found.kind === "pad") {
    const port = found.port ? portName(found.port) : found.pad.number ? `pad ${found.pad.number}` : "pad";
    return {
      title: node,
      lines: [`${found.part.name || found.part.footprint.reference} · ${port}`, found.layer || ""].filter(Boolean),
    };
  }
  if (found.kind === "via") return {title: node, lines: [`Via · ${found.via.diameter} / ${found.via.drill} mm`]};
  if (found.kind === "track") return {title: node, lines: [`Track · ${found.layer} · ${found.track.width} mm`]};
  return {title: node, lines: [`Zone${found.zone.name ? ` ${found.zone.name}` : ""} · ${found.layer}`]};
}

// --- Drawing ---------------------------------------------------------------

const n = (value: number) => String(Math.round(value * 1000) / 1000);
const pt = ([x, y]: readonly number[]) => `${n(x)},${n(y)}`;
const ring = (points: readonly (readonly number[])[]) => `M${points.map(pt).join("L")}Z`;
// A shape as an SVG path, in mm: what the board's frame matrix places.
function pathOf(shape: Shape): string {
  switch (shape.shape) {
    case "line":
      return `M${pt(shape.start)}L${pt(shape.end)}`;
    case "arc":
      return `M${arcPoints(shape).map(pt).join("L")}`;
    case "circle": {
      const [x, y] = shape.centre,
        r = shape.radius;
      return `M${n(x - r)},${n(y)}a${n(r)},${n(r)} 0 1 0 ${n(2 * r)},0a${n(r)},${n(r)} 0 1 0 ${n(-2 * r)},0Z`;
    }
    case "polygon":
      return ring(shape.points);
    case "curve": {
      const [a, b, c, d] = shape.points;
      return `M${pt(a)}C${pt(b)} ${pt(c)} ${pt(d)}`;
    }
    default:
      return "";
  }
}
// A pad's copper as one path, in the board's frame.
function padPath(pad: PadShape): string {
  const [w, h] = pad.size;
  if (pad.shape === "circle") return pathOf({shape: "circle", centre: pad.at, radius: w / 2});
  if (pad.shape === "custom")
    return [
      pad.anchor === "circle"
        ? pathOf({shape: "circle", centre: pad.at, radius: w / 2})
        : ring(padPolygon({...pad, shape: "rect"}).map(point => padToBoard(pad, point))),
      ...pad.primitives.map(pathOf),
    ].join("");
  if (["trapezoid", "chamfered"].includes(pad.shape)) return ring(padPolygon(pad).map(point => padToBoard(pad, point)));
  // A rectangle, rounded at its corners by its ratio, or wholly at its
  // ends for an oval.
  const r = pad.shape === "oval" ? Math.min(w, h) / 2 : pad.shape === "roundrect" ? pad.ratio * Math.min(w, h) : 0;
  if (r <= 0) return ring(padPolygon(pad).map(point => padToBoard(pad, point)));
  const a = w / 2,
    b = h / 2,
    p = (point: Point) => pt(padToBoard(pad, point));
  // The outline runs clockwise on the screen whatever the pad's angle,
  // since a turn keeps the sense of travel; so does each corner.
  const arc = (to: Point) => `A${n(r)},${n(r)} 0 0 1 ${p(to)}`;
  return (
    `M${p([-a + r, -b])}L${p([a - r, -b])}${arc([a, -b + r])}L${p([a, b - r])}${arc([a - r, b])}` +
    `L${p([-a + r, b])}${arc([-a, b - r])}L${p([-a, -b + r])}${arc([-a + r, -b])}Z`
  );
}
// A hole: round, or a slot turned with its pad.
function holePath(drill: Drill, rotation = 0): string {
  const [w, h] = drill.size;
  if (drill.shape !== "slot" || Math.abs(w - h) < 1e-6)
    return pathOf({shape: "circle", centre: drill.at, radius: Math.min(w, h) / 2});
  return padPath({shape: "oval", at: drill.at, size: [w, h], rotation});
}

// The board as it is laid out, in mm, into `mm`: the body, the copper of
// the shown layers from the farthest to the nearest, the vias and every
// hole, the parts' own drawings on the side being read, and the edge. The
// main view draws a whole board with it, and the sidebar a board or one
// part, so a pad looks the same wherever it is.
// `pad(element, one)` makes a pad more than copper
// where it is drawn to be pressed. `lettering` false leaves the silkscreen's
// text out.
function paint(
  mm: Element,
  model: BoardModel,
  {
    side,
    shown,
    pad = null,
    lettering = true,
  }: {
    side: BoardSide;
    shown: ReadonlySet<string>;
    pad?: PadControl | null;
    lettering?: boolean;
  },
) {
  const {svg} = PFUI,
    board = model.board;
  // The body: the outline with its holes, on the paper.
  const outline = board.outline.map(one => ring(one.points)).join("");
  if (outline) mm.appendChild(svg("path", {d: outline, class: "board-body", "fill-rule": "evenodd"}));

  // Copper, the farthest layer first.
  const order = stack(board, side).filter(layer => shown.has(layer));
  const nearest = order.at(-1);
  for (const layer of order) {
    const {role, inner} = copperRole(board, layer);
    const group = svg("g", {
      class: `board-cu ${role} ${role === "inner" ? `inner-${inner % 2}` : ""} ${layer === nearest ? "near" : "far"}`,
      "data-layer": layer,
    });
    // Zones under the tracks, quiet, one path per node.
    for (const one of model.fills.filter(fill => fill.layer === layer))
      group.appendChild(
        svg("path", {
          d: ring(one.points),
          class: "fill",
          "fill-rule": "evenodd",
          ...(one.node ? {"data-node": one.node} : {}),
        }),
      );
    // Tracks: one path per node and width.
    const runs = new Map<string, {node: string | null; width: number; d: string[]}>();
    for (const one of model.tracks.filter(track => track.track.layer === layer)) {
      const key = `${one.node || ""}|${one.track.width}`;
      let run = runs.get(key);
      if (!run) runs.set(key, (run = {node: one.node, width: one.track.width, d: []}));
      run.d.push(`M${one.points.map(pt).join("L")}`);
    }
    for (const run of runs.values())
      group.appendChild(
        svg("path", {
          d: run.d.join(""),
          "stroke-width": run.width,
          class: "track",
          ...(run.node ? {"data-node": run.node} : {}),
        }),
      );
    // A pad is drawn on the nearest shown layer it is on, once.
    for (const one of model.pads) {
      const on = one.copper
        .filter(name => shown.has(name))
        .sort((a, b) => depth(board, side, a) - depth(board, side, b))[0];
      if (on !== layer) continue;
      const element = svg("path", {
        d: padPath(one.pad),
        class: "pad",
        ...(one.pad.port ? {"data-port": one.pad.port} : {}),
        ...(one.node ? {"data-node": one.node} : {}),
      });
      pad?.(element, one);
      group.appendChild(element);
    }
    mm.appendChild(group);
  }
  // Vias over the copper, each where one of its layers is shown, and every
  // hole through the board, which shows the paper.
  const vias = svg("g", {class: "board-vias"});
  for (const one of model.vias) {
    if (!one.copper.some(layer => shown.has(layer))) continue;
    vias.appendChild(
      svg("circle", {
        cx: one.via.at[0],
        cy: one.via.at[1],
        r: one.via.diameter / 2,
        class: "via",
        ...(one.node ? {"data-node": one.node} : {}),
      }),
    );
  }
  const holes = [
    ...model.vias.map(one => pathOf({shape: "circle", centre: one.via.at, radius: one.via.drill / 2})),
    ...model.pads.flatMap(one => (one.pad.drill ? [holePath(one.pad.drill, one.pad.rotation)] : [])),
  ];
  if (holes.length) vias.appendChild(svg("path", {d: holes.join(""), class: "board-hole"}));
  mm.appendChild(vias);

  // The parts' own drawings, on the side being read.
  const drawings: [string, string][] = [
    ["silkscreen", "board-silk"],
    ["fabrication", "board-fab"],
    ["courtyard", "board-courtyard"],
  ];
  for (const [kind, className] of drawings) {
    const layer = layerOf(board, kind, side);
    if (!shown.has(kind) || !layer) continue;
    const group = svg("g", {class: className, "data-layer": layer});
    const strokes: Graphic[] = [],
      fills: Graphic[] = [];
    const own = board.footprints.flatMap(footprint => footprint.graphics.filter(one => one.layer === layer));
    const all = [...board.graphics.filter(one => one.layer === layer), ...own];
    // A footprint's text is kept upright, as KiCad prints it.
    const upright = new Set<Graphic>(own);
    for (const one of all) {
      // Text on the fabrication drawing is KiCad's reference, which the
      // part names say better; silkscreen text is what is printed.
      if (one.shape === "text") {
        if (kind === "silkscreen" && lettering) group.appendChild(text(svg, upright.has(one) ? readable(one) : one));
        continue;
      }
      (one.fill ? fills : strokes).push(one);
    }
    // Silkscreen is drawn as wide as it is printed; a drawing's lines are
    // hairlines, as on a sheet.
    const widths = new Map<number, string[]>();
    for (const one of strokes) {
      const width = kind === "silkscreen" ? one.width : 0;
      let d = widths.get(width);
      if (!d) widths.set(width, (d = []));
      d.push(pathOf(one));
    }
    for (const [width, d] of widths)
      group.appendChild(
        svg("path", {
          d: d.join(""),
          class: width ? "stroke" : "stroke hairline",
          ...(width ? {"stroke-width": width} : {}),
        }),
      );
    if (fills.length) group.appendChild(svg("path", {d: fills.map(pathOf).join(""), class: "solid"}));
    mm.appendChild(group);
  }
  // The edge, a hairline over everything on the board.
  if (outline) mm.appendChild(svg("path", {d: outline, class: "board-edge"}));
}

// How the reader is looking at each board: which side, and which layers.
// It is the reader's and is kept nowhere: a reload shows the defaults.
const views = new Map<string, BoardView>();
function viewOf(board: BoardLayout): BoardView {
  let view = views.get(board.assembly);
  if (!view) views.set(board.assembly, (view = {side: "front", shown: defaults(board)}));
  return view;
}
const models = new WeakMap<BoardLayout, BoardModel>();
const modelOf = (board: BoardLayout): BoardModel => {
  let model = models.get(board);
  if (!model) models.set(board, (model = prepare(board)));
  return model;
};

// What the pointer and the keys act on: the board drawn last.
let drawn: {ctx: BoardContext; model: BoardModel; view: BoardView; board: BoardLayout} | null = null;

function render(ctx: BoardContext, ticket: number, chosen: BoardChoice) {
  const {$, svg} = PFUI;
  const canvas = $("canvas");
  canvas.replaceChildren();
  drawn = null;
  hideTip();
  if (!chosen.board) return missing(ctx, ticket, chosen);
  const board = chosen.board,
    model = modelOf(board),
    view = viewOf(board),
    side = view.side;
  const shown = view.shown,
    back = side === "back";
  const [x0, y0, x1, y1] = model.extent;
  const width = (x1 - x0 + 2 * MARGIN) * SCALE,
    height = (y1 - y0 + 2 * MARGIN) * SCALE;
  canvas.setAttribute("aria-label", `Board layout of ${ctx.scope}, seen from the ${side}`);
  ctx.setLayout({width, height});
  // The board's frame: mm in, drawing units out, mirrored from the back.
  const frame = back
    ? [-SCALE, 0, 0, SCALE, (x1 + MARGIN) * SCALE, (MARGIN - y0) * SCALE]
    : [SCALE, 0, 0, SCALE, (MARGIN - x0) * SCALE, (MARGIN - y0) * SCALE];
  const place = ([x, y]: Point) => [frame[0] * x + frame[4], frame[3] * y + frame[5]];
  const idx = ctx.merged;
  const namesByPart = new Map<number, SVGGElement>();
  const sheet = svg("g", {class: `board-sheet ${back ? "from-back" : ""}`, "data-board": board.assembly});
  const mm = svg("g", {id: "board-mm", transform: `matrix(${frame.join(" ")})`});
  sheet.appendChild(mm);
  paint(mm, model, {side, shown});
  const copper = [...mm.querySelectorAll<SVGElement>("[data-node],[data-port]")];
  // What copper has yet to join: a dashed line between the two pads, in
  // the ink of what needs a look.
  if (shown.has("ratsnest") && board.ratsnest?.length)
    mm.appendChild(
      svg("path", {class: "board-ratsnest", d: board.ratsnest.map(one => `M${pt(one.from)}L${pt(one.to)}`).join("")}),
    );
  // Copper joining two nodes, outlined in fault.
  const shorted = new Set<string | undefined>((board.shorts || []).flatMap(one => one.ports));
  if (shorted.size)
    mm.appendChild(
      svg("path", {
        class: "board-short",
        d: model.pads
          .filter(one => shorted.has(one.pad.port))
          .map(one => padPath(one.pad))
          .join(""),
      }),
    );
  // The selection, in white: each marked part's frame and its pads.
  const marks = svg("g", {class: "board-marks"});
  let litPorts: ReadonlySet<string> | undefined;
  const refresh = () => {
    const trace = ctx.highlight;
    if (trace.ports !== litPorts) {
      litPorts = trace.ports;
      const nodes = PF.followedNodes(idx, trace);
      for (const item of copper) {
        const {node, port} = item.dataset;
        item.classList.toggle("on-trace", !!((node && nodes.has(node)) || (port && trace.ports.has(port))));
      }
    }
    const marked = selectedParts(board, ctx.selected, idx);
    board.footprints.forEach((footprint, n) => {
      if (footprint.instance && ctx.selects?.(footprint.instance)) marked.add(n);
    });
    const selectedPort = ctx.selected.kind === "ports" ? ctx.selected.id : null;

    for (const [index, group] of namesByPart) group.classList.toggle("selected", marked.has(index));
    marks.replaceChildren();
    for (const part of model.parts) {
      if (!marked.has(part.index)) continue;
      const [a, b, c, d] = part.box;
      marks.appendChild(svg("rect", {x: a, y: b, width: c - a, height: d - b, class: "board-mark"}));
      marks.appendChild(svg("path", {d: part.footprint.pads.map(padPath).join(""), class: "board-mark pads"}));
    }
    if (selectedPort) {
      const one = model.pads.find(pad => pad.pad.port === selectedPort);
      if (one) marks.appendChild(svg("path", {d: padPath(one.pad), class: "board-mark port"}));
    }
  };
  mm.appendChild(marks);
  mm.appendChild(svg("g", {class: "board-hover", id: "board-hover"}));

  // Part names, upright from either side, in drawing units: each its
  // path below the board, along the part's longer side, and as large as
  // the part leaves room for.
  if (shown.has("names")) {
    const names = svg("g", {class: "board-names"});
    for (const part of model.parts) {
      // A part has a name exactly when it is an instance.
      const instance = part.footprint.instance;
      if (!part.name || !instance) continue;
      const [a, b, c, d] = part.box,
        w = c - a,
        h = d - b;
      const upright = h > w * 1.15;
      const along = upright ? h : w,
        across = upright ? w : h;
      const size = Math.max(0.3, Math.min(1.5, across * 0.42, (along * 1.1) / (0.6 * part.name.length)));
      const [x, y] = place([(a + c) / 2, (b + d) / 2]);
      const group = svg("g", {
        class: `board-part ${part.side === side ? "near" : "far"}`,
        "data-instance": instance,
        tabindex: "0",
        role: "button",
        "aria-label": `${part.name} · ${part.footprint.value}`,
      });
      group.appendChild(
        svg(
          "text",
          {
            x: n(x),
            y: n(y),
            "font-size": n(size * SCALE),
            class: "board-name",
            ...(upright ? {transform: `rotate(-90 ${n(x)} ${n(y)})`} : {}),
          },
          part.name,
        ),
      );
      group.addEventListener("keydown", event => {
        if (event.key !== "Enter" && event.key !== " ") return;
        event.preventDefault();
        ctx.pick("instances", instance);
      });
      namesByPart.set(part.index, group);
      names.appendChild(group);
    }
    sheet.appendChild(names);
  }
  // The caption over the board's top edge: what it is, its size, its stack.
  const [cx, cy] = [(MARGIN + (x1 - x0) / 2) * SCALE, (MARGIN - 2.2) * SCALE];
  const caption = [
    PFUI.localName(board.assembly),
    `${n(x1 - x0)} × ${n(y1 - y0)} mm`,
    `${board.copper.length} copper layers`,
    `${n(board.thickness)} mm thick`,
    back ? "seen from the back" : "seen from the front",
  ];
  // As large as fits over the board, never larger than a reading size.
  const said = caption.join(" · "),
    size = Math.min(1.5, (0.92 * (x1 - x0)) / (0.62 * said.length));
  sheet.appendChild(
    svg(
      "text",
      {x: n(cx), y: n(cy), class: "board-caption", "text-anchor": "middle", "font-size": n(size * SCALE)},
      said,
    ),
  );
  refresh();
  canvas.appendChild(sheet);

  drawn = {ctx, model, view, board};
  controls(ctx, board, view);
  ctx.finish(
    ticket,
    {
      view: "layout",
      provider: "board",
      availability: chosen.availability,
      side,
      layers: [...shown].join(" "),
    },
    refresh,
  );
}

// Text turned so it reads from the bottom or the right edge of the side
// it is on, as KiCad keeps a footprint's text upright: turned past a
// quarter, it is turned half round and its alignment swapped.
function readable(one: Lettering): Lettering {
  const seen = (((one.mirror ? -one.rotation : one.rotation) % 360) + 360) % 360;
  if (seen <= 90 || seen > 270) return one;
  const swap: Record<string, string | undefined> = {left: "right", right: "left", top: "bottom", bottom: "top"};
  return {
    ...one,
    rotation: one.rotation + 180,
    horizontal: swap[one.horizontal] || one.horizontal,
    vertical: swap[one.vertical] || one.vertical,
  };
}
// Silkscreen text as KiCad will print it, set in the mono face: its
// anchor, its angle, and mirrored where it is read through the board.
function text(svg: typeof PFUI.svg, one: Lettering) {
  const size = one.height * 1.4;
  const anchors: Record<string, string | undefined> = {left: "start", center: "middle", right: "end"};
  const baselines: Record<string, string | undefined> = {top: "hanging", center: "central", bottom: "alphabetic"};
  const anchor = anchors[one.horizontal] || "middle";
  const baseline = baselines[one.vertical] || "central";
  const [x, y] = one.at;
  const turn = `rotate(${n(-one.rotation)} ${n(x)} ${n(y)})${one.mirror ? ` translate(${n(2 * x)} 0) scale(-1 1)` : ""}`;
  return svg(
    "text",
    {
      x: n(x),
      y: n(y),
      "font-size": n(size),
      "text-anchor": anchor,
      "dominant-baseline": baseline,
      transform: turn,
      class: "board-text",
    },
    one.text,
  );
}

// A board the sheet describes and nobody has laid out yet: the view says
// so, and how one is made.
function missing(ctx: BoardContext, ticket: number, chosen: BoardChoice) {
  const {$, el} = PFUI;
  $("canvas").setAttribute("aria-label", `No layout of ${ctx.scope}`);
  ctx.setLayout({width: 400, height: 250});
  const note = $("view-note");
  const finding = (ctx.current.findings || []).find(
    one => one.check === "board-layout" && one.subjects.includes(ctx.scope),
  );
  const commands = el("dl", undefined, "view-note-steps");
  for (const [command, does] of [
    ["pf zen", "writes the board's Zener package beside its sheet"],
    ["pcb layout", "makes the KiCad board from that package, to place and route"],
  ])
    commands.append(el("dt", command), el("dd", does));
  note.replaceChildren(el("h2", "No layout yet"), el("p", finding?.message || chosen.reason), commands);
  note.hidden = false;
  ctx.finish(ticket, {view: "layout", provider: "board", availability: "unavailable"});
}

// The card over the drawing's corner: which side is read, and which
// layers are shown, each with the ink it is drawn in.
function controls(ctx: BoardContext, board: BoardLayout, view: BoardView) {
  const {$, el, button} = PFUI;
  const card = $("view-controls");
  const active = document.activeElement;
  // What holds the focus in the card is one of its buttons.
  const focused = card.contains(active) ? (active as HTMLElement).dataset.boardControl : null;
  const sides = el("div", undefined, "view-controls-switch");
  sides.setAttribute("role", "group");
  sides.setAttribute("aria-label", "Side");
  for (const side of ["front", "back"] as const) {
    const choice = button(side === "front" ? "Front" : "Back", () => turn(ctx, view, side), "view-controls-choice");
    choice.dataset.boardControl = `side:${side}`;
    choice.setAttribute("aria-pressed", String(view.side === side));
    choice.title = side === "front" ? "Read the board from the front" : "Turn the board over and read it from the back";
    sides.appendChild(choice);
  }
  const list = el("div", undefined, "view-controls-list");
  list.setAttribute("role", "group");
  list.setAttribute("aria-label", "Layers");
  for (const one of switches(board)) {
    if (one.kind === "ratsnest" && !board.ratsnest?.length) continue;
    const toggle = button(
      undefined,
      () => {
        if (view.shown.has(one.key)) view.shown.delete(one.key);
        else view.shown.add(one.key);
        ctx.redraw();
      },
      `view-controls-toggle layer-${one.kind} ${one.role || ""} ${one.role === "inner" ? `inner-${one.inner % 2}` : ""}`,
    );
    toggle.dataset.boardControl = `layer:${one.key}`;
    toggle.setAttribute("aria-pressed", String(view.shown.has(one.key)));
    toggle.append(el("span", undefined, "swatch"), el("span", one.label, one.kind === "copper" ? "named" : ""));
    list.appendChild(toggle);
  }
  const notes: string[] = [];
  if (board.unplaced?.length)
    notes.push(`${board.unplaced.length} part${board.unplaced.length === 1 ? " has" : "s have"} no footprint`);
  if (board.ratsnest?.length)
    notes.push(`${board.ratsnest.length} connection${board.ratsnest.length === 1 ? "" : "s"} to route`);
  if (board.shorts?.length) notes.push(`${board.shorts.length} short${board.shorts.length === 1 ? "" : "s"}`);
  card.replaceChildren(sides, list, ...notes.map(line => el("p", line, "view-controls-note")));
  card.title = board.file;
  card.hidden = false;
  if (focused)
    card.querySelector<HTMLElement>(`[data-board-control="${CSS.escape(focused)}"]`)?.focus({preventScroll: true});
}
// Turning the board over keeps the point in the middle of the view in the
// middle: the sheet is the same size, mirrored.
function turn(ctx: BoardContext, view: BoardView, side: BoardSide) {
  if (view.side === side) return;
  const stage = PFUI.$("components"),
    canvas = PFUI.$("canvas");
  const box = canvas.getBoundingClientRect(),
    at = stage.getBoundingClientRect();
  const middle = at.left + stage.clientWidth / 2,
    fraction = (middle - box.left) / box.width;
  view.side = side;
  ctx.redraw();
  const after = canvas.getBoundingClientRect();
  stage.scrollLeft += after.left + (1 - fraction) * after.width - middle;
}

// --- The pointer ---------------------------------------------------------

// The point of the board under a point of the screen, in mm, and how far
// a few pixels reach there.
function under(event: MouseEvent): {point: Point; tolerance: number} | null {
  // The board's frame is the `g` the drawing put there.
  const frame = document.getElementById("board-mm") as SVGGElement | null;
  if (!frame || !drawn) return null;
  const matrix = frame.getScreenCTM();
  if (!matrix) return null;
  const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
  return {point: [point.x, point.y], tolerance: 4 / Math.hypot(matrix.a, matrix.b)};
}
function find(event: MouseEvent): Found | null {
  const at = under(event);
  if (!at || !drawn) return null;
  // A part's name is the part, whatever copper lies under it.
  const target = event.target;
  const named = target instanceof Element ? target.closest<SVGElement>(".board-part") : null;
  if (named) {
    const part = drawn.model.parts.find(one => one.footprint.instance === named.dataset.instance);
    // A name is drawn for an instance's part only.
    if (part) return {kind: "part", instance: part.footprint.instance!, part};
  }
  return hit(drawn.model, at.point, {shown: drawn.view.shown, side: drawn.view.side, tolerance: at.tolerance});
}
function act(found: Found | null) {
  if (!drawn) return;
  const ctx = drawn.ctx;
  if (!found) {
    ctx.clearSelection();
    return;
  }
  if (found.kind === "part") {
    ctx.pick("instances", found.instance);
    return;
  }
  const net = found.node && PF.netOfNode(ctx.merged, found.node);
  if (net) ctx.followNet(net);
}
// The thing under the pointer, outlined, and said beside the pointer.
let pending: MouseEvent | null = null;
function hover(event: MouseEvent) {
  if (!drawn) return;
  const waiting = pending;
  pending = event;
  if (!waiting)
    requestAnimationFrame(() => {
      if (!pending || !drawn) return;
      const one = pending;
      pending = null;
      const found = find(one),
        layer = document.getElementById("board-hover");
      if (!layer) return;
      layer.replaceChildren();
      const net = found && found.kind !== "part" && found.node && PF.netOfNode(drawn.ctx.merged, found.node);
      if (net) layer.dataset.net = net;
      else delete layer.dataset.net;
      if (!found) {
        hideTip();
        return;
      }
      const {svg} = PFUI;
      const d =
        found.kind === "pad"
          ? padPath(found.pad)
          : found.kind === "via"
            ? pathOf({shape: "circle", centre: found.via.at, radius: found.via.diameter / 2})
            : found.kind === "track"
              ? found.track.shape === "line"
                ? `M${pt(found.track.start)}L${pt(found.track.end)}`
                : pathOf(found.track)
              : found.kind === "zone"
                ? ""
                : (() => {
                    const [a, b, c, e] = found.part.box;
                    return ring([
                      [a, b],
                      [c, b],
                      [c, e],
                      [a, e],
                    ]);
                  })();
      if (d)
        layer.appendChild(
          svg("path", {
            d,
            class: `board-hover-shape ${found.kind}`,
            ...(found.kind === "track" ? {"stroke-width": found.track.width} : {}),
          }),
        );
      const ctx: BoardContext = drawn.ctx,
        idx = ctx.merged;
      showTip(
        one,
        describe(found, {
          netLabel: ctx.netLabel,
          nodeNet: node => PF.netOfNode(idx, node),
          portName: port => idx.ports.get(port)?.name ?? port.split(":").at(-1),
        }),
        found,
      );
    });
}
function showTip(event: MouseEvent, said: {title: string | null; lines: string[]} | null, found: Found) {
  const tip = document.getElementById("view-tip");
  if (!tip || !said) return;
  const drawing = tip.parentElement!.getBoundingClientRect();
  tip.replaceChildren(
    ...[said.title, ...said.lines].map((line, i) => PFUI.el("div", line, i ? "view-tip-line" : "view-tip-title")),
  );
  tip.dataset.kind = found.kind;
  tip.hidden = false;
  const x = event.clientX - drawing.left + 14,
    y = event.clientY - drawing.top + 16;
  tip.style.left = `${Math.min(x, drawing.width - tip.offsetWidth - 8)}px`;
  tip.style.top = `${Math.min(y, drawing.height - tip.offsetHeight - 8)}px`;
}
function hideTip() {
  const tip = typeof document !== "undefined" && document.getElementById("view-tip");
  if (tip) tip.hidden = true;
}
const boardCanvas = typeof document !== "undefined" ? document.getElementById("canvas") : null;
if (boardCanvas) {
  const canvas = boardCanvas;
  canvas.addEventListener("click", event => {
    if (!drawn || event.button !== 0 || !canvas.querySelector(".board-sheet")) return;
    // A click off the board, on the paper, is the shell's.
    const found = find(event);
    if (!found && event.target === canvas) return;
    act(found);
  });
  canvas.addEventListener("pointermove", event => {
    if (canvas.querySelector(".board-sheet")) hover(event);
  });
  canvas.addEventListener("pointerleave", () => {
    pending = null;
    hideTip();
    const layer = document.getElementById("board-hover");
    layer?.replaceChildren();
    if (layer) delete layer.dataset.net;
  });
}

// --- Alone, in the sidebar: a board, or one part of it ------------------

// The board a part is placed on, and its footprint there.
function placed(idx: Pick<PF.Index, "boards">, path: string): {board: BoardLayout; footprint: BoardFootprint} | null {
  for (const board of idx.boards?.values() || []) {
    const footprint = board.footprints.find(one => one.instance === path);
    if (footprint) return {board, footprint};
  }
  return null;
}
// From the board's frame into a part's own, as an SVG matrix: its origin
// at the part's, unturned, and seen from the side it is on, so a part on
// the back is mirrored as the board turned over is.
function ownFrame(footprint: BoardFootprint): number[] {
  const a = (footprint.rotation * Math.PI) / 180,
    c = Math.cos(a),
    s = Math.sin(a),
    [x, y] = footprint.at;
  const m = footprint.side === "back" ? -1 : 1;
  return [m * c, s, -m * s, c, m * (-c * x + s * y), -s * x - c * y];
}
const apply = (m: readonly number[], [x, y]: Point): Point => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
// A part alone is a board of its footprint and nothing else, so it is
// drawn by what draws a board.
const parts = new WeakMap<BoardFootprint, BoardModel>();
function partModel(board: BoardLayout, footprint: BoardFootprint): BoardModel {
  let model = parts.get(footprint);
  if (!model)
    parts.set(
      footprint,
      (model = prepare({
        ...board,
        footprints: [footprint],
        graphics: [],
        outline: [],
        tracks: [],
        vias: [],
        zones: [],
      })),
    );
  return model;
}
const DRAWINGS = ["silkscreen", "fabrication", "courtyard"];
// Each pad's number, in the drawing's frame: in the middle of its copper,
// along its longer side and as large as the pad leaves room for, its
// digits as tall as the pad is wide. Each keeps that size in mm, so a view
// can leave out those too small to read and hold the large ones down.
function numbers(model: BoardModel, toFrame: (point: Point) => Point) {
  const {svg} = PFUI;
  const group = svg("g", {class: "pad-numbers"}),
    said = new Set();
  // A pad stacked on another of its number, a mounting hole's copper on
  // each side, is numbered once, in the hole where there is one.
  for (const one of [...model.pads].sort((a, b) => (b.pad.drill ? 1 : 0) - (a.pad.drill ? 1 : 0))) {
    const number = String(one.pad.number ?? "");
    const at = `${number}|${toFrame(one.pad.at).map(n).join(",")}`;
    if (!number || said.has(at)) continue;
    said.add(at);
    // A drilled pad's number is in its hole, which shows the paper.
    const drill = one.pad.drill;
    const [x0, y0, x1, y1] = drill
      ? boxOf(padCorners({at: drill.at, size: drill.size, rotation: one.pad.rotation}).map(toFrame))
      : boxOf(padCorners(one.pad).map(toFrame));
    const w = x1 - x0,
      h = y1 - y0,
      upright = !drill && h > w * 1.15;
    const along = upright ? h : w,
      across = upright ? w : h;
    const size = drill
      ? (Math.min(w, h) * 0.9) / Math.max(1, 0.6 * number.length + 0.2)
      : Math.min(across / 0.8, (along * 0.85) / (0.6 * number.length));
    const [x, y] = [(x0 + x1) / 2, (y0 + y1) / 2];
    const label = svg(
      "text",
      {
        x: n(x),
        y: n(y),
        "font-size": n(size),
        class: `pad-number ${drill ? "in-hole" : ""}`,
        ...(upright ? {transform: `rotate(-90 ${n(x)} ${n(y)})`} : {}),
      },
      number,
    );
    label.dataset.size = n(size);
    if (one.pad.port) label.dataset.port = one.pad.port;
    group.appendChild(label);
  }
  return group;
}
// What a drawing takes up, in its frame: its copper and its lines.
function extent(model: BoardModel, layers: ReadonlySet<string | undefined>, toFrame: (point: Point) => Point): Box {
  const graphics = [...model.board.graphics, ...model.board.footprints.flatMap(one => one.graphics)].filter(one =>
    layers.has(one.layer),
  );
  const points = [
    ...model.pads.flatMap(one => padCorners(one.pad)),
    ...model.tracks.flatMap(one => one.points),
    ...model.board.outline.flatMap(one => one.points),
    ...graphics.filter(one => one.shape !== "text").flatMap(shapePoints),
  ].map(toFrame);
  const [x0, y0, x1, y1] = points.length ? boxOf(points) : [-1, -1, 1, 1];
  return [x0, y0, Math.max(x1 - x0, 0.1), Math.max(y1 - y0, 0.1)];
}
// One part, into `root` in mm: its footprint unturned and seen from its
// side, its pads numbered, and its silkscreen, fabrication drawing and
// courtyard. The silkscreen's text is left out: on a part it is the
// reference KiCad renumbered, which is not the part's name. Returns the
// box it takes up, to fit.
function drawPart(
  root: Element,
  board: BoardLayout,
  footprint: BoardFootprint,
  {pad = null}: {pad?: PadControl | null} = {},
): Box {
  const {svg} = PFUI,
    model = partModel(board, footprint),
    frame = ownFrame(footprint);
  const group = svg("g", {class: "board-sheet", transform: `matrix(${frame.map(n).join(" ")})`});
  paint(group, model, {side: footprint.side, shown: new Set([...board.copper, ...DRAWINGS]), pad, lettering: false});
  root.append(
    group,
    numbers(model, point => apply(frame, point)),
  );
  return extent(model, new Set(DRAWINGS.map(kind => layerOf(board, kind, footprint.side))), point =>
    apply(frame, point),
  );
}
// A whole board, into `root` in mm, as the main view shows it now: from
// the side and with the layers the reader chose there.
function drawBoard(root: Element, board: BoardLayout, {pad = null}: {pad?: PadControl | null} = {}): Box {
  const {svg} = PFUI,
    model = modelOf(board),
    view = viewOf(board);
  const [x0, , x1] = model.extent,
    frame = view.side === "back" ? [-1, 0, 0, 1, x0 + x1, 0] : [1, 0, 0, 1, 0, 0];
  const group = svg("g", {class: "board-sheet", transform: `matrix(${frame.map(n).join(" ")})`});
  paint(group, model, {side: view.side, shown: view.shown, pad});
  root.append(
    group,
    numbers(model, point => apply(frame, point)),
  );
  const [a, b, c, d] = model.extent;
  return [a, b, c - a, d - b];
}

export {
  render,
  prepare,
  hit,
  switches,
  defaults,
  partName,
  copperRole,
  stack,
  selectedParts,
  describe,
  readable,
  arcPoints,
  onPad,
  padToBoard,
  inside,
  placed,
  ownFrame,
  drawPart,
  drawBoard,
  SCALE,
};

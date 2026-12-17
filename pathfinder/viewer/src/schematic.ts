/* The schematic sheet: what is connected to what, laid out by Pathfinder's
 * arranger (arrange/).
 *
 * This drawing answers what is connected to what. Where the hardware physically
 * sits is the layout's subject, and the two never share a coordinate system — they share the
 * instances, ports, and conductors they are both drawings of.
 */
import type {Context} from "./context.ts";
import type {Gender, Hints, Part, Port} from "./design.gen.ts";
import type {SelectionKind} from "./state.ts";
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import * as Arrange from "./arrange/index.ts";
const {svg, activate, short, localName, domainLabel, wrapText, roundedPath, CHANGES, said, paint} = PFUI;

/** What a sheet is drawn from. The page hands it the whole context; a
 * module's sheet beside the tree and a trace hand it their own, with the
 * canvas to draw on, their own projection, and no control to open a
 * frame where the drawing cannot close one. */
export interface SheetContext
  extends Pick<
    Context,
    | "merged"
    | "current"
    | "old"
    | "scope"
    | "selected"
    | "mark"
    | "stateOf"
    | "edgeState"
    | "netLabel"
    | "finish"
    | "setLayout"
    | "stale"
  > {
  // A trace is drawn in its own domain, which it names as a word.
  domain: string;
  domains: ReadonlySet<string>;
  highlight: Highlight;
  canvas?: Element;
  projection(): PF.Projection & {domain: string};
  pick(kind: SelectionKind, id: string): void;
  select(kind: SelectionKind, id: string, net?: string | null): void;
  followPort?: Context["followPort"];
  affected?: ReadonlySet<string>;
  toggleFrame?(path: string): void;
  toggleInterface?(id: string): void;
}
/** What is followed, as a sheet lights it. */
export interface Highlight {
  snapshot: string;
  nets: ReadonlySet<string>;
  ports: ReadonlySet<string>;
  connections: ReadonlySet<string>;
}

// Keep the exact projected pins and edges for keyboard tracing. A
// module pin can stand for several ports or only the visible landings.
export const traceTargets = new WeakMap<
  Element,
  | {kind: "port"; net: string; pins: readonly string[]; visible?: readonly string[]}
  | {kind: "connections" | "nets"; id: string}
>();

type Point = {x: number; y: number};
/** A sheet as it is drawn: every shape placed, every line routed as one
 * orthogonal polyline. */
interface LaidLabel {
  id?: string;
  text?: string;
  x: number;
  y: number;
  width?: number;
  height?: number;
}
interface LaidPort {
  id: string;
  x: number;
  y: number;
  width?: number;
  height?: number;
  // The side a parent net's tag stands on, where it was attached by hand.
  parentSide?: PF.Side;
}
export interface LaidNode {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  frame?: string;
  function?: boolean;
  children?: LaidNode[];
  ports?: LaidPort[];
  labels?: LaidLabel[];
}
export interface LaidEdge {
  id: string;
  /** The line's corners, from end to end. */
  points: Point[];
  labels?: LaidLabel[];
  /** The bridge a wire is one leg of, which its comb runs along. */
  bridge?: string;
}
/** A laid-out sheet in its own coordinates: the boxes, the frames, and
 * every line. */
export interface Sheet extends LaidNode {
  children: LaidNode[];
  edges: LaidEdge[];
  frames: LaidNode[];
  /** Where wires of one net branch. */
  junctions: (Point & {wire: string})[];
}
/** A join inside a part: two of its pins on its own net. */
interface Join {
  id: string;
  net: string;
  a: PF.Socket;
  b: PF.Socket;
}
/** A box as the arranger reads it: what it is called, the lines under its
 * name, how tall its head is, and the joins inside it. The size and the
 * caption are set once it is placed. */
export interface DrawnBox extends PF.Box {
  identity: {type: string; purpose: string} | null;
  purposeLines: string[];
  headerHeight: number;
  joins: Join[];
  label?: string;
  width?: number;
  height?: number;
  captionLines?: string[];
  connector?: ConnectorDrawing | null;
}
/** One contact of a connector, one row of its symbol: the pin it is, the
 * port its mating side is and the port a wire lands on behind it, or, on
 * an adapter, the contact of its other face it is joined to. A contact
 * whose wire lands on its mating port itself has no `back`. */
interface Contact {
  pin: string;
  label: string;
  face: PF.Socket;
  back?: PF.Socket;
}
/** A connector drawn as a schematic draws one: no card, one row per
 * contact, read from the wire to the mate. */
interface ConnectorDrawing {
  contacts: Contact[];
  /** Pins or sockets, as its mating face states; null where it does not. */
  gender: Gender | null;
  /** Its wires land on ports of their own behind the face, so the face
   * and the wires stand on opposite sides. */
  across: boolean;
  /** An adapter: a second mating face where the wires would be, its
   * contacts joined one to one to the first's; its gender, null where it
   * states none. Undefined on a connector with one face. */
  other?: Gender | null;
  /** How long the stub is that a wire comes in on: room for the longest
   * pin number above it. */
  stub: number;
  width: number;
}
/** A parent net drawn as a tag beside the one pin it meets, rather than
 * routed: the line, the io and the pin it joins, the side it stands on,
 * and the room its label takes. */
interface Attached {
  edge: PF.Edge;
  parent: PF.Socket;
  pin: PF.Socket;
  side: PF.Side;
  label: string | null;
  length: number;
}
/** A frame as the arranger reads it: a function's doc, wrapped. */
type DrawnFrame = PF.Frame & {docLines?: string[]};
// How far a wire's corner is eased, in drawing units: enough to read as a
// bend in a conductor, small enough that neighbouring runs stay parallel.
// A line bends on a wide easing, so it reads as a line against the square
// cards it joins and never as the edge of one.
const CORNER = 14;
const round = (value: number) => Math.round(value * 100) / 100;
// A caption stacks a mono name over sans lines; the sans face stands taller
// above its baseline, so the lines are spaced for it rather than for mono.
const CAPTION_LINE = 15;
// The arrangement each sheet was last drawn in, so a change to the design
// moves as little of it as it can.
const remembered = new Map<string, Arrange.Memory>();
const shiftBy = (p: Arrange.Point, by: number) => ({x: p.x + by, y: p.y + by});
// How wide a line of text is drawn in a class, so the layouter keeps the
// room the caption takes and no more. It is measured at actual size on a
// ruler of its own beside the page, not in the drawing: text measured at
// the drawing's zoom comes out a little different at each zoom, and a
// sheet would be arranged by the zoom it happened to be first drawn at.
// Where nothing can be measured, a monospace estimate stands in.
const measured = new Map<string, number>();
let ruler: SVGSVGElement | null = null;
/** Measure all text again: what was measured before its font loaded was
 * measured in the font standing in for it. */
export function forgetMeasures() {
  measured.clear();
}
function textWidth(text: string, cls: string): number {
  const key = `${cls}\n${text}`;
  if (!measured.has(key)) {
    if (!ruler?.isConnected) {
      ruler = svg("svg", {class: "text-ruler", "aria-hidden": "true"});
      (document.querySelector(".workspace") ?? document.body).appendChild(ruler);
    }
    const node = svg("text", {class: cls}, text);
    ruler.appendChild(node);
    const width = node.getComputedTextLength();
    node.remove();
    if (!width) return String(text).length * 7.8;
    measured.set(key, width);
  }
  return measured.get(key)!;
}
const anchorSide = PF.anchorSide;
const captionOf = (box: DrawnBox) => {
  const {type, purpose} = box.identity!;
  return `${type}${purpose ? ` · ${purpose}` : ""}`;
};
// Where a net goes on from an interruption point: the other functions it
// is in, an io of the sheet, a part that stands in no function.
const goesOn = (box: PF.Box) =>
  (box.to || []).map(one => (one.kind === "io" ? `io ${one.name}` : one.name)).join(" · ");
// A function's frame: its name at the top and its doc under it, wrapped to
// a measure the frame is made wide enough for, before its parts.
const FUNCTION = {measure: 64, line: 14, head: 40};
function productName(box: PF.Box) {
  return `${box.product ? "-" : ""}${localName(box.instance!.path)}${box.unit ? ` · ${box.unit}` : ""}`;
}
function functionFrame(frame: DrawnFrame): Arrange.Frame {
  const lines: string[] = [];
  const {name, doc} = frame.function!;
  for (const paragraph of PF.paragraphs(doc || "")) {
    if (lines.length) lines.push("");
    lines.push(...wrapText(paragraph, FUNCTION.measure));
  }
  frame.docLines = lines;
  const top = FUNCTION.head + lines.length * FUNCTION.line + (lines.length ? 18 : 8);
  const width = Math.max(textWidth(name, "node-title"), ...lines.map(line => textWidth(line, "function-doc"))) + 48;
  return {
    id: frame.id,
    frame: frame.frame,
    padding: {top, left: 24, bottom: 24, right: 24},
    minWidth: Math.ceil(width),
    minHeight: top + 40,
  };
}

// A connector's row, from the wire's side: a straight stub the wire comes
// in on, the contact's name over it, and at its end the contact itself: a
// pin is a circle, a socket a cup open toward what mates with it. The mate
// meets the contact at the row's other edge, right at the circle or in the
// cup. A contact whose gender is not stated is the stub alone. Rows stand
// at the card's pitch, so a connector's wires run as a card's do.
const CONTACT = {row: 24, pin: 3.5, cup: 5};
// How far the contact's mark reaches: the row's mate edge is its end.
const MARK = 2 * CONTACT.cup;
// A part is drawn as a connector when it is one: one mating face, and
// every port it has on the sheet a contact of that face, its mating side
// or the port behind it that a wire lands on, joined to it by the
// contact's own net. A part with several faces is a device that carries
// connectors, an instrument, an adapter or a board, and keeps its card; a
// part whose author drew it keeps that drawing.
function connectorOf(merged: PF.Index, box: DrawnBox): ConnectorDrawing | null {
  const instance = box.instance;
  if (instance?.kind !== "component" || box.cable || box.boundary || box.junction || box.interruption) return null;
  if (box.symbol?.drawn || !box.sockets.length) return null;
  const mating = PF.aspects(instance).mating;
  const faces = !mating ? [] : "faces" in mating ? mating.faces : [{...mating, ports: mating.face}];
  // A connector has one mating face; an adapter two, each contact of one
  // joined to one of the other. More faces, or two not joined one to one,
  // are a device that carries connectors, and keep its card.
  if (faces.length !== 1 && faces.length !== 2) return null;
  const [face, second] = faces;
  const portOf = (socket: PF.Socket) => (socket.ports.length === 1 ? merged.ports.get(socket.ports[0]) : undefined);
  const faceOf = (socket: PF.Socket) => faces.findIndex(one => one.ports.includes(portOf(socket)?.name as string));
  const onFace = (socket: PF.Socket) => faceOf(socket) === 0;
  // Behind each face port, the one port its contact's net joins it to: a
  // port a wire lands on, or the other face's contact. A net that joins two
  // contacts of one face, or reaches a second port behind one, commons
  // contacts inside the part, which only its card can show.
  const behind = new Map<string, {back: PF.Socket; net: string}>(),
    taken = new Set<string>();
  for (const join of box.joins) {
    const [front, back] = onFace(join.a) ? [join.a, join.b] : [join.b, join.a];
    if (!onFace(front) || onFace(back) || behind.has(front.id) || taken.has(back.id)) return null;
    if (second && faceOf(back) !== 1) return null;
    behind.set(front.id, {back, net: join.net});
    taken.add(back.id);
  }
  if (!box.sockets.every(socket => onFace(socket) || taken.has(socket.id))) return null;
  if (second && !box.sockets.filter(onFace).every(socket => behind.has(socket.id))) return null;
  const name = localName(instance.path);
  const contacts = box.sockets
    .filter(onFace)
    .map((socket): Contact => {
      const port = portOf(socket)!.name,
        joined = behind.get(socket.id);
      // The contact's number: its cavity as the face states it, else the
      // name of its own net, else the port's.
      const pin =
        face.cavities?.[face.ports.indexOf(port)] ||
        (joined && merged.nets.get(joined.net)?.name) ||
        socket.physicalName ||
        port;
      return {pin, label: `${name}-${pin}`, face: socket, ...(joined ? {back: joined.back} : {})};
    })
    .sort((a, b) => a.pin.localeCompare(b.pin, undefined, {numeric: true}));
  const stub = Math.ceil(Math.max(22, ...contacts.map(one => textWidth(one.label, "contact-number") + 8)));
  if (second)
    return {
      contacts,
      gender: face.gender ?? null,
      across: true,
      other: second.gender ?? null,
      stub,
      width: stub + 2 * MARK,
    };
  return {contacts, gender: face.gender ?? null, across: contacts.some(one => one.back), stub, width: stub + MARK};
}

function renderDomainState(ctx: SheetContext) {
  const label = ctx.domains.size === 1 ? `${domainLabel([...ctx.domains][0])} schematic` : "Schematic";
  (ctx.canvas || PFUI.$("canvas")).setAttribute("aria-label", `${label} of ${ctx.scope}`);
}
// A conductor is one plain line in its insulation colour, striped where the
// insulation is; one that states no colour is neutral grey and says so in
// its hover text. Several conductors in one run are neutral ink. A connection
// with no conductor behind it is continuity the design states without a
// wire: a quiet dotted line. A net on a board is built by its copper and
// is drawn as a circuit diagram draws a wire, one solid line in ink. Two
// ports that touch, a mate, are a dashed line: something joins them, and
// it is no wire. Following, selection and comparison recolour the line as
// they do any other connection.
function paintWire(target: Element, d: string, classes: string, colour: PF.WireColour, attrs: PFUI.Attrs = {}) {
  if (colour.logical || colour.copper) {
    target.appendChild(
      svg("path", {d, class: `${classes} ${colour.logical ? "logical-link" : "copper-link"}`, ...attrs}),
    );
    return;
  }
  if (colour.mated) {
    target.appendChild(svg("path", {d, class: `${classes} mated-link`, ...attrs}));
    return;
  }
  const unstated = colour.label === "Colour unspecified";
  if (!colour.colours.length && !unstated) {
    target.appendChild(svg("path", {d, class: classes, ...attrs}));
    return;
  }
  const group = svg("g", {
    "data-wire-colour": colour.label,
    class: "wire-paint-group",
    ...(unstated ? {"data-colour": "unstated"} : {}),
  });
  group.appendChild(
    svg("path", {
      d,
      class: `${classes} wire-paint`,
      style: `--wire:${colour.inks?.[0] || "var(--wire-unknown)"}`,
      ...attrs,
    }),
  );
  const state = classes;
  (colour.inks || []).slice(1).forEach((stroke, i) =>
    group.appendChild(
      svg("path", {
        d,
        class: `wire-paint wire-stripe ${state}`,
        style: `--wire:${stroke}`,
        "stroke-dasharray": `5 ${colour.colours.length === 3 ? 19 : 10}`,
        "stroke-dashoffset": -i * 8,
      }),
    ),
  );
  target.appendChild(group);
}
// Continuity inside a component says which of its pins are one node, and a
// straight line between each pair says that badly twice over: five pins on a
// jumper bar become a fan of separate wires converging on one, and two pins
// on the same side of the box are joined along the border, where there is
// nothing to see. So each node gets a spine inside the box and every pin on
// it takes a stub out to that spine, which is what a bar inside a terminal
// is. Nodes never share a spine, because sharing one would say they are one.
//
// A pin's label sits on its row like a cell in a table, so the stub leaves
// from the inner end of the label rather than from the frame, and the
// spines stand in the room between the two columns of labels.
function internalRoutes(box: DrawnBox, placed: LaidNode, inset: (id: string) => number): Map<string, string> {
  const at = new Map(
    (placed.ports || []).map((port): [string, Point & {east: boolean}] => {
      const x = port.x + 3,
        east = x > placed.width / 2;
      return [port.id, {x: east ? x - inset(port.id) : x + inset(port.id), y: port.y + 3, east}];
    }),
  );
  const column = (east: boolean) =>
    Math.max(0, ...[...at.values()].filter(p => p.east === east).map(p => (east ? placed.width - p.x : p.x)));
  const [left, right] = [column(false), placed.width - column(true)];
  const root = new Map<string, string>(),
    find = (id: string) => {
      while (root.get(id) !== id) id = root.get(id)!;
      return id;
    };
  for (const {a, b} of box.joins) {
    for (const id of [a.id, b.id]) if (!root.has(id)) root.set(id, id);
    root.set(find(a.id), find(b.id));
  }
  const nodes = new Map<string, Point[]>();
  for (const id of root.keys()) {
    if (!nodes.has(find(id))) nodes.set(find(id), []);
    if (at.has(id)) nodes.get(find(id))!.push(at.get(id)!);
  }
  // A node whose pins share one row needs no spine: the stub is already the
  // whole connection, and bending it would only add a corner to a straight line.
  const spread = [...nodes]
    .filter(([, pins]) => pins.some(pin => pin.y !== pins[0].y))
    .sort((a, b) => Math.min(...a[1].map(p => p.y)) - Math.min(...b[1].map(p => p.y)));
  const spine = new Map(spread.map(([node], i) => [node, left + ((right - left) * (i + 1)) / (spread.length + 1)]));
  return new Map(
    box.joins.map(({id, a, b}) => {
      const from = at.get(a.id)!,
        to = at.get(b.id)!,
        x = spine.get(find(a.id));
      return [
        id,
        x === undefined
          ? `M ${from.x} ${from.y} L ${to.x} ${to.y}`
          : // A pin level with its spine still names the spine it meets.
            from.y === to.y
            ? `M${from.x},${from.y} L${x},${from.y} L${to.x},${to.y}`
            : roundedPath([from, {x, y: from.y}, {x, y: to.y}, to], CORNER / 2),
      ];
    }),
  );
}
// The arranger routes orthogonal polylines, one per wire, and the wires of
// one net share their runs on purpose; it says where they part, and a dot
// stands there. Every other crossing is left as two plain lines: the dot is
// the only mark, so its absence is already the statement that nothing
// connects there.
function crossings<E>(
  routes: readonly LaidEdge[],
  edgeMap: ReadonlyMap<string, E>,
  known: readonly (Point & {wire: string})[],
): {paths: Map<LaidEdge, string>; junctions: (Point & {edge: E})[]} {
  // A straight piece of a route.
  type Span = {a: Point; b: Point; horizontal: boolean; length: number};
  const spansOf = new Map<LaidEdge, Span[]>(),
    junctions = new Map<string, Point & {edge: E}>();
  for (const route of routes)
    spansOf.set(
      route,
      route.points.slice(1).map((b, i): Span => {
        const a = route.points[i];
        return {a, b, horizontal: a.y === b.y, length: Math.hypot(b.x - a.x, b.y - a.y)};
      }),
    );
  for (const junction of known) {
    const edge = edgeMap.get(junction.wire);
    if (edge) junctions.set(`${junction.x},${junction.y}`, {x: junction.x, y: junction.y, edge});
  }
  // A route turns on a small arc rather than a mitre, never more than half
  // of either leg, so a jog stays a jog. At a junction it turns square: an
  // eased corner there would leave the dot as a curve that reads as the
  // wire passing it by.
  const paths = new Map<LaidEdge, string>();
  for (const [route, spans] of spansOf) {
    const [first] = route.points;
    // Two pins on one point still draw a line, of no length.
    let d = `M${first.x},${first.y}${spans.length ? "" : ` L${first.x},${first.y}`}`;
    spans.forEach((span, i) => {
      const next = spans[i + 1];
      const r =
        next?.length && span.length && span.horizontal !== next.horizontal && !junctions.has(`${span.b.x},${span.b.y}`)
          ? Math.min(CORNER, span.length / 2, next.length / 2)
          : 0;
      if (r < 0.5) {
        d += ` L${span.b.x},${span.b.y}`;
        return;
      }
      const toward = (p: Point, q: Point, t: number) => ({
        x: round(p.x + ((q.x - p.x) / Math.hypot(q.x - p.x, q.y - p.y)) * t),
        y: round(p.y + ((q.y - p.y) / Math.hypot(q.x - p.x, q.y - p.y)) * t),
      });
      const inAt = toward(span.b, span.a, r),
        outAt = toward(next.a, next.b, r);
      d += ` L${inAt.x},${inAt.y} Q${span.b.x},${span.b.y} ${outAt.x},${outAt.y}`;
    });
    paths.set(route, d);
  }
  return {paths, junctions: [...junctions.values()]};
}
// The hints a sheet's file states for one domain, by the sheet the scope
// was drawn from: its flow, its chains, its rows and columns.
function hintsFor(merged: PF.Index, scope: string, domain: string): Hints | null {
  const sheet = merged.instances.get(scope)?.type;
  return merged.design.layouts?.flows?.[sheet as string]?.[domain] || null;
}
// Where everything on one domain's sheet stands: the projection laid out
// by Pathfinder's arranger, from that domain's parts and lines only, in the
// flow its sheet's hints state: a chain is an order, a group along the flow
// a row, a group across it a stack in one rank. The Layout of a system
// stands its process parts where this puts them on the P&ID.
async function arrange(
  merged: PF.Index,
  projection: PF.Projection & {domain: string},
  scope: string,
): Promise<{layout: Sheet; boxes: DrawnBox[]; edges: PF.Edge[]; sockets: Map<string, PF.Socket>}> {
  const {edges, sockets} = projection;
  const hints = scope ? hintsFor(merged, scope, projection.domain) : null;
  const horizontal = !hints?.direction || hints.direction === "right" || hints.direction === "left";
  const boxOf = (name: string) =>
    projection.boxes.find(box => !box.boundary && box.instance?.path === `${scope}/${name}`)?.id;
  const boxes = projection.boxes.map((box): DrawnBox => {
    let identity = box.instance ? PF.identity(box.instance) : null;
    // A cable's box has no head: what it is, its designator and its
    // product, is read by selecting it, and the sheet keeps to what runs
    // through it. The identity still names it to the inspector and on hover.
    if (box.cable) {
      const part: Partial<Part> = PF.aspects(box.instance).part || {};
      identity = {
        type: [part.manufacturer, part.mpn].filter(Boolean).join(" ") || identity?.type || "Cable",
        purpose: "",
      };
    }
    // Circuit-only purposes belong in the inspector; the drawing already
    // names those nets on its wires (not again in terminal/ferrule captions).
    const circuitPurpose =
      identity?.purpose &&
      box.sockets.some(socket =>
        socket.nets.some(net => merged.nets.get(net)?.name?.split(".").at(-1) === identity.purpose),
      );
    const purposeLines =
      !box.boundary && !box.cable && identity?.purpose && !circuitPurpose ? wrapText(identity.purpose, 38) : [];
    // The head holds the designator, the type and the purpose lines, and
    // ends where the first port row begins.
    // A cable's rows have a margin above and below, which selects the cable.
    let headerHeight = box.cable ? 21 : 64 + purposeLines.length * 14;
    // A part's own net joins its pins, so each pin finds the port drawn
    // for it; a port drawn only by net is found by the net it carries.
    // One net of several pins is drawn from its first pin to each of the
    // others: one junction, however many pins it has. A part drawn as a
    // junction is that node already and joins nothing inside it.
    const socketFor = (port: string) => {
      const net = merged.ports.get(port)?.net;
      return box.sockets.find(s => s.ports.includes(port)) || box.sockets.find(s => !!net && s.nets.includes(net));
    };
    const joins =
      !box.symbol?.drawn && !box.junction && box.instance?.kind === "component"
        ? [...merged.joins.keys()]
            .filter(id => merged.nets.get(id)!.owner === box.id)
            .flatMap(id => {
              const [first, ...others] = merged.nets.get(id)!.ports || [];
              return others.map((port, i) => ({
                id: others.length === 1 ? id : `${id}#${i + 1}`,
                net: id,
                a: socketFor(first),
                b: socketFor(port),
              }));
            })
            .filter((join): join is Join => !!join.a && !!join.b && join.a.id !== join.b.id)
        : [];
    // A closed module keeps the continuity hidden behind its landings.
    // The same net name alone is no evidence for a link inside this box.
    if (!box.symbol?.drawn && box.instance?.kind === "module") {
      const first = new Map<string, PF.Socket>();
      for (const pin of box.sockets) {
        if (!pin.internalGroup) continue;
        const a = first.get(pin.internalGroup);
        if (a) joins.push({id: `through:${pin.id}`, net: pin.nets[0], a, b: pin});
        else first.set(pin.internalGroup, pin);
      }
    }
    if (joins.length) headerHeight += 12;
    const drawn: DrawnBox = Object.assign(box, {identity, purposeLines, headerHeight, joins});
    drawn.connector = connectorOf(merged, drawn);
    return drawn;
  });
  const fixedSides = PF.presentationSides(merged, boxes, edges, sockets);
  // A harness's ports are grouped by the connector they are on, a flying
  // lead's by its cable, and a group stands together on the side that
  // faces what it plugs into: an umbilical has one end on each side, a
  // harness that splits has each group where its neighbour is. Nothing
  // is fixed: where the arranger cannot keep a side, it moves.
  const matingPorts = (path: string) => {
    const mating = PF.aspects(merged.instances.get(path)).mating;
    const faces = mating && "faces" in mating ? mating.faces : mating ? [{ports: mating.face}] : [];
    return new Set(faces.flatMap(face => face.ports || []));
  };
  const groupOf = new Map<string, string>(),
    onNet = new Map<string, Port[]>();
  for (const port of merged.design.ports) {
    if (!onNet.has(port.net)) onNet.set(port.net, []);
    onNet.get(port.net)!.push(port);
  }
  for (const box of boxes)
    if (box.instance && PF.aspects(box.instance).assembly?.kind === "harness") {
      const harness = box.instance.path;
      for (const socket of box.sockets) {
        // An io lands on a connector inside the harness: the part with a
        // mating face on the io's net. A socket drawn at a part's own port
        // is on that part.
        const inside = socket.nets
          .flatMap(net => onNet.get(net) || [])
          .filter(port => port.instance !== harness && PF.within(port.instance, harness));
        // At a connector's pins, its mating side and its wire side are two
        // groups: one meets the mate, the other leaves along its wires.
        const at =
          socket.ports.map(port => merged.ports.get(port)).find(Boolean) ||
          inside.find(port => PF.aspects(merged.instances.get(port.instance)).mating) ||
          inside[0];
        const mating = at ? matingPorts(at.instance) : new Set<string>();
        const on = at && (mating.size && !mating.has(at.name) ? `${at.instance}#wires` : at.instance);
        groupOf.set(
          socket.id,
          on || (socket.conductor && merged.conductors.get(socket.conductor)?.cable) || socket.name.split(/[:.]/)[0],
        );
      }
    }
  // Where a line meets a harness, neither end has a side of its own: the
  // harness's groups face their neighbours, and the neighbours face back.
  for (const edge of edges)
    if (groupOf.has(edge.a) || groupOf.has(edge.b)) {
      fixedSides.delete(edge.a);
      fixedSides.delete(edge.b);
    }
  // The harness stands between what it joins: its lines are entered at the
  // housing where pf-system says it starts, and leave at every other, so
  // the arranger puts that end's neighbour on one side and the rest on the
  // other, as the system Layout draws the bundle.
  const entered = new Set<string>();
  for (const box of boxes)
    if (box.sockets.some(socket => groupOf.has(socket.id))) {
      const run = [...merged.systems.values()]
        .flatMap(one => one.runs || [])
        .find(one => one.id === box.instance?.path);
      const entry = run?.legs.find(leg => leg.on && leg.on === run.from)?.plug;
      for (const socket of box.sockets) if (entry && groupOf.get(socket.id) === entry) entered.add(socket.id);
    }
  // A parent net with one destination belongs beside that pin. Reserve its
  // label space on the hardware node, then draw a straight lead after layout.
  // Shared parent nets keep their routed branches and junctions, and so does
  // one whose pin has another line: that line arrives where the tag would
  // stand, and would run through it. A tee's pins all stand on its one
  // point, so a tag beside any of them stands on the tee's other lines.
  const boundaryIds = new Set(boxes.filter(box => box.boundary).map(box => box.id));
  const junctionIds = new Set(boxes.filter(box => box.junction).map(box => box.id));
  const attached = new Map<string, Attached>(),
    attachedSockets = new Set<string>();
  const lines = (id: string) => edges.filter(e => e.a === id || e.b === id).length;
  for (const edge of edges) {
    const a = sockets.get(edge.a)!,
      b = sockets.get(edge.b)!;
    if (boundaryIds.has(a.box) === boundaryIds.has(b.box)) continue;
    const [parent, pin] = boundaryIds.has(a.box) ? [a, b] : [b, a],
      side = fixedSides.get(pin.id);
    if ((side !== "WEST" && side !== "EAST") || lines(parent.id) !== 1 || lines(pin.id) !== 1) continue;
    if (junctionIds.has(pin.box)) continue;
    // The tag already names the parent net; a lead whose label names the same
    // field (`x10.fill_out` beside the tag `cab.fill_out`) only repeats it.
    // A core that is itself the lead keeps its label: the tag names the
    // net, and only the label says which cable it runs in.
    const field = (name: string) => String(name).split(".").at(-1);
    const label =
      edge.quiet ||
      (!edge.connections.length && (parent.name === edge.label || field(parent.name) === field(edge.label)))
        ? null
        : short(edge.label);
    const length = Math.max(44, label ? label.length * 6 + 20 : 0);
    attached.set(edge.id, {edge, parent, pin, side, label, length});
    attachedSockets.add(parent.id);
  }
  const mates = new Map<string, string[]>();
  for (const edge of edges)
    for (const [own, other] of [
      [edge.a, edge.b],
      [edge.b, edge.a],
    ]) {
      if (!mates.has(own)) mates.set(own, []);
      mates.get(own)!.push(other);
    }
  // --- Pathfinder's arranger ------------------------------------------
  // Every box as the arranger reads it: its pins, which of them have a
  // side already, and the shape it takes once all of them do.
  const graphBoxes: Arrange.Box[] = [];
  // A tag stands on the side its pin was turned to, where the arranger
  // has turned it.
  const tagsOn = (box: string, side: PF.Side, sides?: ReadonlyMap<string, PF.Side>) =>
    [...attached.values()].filter(item => item.pin.box === box && (sides?.get(item.pin.id) ?? item.side) === side);
  const tagRoom = (box: string, side: PF.Side, sides?: ReadonlyMap<string, PF.Side>) =>
    Math.max(0, ...tagsOn(box, side, sides).map(item => item.length + item.parent.name.length * 6.5 + 18));
  const ioOf = new Map<string, string>();
  // A side is fixed only where the part itself fixes it: its symbol, its
  // cable's ends, the nets inside it. Every other pin turns to face what
  // it meets, which the arranger settles with the ranks.
  const ownSides = PF.presentationSides(merged, boxes, [], sockets);
  for (const edge of edges)
    if (groupOf.has(edge.a) || groupOf.has(edge.b)) {
      ownSides.delete(edge.a);
      ownSides.delete(edge.b);
    }
  for (const box of [...boxes.filter(one => !one.boundary), ...boxes.filter(one => one.boundary)]) {
    // A sheet's io are each a tag of its own, which stands level with
    // what it meets; the box they are listed in is only a list.
    if (box.boundary) {
      for (const socket of box.sockets) {
        if (attachedSockets.has(socket.id)) continue;
        const id = `io:${socket.id}`;
        ioOf.set(id, box.id);
        const width = Math.ceil(socket.name.length * 6.5 + 24);
        graphBoxes.push({
          id,
          frame: box.frame,
          pins: [{id: socket.id, side: ownSides.get(socket.id)}],
          // Tags stand as close as the pins they meet.
          clearance: 6,
          shape: sides => ({width, height: 18, pins: new Map([[socket.id, {side: sides.get(socket.id)!, at: 9}]])}),
        });
      }
      continue;
    }
    if (box.interruption) {
      const socket = box.sockets[0];
      box.label = short(socket.name, 32);
      const destination = box.continuation?.destination;
      const width =
        Math.ceil(
          Math.max(textWidth(box.label, "net-tag-label"), destination ? textWidth(destination, "flag-destination") : 0),
        ) + 24;
      const height = destination ? 32 : 18;
      box.width = width;
      box.height = height;
      graphBoxes.push({
        id: box.id,
        frame: box.frame,
        pins: [{id: socket.id, side: ownSides.get(socket.id)}],
        clearance: 6,
        shape: sides => ({
          width,
          height,
          pins: new Map([[socket.id, {side: sides.get(socket.id)!, at: height / 2}]]),
        }),
      });
      continue;
    }
    const symbol = box.symbol?.drawn ? box.symbol.def : null;
    if (symbol) {
      box.width = symbol.width;
      box.height = symbol.height;
      const instance = box.instance!;
      const value = instance.kind === "component" ? PF.valueOf(merged, instance) : "";
      const caption = [
        short(productName(box), 32),
        ...(value ? [short(value, 38)] : box.purposeLines.length ? [] : [box.identity!.type]),
        ...box.purposeLines,
      ];
      box.captionLines = caption;
      const captionWidth =
        Math.ceil(Math.max(...caption.map((line, i) => textWidth(line, i ? "node-subtitle" : "node-title")))) + 6;
      const captionHeight = caption.length * CAPTION_LINE + 4;
      const pins = new Map(
        box.sockets.map(socket => {
          const [x, y] = symbol.anchors[box.symbol!.anchors!.get(socket.id)!];
          const side = anchorSide(symbol, x, y);
          const along = side === "WEST" || side === "EAST" ? y : x;
          const depth =
            side === "WEST" ? x : side === "EAST" ? symbol.width - x : side === "NORTH" ? y : symbol.height - y;
          return [socket.id, {side, at: along, depth}];
        }),
      );
      const spill = Math.max(0, Math.ceil((captionWidth - symbol.width) / 2));
      graphBoxes.push({
        id: box.id,
        frame: box.frame,
        pins: box.sockets.map(socket => ({id: socket.id, side: pins.get(socket.id)!.side})),
        shape: () => ({
          width: symbol.width,
          height: symbol.height,
          pins,
          margin: {
            top: captionHeight + 12,
            left: Math.max(spill, tagRoom(box.id, "WEST")),
            right: Math.max(spill, tagRoom(box.id, "EAST")),
          },
        }),
      });
      continue;
    }
    // A connector is drawn as its contacts, one row each, and read
    // across: its mating face toward what it mates, its wires on the other
    // side, each contact's two ports on its one row. Where a contact's wire
    // lands on its mating port, its contacts face what they meet together.
    // Its name and type stand above it, as a symbol's do.
    const connector = box.connector;
    if (connector) {
      const caption = [short(productName(box), 32), box.identity!.type, ...box.purposeLines];
      box.captionLines = caption;
      const captionWidth =
        Math.ceil(Math.max(...caption.map((line, i) => textWidth(line, i ? "node-subtitle" : "node-title")))) + 6;
      const captionHeight = caption.length * CAPTION_LINE + 4;
      const spill = Math.max(0, Math.ceil((captionWidth - connector.width) / 2));
      const group = (face: boolean) => (connector.across ? (face ? "face" : "wires") : "contacts");
      box.width = connector.width;
      box.height = connector.contacts.length * CONTACT.row;
      graphBoxes.push({
        id: box.id,
        frame: box.frame,
        pins: connector.contacts.flatMap(({face, back}) => [
          {id: face.id, group: group(true)},
          ...(back ? [{id: back.id, group: group(false)}] : []),
        ]),
        ...(connector.across ? {apart: [["face", "wires"]] as [string, string][]} : {}),
        shape: sides => ({
          width: box.width!,
          height: box.height!,
          pins: new Map(
            connector.contacts.flatMap(({face, back}, row) =>
              [face, ...(back ? [back] : [])].map(socket => [
                socket.id,
                {side: sides.get(socket.id) || "WEST", at: CONTACT.row / 2 + row * CONTACT.row},
              ]),
            ),
          ),
          margin: {
            top: captionHeight + 12,
            left: Math.max(spill, tagRoom(box.id, "WEST", sides)),
            right: Math.max(spill, tagRoom(box.id, "EAST", sides)),
          },
        }),
      });
      continue;
    }
    // A part with a mating face it does not draw as a connector is still
    // read across: its mating face on one side, its wires on the other,
    // each face pin on the row of the pin behind it.
    const face = box.instance?.kind === "component" && !box.cable ? matingPorts(box.instance.path) : new Set<string>();
    const onFace = (socket: PF.Socket) =>
      socket.ports.some(port => {
        const name = merged.ports.get(port)?.name;
        return name !== undefined && face.has(name);
      });
    const readAcross = face.size > 0 && box.sockets.some(onFace) && !box.sockets.every(onFace);
    const shown = box.sockets.filter(socket => !attachedSockets.has(socket.id));
    // A cable reads from end a to end b, and what can turn turns to meet
    // it. Only a cable between parts that cannot turn, a symbol's pins, a
    // box's terminals, turns itself where they stand the other way round:
    // its two ends turn as one, so it never doubles back on itself.
    const turns = !!box.cable;
    const ends: [string, string][] = turns ? [["end:a", "end:b"]] : [];
    graphBoxes.push({
      id: box.id,
      frame: box.frame,
      pins: shown.map(socket => {
        if (turns)
          return {
            id: socket.id,
            group: `end:${socket.end === "b" ? "b" : "a"}`,
            prefer: socket.end === "b" ? ("EAST" as const) : ("WEST" as const),
          };
        if (readAcross) return {id: socket.id, group: onFace(socket) ? "face" : "wires"};
        if (groupOf.has(socket.id))
          return {
            id: socket.id,
            group: groupOf.get(socket.id),
            prefer: entered.has(socket.id) ? ("WEST" as const) : ("EAST" as const),
          };
        return {id: socket.id, side: box.junction ? undefined : ownSides.get(socket.id)};
      }),
      ...(readAcross ? {apart: [["face", "wires"]] as [string, string][]} : turns ? {apart: ends} : {}),
      shape: sides => cardShape(box, shown, sides),
    });
  }
  // A cable that meets anything that turns keeps its reading.
  const fixedPin = new Map(graphBoxes.flatMap(one => one.pins.map(pin => [pin.id, !!pin.side] as const)));
  for (const one of graphBoxes) {
    if (!one.apart?.some(([a]) => a === "end:a")) continue;
    if (one.pins.every(pin => (mates.get(pin.id) || []).every(other => fixedPin.get(other)))) continue;
    one.pins = one.pins.map(pin => ({id: pin.id, side: ownSides.get(pin.id)}));
    one.apart = undefined;
  }
  // The rows of a card, once each of its pins has a side.
  function cardShape(box: DrawnBox, shown: PF.Socket[], sides: ReadonlyMap<string, PF.Side>): Arrange.Shape {
    const side = (socket: PF.Socket) => sides.get(socket.id) || "WEST";
    const order = [...shown].sort((a, b) =>
      (a.physicalName || a.name).localeCompare(b.physicalName || b.name, undefined, {numeric: true}),
    );
    if (box.junction) {
      const pins = new Map(order.map(socket => [socket.id, {side: side(socket), at: 8, depth: 8}]));
      box.width = box.height = 16;
      return {width: 16, height: 16, pins};
    }
    const rowOf = new Map<string, number>(),
      used: Record<PF.Side, Set<number>> = {WEST: new Set(), EAST: new Set(), NORTH: new Set(), SOUTH: new Set()};
    if (box.cable)
      for (const socket of order)
        rowOf.set(
          socket.id,
          box.rows!.findIndex(row => row.name === socket.row),
        );
    const take = (socket: PF.Socket, row: number) => {
      rowOf.set(socket.id, row);
      used[side(socket)].add(row);
    };
    const grouped = !box.cable && order.some(socket => groupOf.has(socket.id));
    if (grouped)
      for (const one of ["WEST", "EAST"]) {
        let row = 0,
          last: string | null | undefined = null;
        const mine = order
          .filter(socket => side(socket) === one)
          .sort((a, b) =>
            String(groupOf.get(a.id)).localeCompare(String(groupOf.get(b.id)), undefined, {numeric: true}),
          );
        for (const socket of mine) {
          if (last !== null && groupOf.get(socket.id) !== last && !socket.disclosure) row++;
          take(socket, row++);
          last = groupOf.get(socket.id);
        }
      }
    if (!box.cable && !grouped)
      order.filter(socket => side(socket) === "WEST").forEach((socket, row) => take(socket, row));
    const across = (socket: PF.Socket) =>
      box.joins
        .map(join => (join.a.id === socket.id ? join.b : join.b.id === socket.id ? join.a : null))
        .find(other => other && side(other) === "WEST" && rowOf.has(other.id) && !used.EAST.has(rowOf.get(other.id)!));
    const east = order.filter(socket => side(socket) === "EAST");
    if (!box.cable && !grouped)
      for (const socket of east) {
        const other = across(socket);
        if (other) take(socket, rowOf.get(other.id)!);
      }
    for (const socket of east.filter(socket => !rowOf.has(socket.id))) {
      let row = 0;
      while (used.EAST.has(row)) row++;
      take(socket, row);
    }
    const placed = order.map(socket => ({socket, side: side(socket), row: rowOf.get(socket.id)!}));
    const rows = Math.max(0, ...placed.map(p => p.row + 1));
    const labelWidth = (side: PF.Side) =>
      Math.max(
        0,
        ...placed
          .filter(p => p.side === side)
          .map(p => Math.min((p.socket.label || p.socket.name).length, 28) * 6 + (p.socket.disclosure ? 12 : 0)),
      );
    // A join between two pins on one row, one each side, runs straight
    // across: only the others need a track of their own between the sides,
    // so a connector's contacts, face to back, make it no wider.
    const straight = (join: (typeof box.joins)[number]) =>
      rowOf.get(join.a.id) === rowOf.get(join.b.id) && side(join.a) !== side(join.b);
    const tracked = box.joins.filter(join => !straight(join)).length;
    const width = box.cable
      ? Math.max(96, ...box.rows!.map(row => row.name.length * 7 + 68))
      : Math.max(
          200,
          labelWidth("WEST") + labelWidth("EAST") + (box.joins.length ? 36 + Math.max(64, tracked * 12) : 48),
          ...[box.identity?.type || "", ...box.purposeLines].map(line => line.length * 6 + 24),
        );
    const height = box.cable ? rows * 24 + 24 : Math.max(92, rows * 24 + box.headerHeight + 8);
    box.width = width;
    box.height = height;
    return {
      width,
      height,
      pins: new Map(placed.map(({socket, side, row}) => [socket.id, {side, at: box.headerHeight + row * 24 + 3}])),
      margin: {left: tagRoom(box.id, "WEST", sides), right: tagRoom(box.id, "EAST", sides)},
    };
  }
  // A bridge, a jumper bar or a comb pushed into a row of terminals, is
  // one conductor that plugs into each terminal's bridge slot: the parts
  // it joins stand side by side on the rail, in the order of its places,
  // and it is drawn so. They stand in one column, nothing between them,
  // and its wires are one net, which runs along them as a comb, named
  // once for the part it is: each wire's own name is only its slot's.
  const slot = (socket: PF.Socket) =>
    socket.ports.some(port => {
      const one = merged.ports.get(port);
      return !!one && merged.mounted(one);
    });
  const edgesAt = new Map<string, PF.Edge[]>();
  for (const edge of edges)
    if (!attached.has(edge.id))
      for (const end of [edge.a, edge.b]) {
        const box = sockets.get(end)!.box;
        if (!edgesAt.has(box)) edgesAt.set(box, []);
        edgesAt.get(box)!.push(edge);
      }
  const far = (edge: PF.Edge, box: string) => sockets.get(sockets.get(edge.a)!.box === box ? edge.b : edge.a)!;
  const near = (edge: PF.Edge, box: string) => sockets.get(sockets.get(edge.a)!.box === box ? edge.a : edge.b)!;
  const isBridge = (box: DrawnBox) =>
    !box.boundary &&
    !box.connector &&
    (box.junction || box.joins.length > 0) &&
    (edgesAt.get(box.id) || []).length > 1 &&
    (edgesAt.get(box.id) || []).every(edge => far(edge, box.id).box !== box.id && slot(far(edge, box.id)));
  const bridges = new Set(boxes.filter(isBridge).map(box => box.id));
  const bridgeNet = new Map<string, string>();
  const bridgeName = new Map<string, string>();
  const strips: string[][] = [];
  const walked = new Set<string>();
  const byPlace = (box: string) =>
    [...(edgesAt.get(box) || [])].sort((a, b) =>
      (near(a, box).physicalName || near(a, box).name).localeCompare(
        near(b, box).physicalName || near(b, box).name,
        undefined,
        {numeric: true},
      ),
    );
  for (const first of bridges) {
    if (walked.has(first)) continue;
    const strip: string[] = [];
    const walk = (bridge: string) => {
      walked.add(bridge);
      strip.push(bridge);
      const ends = byPlace(bridge);
      for (const edge of ends) bridgeNet.set(edge.id, `bridge|${first}`);
      const part = boxes.find(box => box.id === bridge);
      if (part?.junction && part.instance && ends.length) bridgeName.set(ends[0].id, localName(part.instance.path));
      for (const edge of ends) {
        const there = far(edge, bridge).box;
        if (!bridges.has(there) && !strip.includes(there)) strip.push(there);
      }
      for (const edge of ends) {
        const there = far(edge, bridge).box;
        if (bridges.has(there) && !walked.has(there)) walk(there);
      }
    };
    walk(first);
    if (strip.length > 2) strips.push(strip);
  }
  // A bar's places all reach along the strip, so they face one way.
  for (const one of graphBoxes)
    if (bridges.has(one.id)) one.pins = one.pins.map(pin => ({id: pin.id, group: "bridge"}));
  const named = (group: string[]) => group.map(boxOf).filter((id): id is string => !!id);
  const flowHints = {
    chains: (hints?.chains || []).map(named),
    rows: ((horizontal ? hints?.rows : hints?.columns) || []).map(named),
    stacks: [...((horizontal ? hints?.columns : hints?.rows) || []).map(named), ...strips],
  };
  // A module drawn open is a frame under a head for its name.
  const frames: Arrange.Frame[] = (projection.frames || []).map(frame =>
    frame.function
      ? functionFrame(frame)
      : {id: frame.id, frame: frame.frame, padding: {top: 52, left: 24, bottom: 24, right: 24}},
  );
  const memoryKey = `${scope}|${projection.domain}|${frames.map(frame => frame.id).join(",")}`;
  const wired = (edge: PF.Edge) => edge.connections.some(id => merged.conductors.get(id)?.by === "conductor");
  const drawing = Arrange.arrange({
    direction: hints?.direction || "right",
    boxes: graphBoxes,
    frames,
    wires: edges
      .filter(edge => !attached.has(edge.id))
      .map(edge => ({
        id: edge.id,
        a: edge.a,
        b: edge.b,
        // A logical net may branch along its run. Conductors meet only
        // at their landings, even when several end on the same pin.
        net:
          bridgeNet.get(edge.id) ||
          (edge.nets.length && !wired(edge) ? `${edge.domain}|${[...edge.nets].sort().join(",")}` : undefined),
        ...((bridgeNet.has(edge.id) ? !bridgeName.has(edge.id) : edge.quiet)
          ? {}
          : {label: {width: Math.min((bridgeName.get(edge.id) || edge.label).length, 42) * 6, height: 14}}),
      })),
    hints: flowHints,
    previous: remembered.get(memoryKey),
  });
  remembered.set(memoryKey, drawing.memory);
  // The drawing as the sheet is drawn from it, a margin around it.
  const MARGIN = 35;
  const children: LaidNode[] = [];
  const lists = new Map<string, LaidNode>();
  for (const [id, placed] of drawing.boxes) {
    const io = ioOf.get(id);
    if (io) {
      let list = lists.get(io);
      if (!list) {
        list = {id: io, x: 0, y: 0, width: 0, height: 0, ports: []};
        lists.set(io, list);
        children.push(list);
      }
      for (const [pin, at] of placed.pins)
        list.ports!.push({
          id: pin,
          x: at.x + MARGIN - 3,
          y: at.y + MARGIN - 3,
          parentSide: at.side === "EAST" ? "WEST" : "EAST",
        });
      continue;
    }
    const box = boxes.find(one => one.id === id)!;
    const node: LaidNode = {
      id,
      x: placed.x + MARGIN,
      y: placed.y + MARGIN,
      width: placed.width,
      height: placed.height,
      ports: [...placed.pins].map(([pin, at]) => ({id: pin, x: at.x - placed.x - 3, y: at.y - placed.y - 3})),
    };
    if (box.captionLines) {
      const width =
        Math.ceil(Math.max(...box.captionLines.map((line, i) => textWidth(line, i ? "node-subtitle" : "node-title")))) +
        6;
      node.labels = [{id: "caption", x: (placed.width - width) / 2, y: -placed.margin.top, width}];
    }
    children.push(node);
  }
  const layout: Sheet = {
    id: "view",
    x: 0,
    y: 0,
    width: drawing.width + 2 * MARGIN,
    height: drawing.height + 2 * MARGIN,
    children,
    edges: [...drawing.wires].map(([id, wire]) => ({
      id,
      points: wire.points.map(p => shiftBy(p, MARGIN)),
      labels: wire.label ? [{x: wire.label.x + MARGIN, y: wire.label.y + MARGIN, text: bridgeName.get(id)}] : [],
      ...(bridgeNet.has(id) ? {bridge: bridgeNet.get(id)!.slice("bridge|".length)} : {}),
    })),
    frames: (projection.frames || [])
      .filter(frame => drawing.frames.has(frame.id))
      .map(frame => {
        const r = drawing.frames.get(frame.id)!;
        return {
          id: `frame:${frame.id}`,
          frame: frame.id,
          function: !!frame.function,
          x: r.x + MARGIN,
          y: r.y + MARGIN,
          width: r.width,
          height: r.height,
        };
      }),
    junctions: drawing.junctions.map(j => ({...shiftBy(j, MARGIN), wire: j.wire})),
  };
  // A parent net with one destination is a tag beside its pin.
  for (const item of attached.values()) {
    const {edge, parent, pin, label, length} = item;
    const node = layout.children.find(one => one.id === pin.box);
    const port = node?.ports?.find(one => one.id === pin.id);
    if (!node || !port) continue;
    const side = drawing.sides.get(pin.id) === "EAST" ? "EAST" : "WEST";
    const start = {x: node.x + port.x + 3, y: node.y + port.y + 3};
    const end = {x: start.x + (side === "WEST" ? -length : length), y: start.y};
    let list = layout.children.find(one => one.id === parent.box);
    if (!list) {
      list = {id: parent.box, x: 0, y: 0, width: 0, height: 0, ports: []};
      layout.children.push(list);
    }
    list.ports!.push({id: parent.id, x: end.x - 3, y: end.y - 3, parentSide: side});
    layout.edges.push({
      id: edge.id,
      points: [start, end],
      labels: label ? [{x: Math.min(start.x, end.x) + 10, y: start.y - 18, text: label}] : [],
    });
  }
  return {layout, boxes, edges, sockets};
}
// SVG paints in document order. Keep the original order within each
// layer, moving only lines that rise above their neighbours or return.
function wireOrder(lines: Element[], end: ChildNode) {
  const raised = new Set<Element>();
  return () => {
    let next: ChildNode = end;
    for (let i = lines.length - 1; i >= 0; i--) {
      const line = lines[i];
      if (!line.classList.contains("on-trace")) continue;
      if (line.nextSibling !== next) next.before(line);
      raised.add(line);
      next = line;
    }
    for (let i = lines.length - 1; i >= 0; i--) {
      const line = lines[i];
      if (line.classList.contains("on-trace")) continue;
      if (raised.delete(line)) next.before(line);
      next = line;
    }
  };
}

async function render(ctx: SheetContext, ticket: number) {
  // One domain's sheet, laid out from that domain's parts and lines only:
  // what the projection holds is what is arranged and what is drawn.
  const merged = ctx.merged,
    domain = ctx.domain;
  const shows = (socket: PF.Socket | undefined) => socket!.domain === domain;
  const projection = ctx.projection();
  renderDomainState(ctx);
  const {mark, stateOf, edgeState} = ctx;
  try {
    // How long the sheet took to lay out, for a profile to read.
    const started = performance.now();
    const {layout, boxes, edges, sockets} = await arrange(merged, projection, ctx.scope);
    performance.measure("pf:arrange", {start: started, detail: {scope: ctx.scope, domain}});
    if (ctx.stale(ticket)) return;
    // Geometry and lettering are fixed for the life of this sheet. Keep
    // references to its ink so a new pick changes only classes and order.
    const updates: (() => void)[] = [];
    let selected: SheetContext["selected"], highlight: Highlight;
    let tracedParts: Set<string>;
    const boundaryNets = new Set<string>();
    const picked = (path?: string) => selected.kind === "instances" && selected.id === path;
    const at = new Map<string, string[]>();
    for (const edge of edges)
      for (const id of [edge.a, edge.b]) {
        if (!at.has(id)) at.set(id, []);
        at.get(id)!.push(...edge.connections);
      }
    const tracePin = (element: Element, socket: PF.Socket) => {
      if (socket.nets.length === 1)
        traceTargets.set(element, {kind: "port", net: socket.nets[0], pins: socket.ports, visible: at.get(socket.id)});
    };
    const pickSocket = (path: string, socket: PF.Socket) => {
      if (socket.nets.length !== 1) return ctx.pick("instances", path);
      const net = socket.nets[0];
      if (!ctx.followPort) return ctx.select("instances", path, net);
      ctx.select("instances", path);
      ctx.followPort(net, socket.ports, at.get(socket.id));
    };
    const lit = (socket: PF.Socket) =>
      socket.nets.some(net => highlight.nets.has(net)) ||
      socket.ports.some(port => highlight.ports.has(port)) ||
      at.get(socket.id)?.some(id => highlight.connections.has(id));
    const onPins = (pins: PF.Socket[], ...items: Element[]) => {
      updates.push(() => {
        const on = pins.some(lit);
        for (const item of items) item.classList.toggle("highlight", on);
      });
    };
    // A sheet is drawn on the page's drawing, or on the canvas the
    // caller hands it: a module's sheet shown beside the tree.
    const canvas = ctx.canvas || PFUI.$("canvas");
    canvas.replaceChildren();
    // Frames first: a module drawn open stands behind its children, and
    // so does a function, its name and its doc at the top.
    const framesById = new Map<string, DrawnFrame>((projection.frames || []).map(frame => [frame.id, frame]));
    for (const frame of layout.frames || []) {
      const job = framesById.get(frame.frame!);
      if (job?.function) {
        const group = svg("g", {
          transform: `translate(${frame.x},${frame.y})`,
          "data-function": job.function.name,
          "data-function-id": job.id,
          class: "function",
        });
        const docLines = job.docLines!;
        const head = FUNCTION.head + docLines.length * FUNCTION.line + (docLines.length ? 6 : -4);
        group.append(
          svg("rect", {width: frame.width, height: frame.height, class: "function-frame"}),
          svg("path", {d: `M0,${head} H${frame.width}`, class: "function-rule"}),
          svg("text", {x: 16, y: 25, class: "node-title function-title"}, job.function.name),
        );
        docLines.forEach((line, i) =>
          group.appendChild(
            svg("text", {x: 16, y: FUNCTION.head + 8 + i * FUNCTION.line, class: "function-doc"}, line),
          ),
        );
        group.appendChild(svg("title", {}, said(job.function.name, "Function", job.function.doc, null)));
        canvas.appendChild(group);
        continue;
      }
      if (job?.location) {
        const path = job.location;
        const group = svg("g", {
          transform: `translate(${frame.x},${frame.y})`,
          "data-location": path,
          "data-open": path,
        });
        const rect = svg("rect", {width: frame.width, height: frame.height, class: "frame location-frame"});
        activate(rect, () => ctx.pick("instances", path));
        updates.push(() => rect.classList.toggle("selected", picked(path)));
        group.append(
          rect,
          svg("text", {x: 16, y: 24, class: "node-title"}, `+${localName(path)}`),
          svg("text", {x: 16, y: 39, class: "node-subtitle"}, PF.identity(merged.instances.get(path)).type),
          svg("title", {}, path),
        );
        canvas.appendChild(group);
        continue;
      }
      const path = frame.frame!,
        instance = merged.instances.get(path),
        identity = PF.identity(instance);
      const group = svg("g", {transform: `translate(${frame.x},${frame.y})`, "data-frame": path, "data-open": path});
      const rect = svg("rect", {
        width: frame.width,
        height: frame.height,
        class: `frame ${mark("instances", path)}`,
      });
      updates.push(() => rect.classList.toggle("selected", picked(path)));
      activate(rect, () => ctx.pick("instances", path));
      rect.setAttribute("aria-label", `${path} · ${identity.type}`);
      // The name stands where the control would be on a drawing without one.
      const inset = ctx.toggleFrame ? 36 : 16;
      group.append(
        rect,
        svg("text", {x: inset, y: 22, class: "node-title"}, short(localName(path), 28)),
        svg("text", {x: inset, y: 38, class: "node-subtitle"}, short(identity.type, 37)),
        svg(
          "title",
          {},
          said(
            path,
            identity.type,
            ctx.toggleFrame ? "Drawn open: its parts stand on this sheet" : null,
            CHANGES[mark("instances", path)],
          ),
        ),
      );
      // A drawing that cannot close a frame, a trace's, has no control for it.
      if (ctx.toggleFrame) group.appendChild(toggle(ctx, path, true, 8, 8));
      canvas.appendChild(group);
    }
    ctx.setLayout({width: Math.max(layout.width || 400, 400), height: Math.max(layout.height || 250, 250)});
    const edgeMap = new Map(edges.map(e => [e.id, e]));
    const routes = (layout.edges || []).filter(route => edgeMap.get(route.id)?.domain === domain);
    const crossing = crossings(routes, edgeMap, layout.junctions);
    // A line is on the focus when it builds one of the followed nets or is
    // one, and it is the subject when it, or the net it is, was chosen.
    const carrying = (edge: PF.Edge) =>
      edge.connections.some(id => highlight.connections.has(id)) ||
      (!edge.connections.length && edge.nets.some(id => highlight.nets.has(id)));
    // Open a whole interface first so the reader can pick which pin to
    // follow. A single line selects its own connection or net.
    const bindEdge = (group: Element, edge: PF.Edge) => {
      if (edge.fold) return () => ctx.toggleInterface?.(edge.fold!);
      const kind = edge.connections.length ? "connections" : "nets";
      const id = edge.connections[0] ?? edge.nets[0];
      traceTargets.set(group, {kind, id});
      return () => ctx.pick(kind, id);
    };
    const focusWire = (edge: PF.Edge, ink: Element[]) => {
      const on = carrying(edge);
      const chosen =
        (selected.kind === "connections" && edge.connections.includes(selected.id)) ||
        (selected.kind === "nets" && !edge.connections.length && edge.nets.includes(selected.id));
      for (const item of ink) {
        item.classList.toggle("highlight", on);
        item.classList.toggle("selected", chosen);
      }
      return on || chosen;
    };
    const lines: SVGGElement[] = [];
    // Wires of one net that leave one pin share where their name is
    // written: it is written there once.
    const written = new Set<string>();
    for (const route of routes) {
      const edge = edgeMap.get(route.id)!,
        state = edgeState(edge);
      const group = svg("g", {
        "data-edge-id": edge.id,
        "data-connections": edge.connections.join(" "),
        "data-nets": edge.nets.join(" "),
        ...(route.bridge ? {"data-bridge": route.bridge} : {}),
      });
      const pickEdge = bindEdge(group, edge);
      const hint = edge.fold ? `Expand ${edge.label} · ${edge.nets.length} nets` : edge.label;
      const ink = svg("g");
      group.appendChild(ink);
      {
        const d = crossing.paths.get(route)!,
          classes = `edge ${edge.domain} ${state}${edge.fold ? " interface-link" : ""}`;
        if (edge.domain === "electrical") paintWire(ink, d, classes, PF.edgeColour(merged, edge, ctx.scope));
        else ink.append(svg("path", {d, class: classes}));
        const hit = svg("path", {
          d,
          class: "edge-hit",
          "aria-label": hint,
        });
        activate(hit, pickEdge);
        group.appendChild(hit);
      }
      for (const label of route.labels || []) {
        const place = `${label.text || short(edge.label)}@${Math.round(label.x)},${Math.round(label.y)}`;
        if (written.has(place)) continue;
        written.add(place);
        const text = svg("text", {x: label.x, y: label.y + 11, class: "edge-label"}, label.text || short(edge.label));
        text.addEventListener("click", pickEdge);
        group.appendChild(text);
      }
      // What the line's look says, in words: nothing built on it, a
      // colour nobody stated, what a comparison found.
      const look: Partial<PF.WireColour> = edge.domain === "electrical" ? PF.edgeColour(merged, edge, ctx.scope) : {};
      const net = PF.words(edge.domain).net;
      const what = edge.connections.length
        ? PF.connectionKind(merged.conductors.get(edge.connections[0]), merged)
        : net.charAt(0).toUpperCase() + net.slice(1);
      group.appendChild(
        svg(
          "title",
          {},
          said(
            hint,
            edge.fold ? edge.nets.map(ctx.netLabel).join("\n") : what,
            look.logical
              ? `Nothing built: drawn as its ${net}`
              : look.copper
                ? look.label
                : look.label === "Colour unspecified"
                  ? "Colour not stated"
                  : null,
            CHANGES[state],
          ),
        ),
      );
      const strokes = [...ink.querySelectorAll(".edge")];
      updates.push(() => group.classList.toggle("on-trace", focusWire(edge, strokes)));
      lines.push(group);
      canvas.appendChild(group);
    }
    // Junctions belong to the wires they sit on, so they stand back or
    // stand forward with them rather than as one layer of their own.
    const marks = svg("g", {class: "crossing-marks"});
    const raisedMarks = svg("g", {class: "crossing-marks on-trace"});
    updates.push(wireOrder(lines, marks));
    for (const junction of crossing.junctions) {
      const colour = junction.edge.domain === "electrical" ? PF.edgeColour(merged, junction.edge, ctx.scope) : null;
      const dot = svg("circle", {
        cx: junction.x,
        cy: junction.y,
        r: 4,
        class: `junction-dot edge ${junction.edge.domain} ${edgeState(junction.edge)}`,
        ...(colour?.inks && !edgeState(junction.edge) ? {style: `fill:${colour.inks[0]}`} : {}),
      });
      dot.appendChild(svg("title", {}, "Connected junction"));
      dot.addEventListener("click", bindEdge(dot, junction.edge));
      marks.appendChild(dot);
      updates.push(() => {
        const layer = focusWire(junction.edge, [dot]) ? raisedMarks : marks;
        if (dot.parentNode !== layer) layer.appendChild(dot);
      });
    }
    canvas.append(marks, raisedMarks);
    const boxMap = new Map(boxes.map(box => [box.id, box]));
    for (const placed of layout.children || []) {
      const box = boxMap.get(placed.id)!,
        path = box.instance?.path;
      const symbol = box.symbol?.drawn ? box.symbol.def : null;
      // A module's box, all of it, is entered by a double click.
      const group = svg("g", {
        transform: `translate(${placed.x},${placed.y})`,
        "data-instance": box.id,
        "data-symbol": symbol ? box.symbol!.name : "",
        ...(box.unit ? {"data-unit": box.unit} : {}),
        ...(box.instance?.kind === "module" && !box.boundary ? {"data-open": path} : {}),
      });
      let shape: SVGElement | null = null,
        art: SVGElement | null = null;
      updates.push(() => {
        const chosen = picked(path);
        // Each parent tag belongs to one boundary of the scope. A trace
        // through a different boundary must leave this one dim.
        const onPort = box.boundary
          ? box.sockets.some(socket => socket.nets.some(net => boundaryNets.has(net)))
          : box.shared
            ? box.sockets.some(lit)
            : !!path && tracedParts.has(path);
        const onSocket = box.sockets.some(lit);
        const on = chosen || onPort || onSocket || box.joins.some(join => highlight.nets.has(join.net));
        group.classList.toggle("on-trace", on);
        shape?.classList.toggle("selected", chosen);
        shape?.classList.toggle("highlight", box.junction ? onSocket : onPort && !symbol && !box.connector);
        art?.classList.toggle("highlight", onPort && box.sockets.length <= 2);
      });
      // A wire's flag is another way to pick that wire. A shared
      // logical flag still picks the net.
      if (box.interruption) {
        const p = (placed.ports || [])[0],
          socket = box.sockets[0],
          wire = box.continuation;
        if (p && shows(socket)) {
          const y = p.y + 3,
            east = p.x + 3 > placed.width / 2,
            w = placed.width,
            h = placed.height / 2 - 1,
            tip = 9;
          const flag = east
            ? `M${w},${y - h} H${tip} L0,${y} L${tip},${y + h} H${w} Z`
            : `M0,${y - h} H${w - tip} L${w},${y} L${w - tip},${y + h} H0 Z`;
          const anchor = {x: east ? w - 7 : 7, "text-anchor": east ? "end" : "start"};
          const title = said(
            socket.name,
            wire?.destination,
            `Continues in ${goesOn(box)}`,
            socket.nets.map(ctx.netLabel).join("\n"),
          );
          const point = svg("g", {
            class: `interruption ${socket.domain} ${stateOf("nets", socket.nets)}`,
            "data-interruption": box.net,
            ...(wire ? {"data-flag-conductor": wire.conductor} : {}),
            "aria-label": title,
          });
          point.append(
            svg("title", {}, title),
            svg("path", {d: flag, class: "interruption-flag"}),
            svg("text", {...anchor, y: y + (wire ? -2.5 : 3.5), class: "net-tag-label"}, box.label),
          );
          if (wire) point.appendChild(svg("text", {...anchor, y: y + 10, class: "flag-destination"}, wire.destination));
          onPins([socket], point);
          activate(point, () => (wire ? ctx.pick("connections", wire.conductor) : ctx.pick("nets", box.net!)));
          group.appendChild(point);
        }
        canvas.appendChild(group);
        continue;
      }
      if (box.boundary) {
        for (const p of placed.ports || []) {
          if (!shows(sockets.get(p.id))) continue;
          const socket = sockets.get(p.id)!,
            x = p.x + 3,
            y = p.y + 3,
            east = p.parentSide ? p.parentSide === "WEST" : x > placed.width / 2,
            sign = east ? -1 : 1;
          const tag = svg("g", {
            class: `parent-net ${socket.domain} ${stateOf("nets", socket.nets)}`,
            "data-parent-net": socket.id,
            "aria-label": `${socket.name} · connection to parent drawing`,
          });
          tag.appendChild(
            svg("path", {d: `M${x + sign * 6},${y - 4} L${x},${y} L${x + sign * 6},${y + 4}`, class: "net-tag-tip"}),
          );
          tag.appendChild(
            svg(
              "text",
              {x: x + sign * 11, y: y + 3.5, "text-anchor": east ? "end" : "start", class: "net-tag-label"},
              socket.name,
            ),
          );
          tag.appendChild(svg("circle", {cx: x, cy: y, r: 0, class: "socket boundary-anchor"}));
          tag.appendChild(
            svg(
              "title",
              {},
              `${socket.name}\nContinues in the parent drawing\n${socket.nets.map(ctx.netLabel).join("\n")}`,
            ),
          );
          tracePin(tag, socket);
          onPins([socket], tag);
          group.appendChild(tag);
        }
        canvas.appendChild(group);
        continue;
      }
      const frameHeight = placed.height;
      const rect = box.junction
        ? null
        : svg("rect", {
            width: placed.width,
            height: frameHeight,
            rx: 0,
            class: `box ${symbol || box.connector ? "symbol-frame" : box.instance?.aspects?.assembly ? "assembly" : ""} ${box.boundary ? "boundary" : ""} ${mark("instances", path!)}`,
          });
      if (rect && path) {
        activate(rect, () => ctx.pick("instances", path));
        rect.setAttribute(
          "aria-label",
          `${path} · ${box.boundary ? `${box.field} connections to parent` : box.identity!.type}`,
        );
      }
      if (rect) shape = group.appendChild(rect);
      // Any module can be drawn open in place. Its control goes on last,
      // over the head band a highlight fills.
      const opener =
        ctx.toggleFrame && box.instance?.kind === "module" && !box.boundary && !box.shared
          ? toggle(ctx, path!, false, placed.width - 26, 8)
          : null;
      // Pins of one node share their spine, so a followed or changed link
      // is drawn over the quiet ones rather than under them.
      // How far into the box a pin's label reaches, which is where its
      // internal connection begins.
      const labelOf = (socket: PF.Socket) => short(socket.label || socket.name, 28);
      const routes = internalRoutes(box, placed, id => 18 + labelOf(sockets.get(id)!).length * 6);
      const joins: SVGGElement[] = [];
      const changed = ({net}: Join) => Number(!!mark("nets", net));
      for (const {id, net, a, b} of [...box.joins]
        .filter(join => shows(join.a) && !box.connector)
        .sort((x, y) => changed(x) - changed(y))) {
        const d = routes.get(id)!;
        const wire = svg("path", {
          d,
          class: `edge internal-connection ${a.domain} ${mark("nets", net)}`,
          "data-net-id": net,
          "data-join": id,
        });
        const hit = svg("path", {d, class: "edge-hit", "aria-label": `${box.identity!.type} · ${a.name} to ${b.name}`});
        traceTargets.set(hit, {kind: "nets", id: net});
        activate(hit, () => ctx.pick("instances", path!));
        const join = svg("g");
        join.append(wire, hit);
        group.appendChild(join);
        joins.push(join);
        updates.push(() => {
          const on = highlight.nets.has(net);
          wire.classList.toggle("highlight", on);
          join.classList.toggle("on-trace", on);
        });
      }
      if (joins.length > 1) updates.push(wireOrder(joins, group.appendChild(document.createComment("joins"))));
      // A drawing with no card is named above it, centred.
      const captionAbove = () => {
        const label = placed.labels?.find(l => l.id === "caption");
        const at = {x: (label?.x ?? 0) + (label?.width ?? placed.width) / 2, y: (label?.y ?? -40) + 12};
        box.captionLines!.forEach((line, i) => {
          const text = svg(
            "text",
            {
              x: at.x,
              y: at.y + i * CAPTION_LINE,
              "text-anchor": "middle",
              class: `${i ? "node-subtitle" : "node-title"} caption`,
            },
            line,
          );
          text.addEventListener("click", () => ctx.pick("instances", path!));
          group.appendChild(text);
        });
      };
      if (symbol) {
        art = paint(symbol, group, mark("instances", path!));
        captionAbove();
        group.appendChild(
          svg(
            "title",
            {},
            said(path!, captionOf(box), `Drawn as ${box.symbol!.name}`, CHANGES[mark("instances", path!)]),
          ),
        );
      } else if (box.connector) {
        captionAbove();
        group.appendChild(svg("title", {}, said(path!, captionOf(box), null, CHANGES[mark("instances", path!)])));
      } else if (box.cable) {
        if (box.product)
          group.append(
            svg("text", {class: "node-title", x: placed.width / 2, y: 14, "text-anchor": "middle"}, productName(box)),
          );
        group.append(svg("title", {}, said(path!, box.identity!.type, null, CHANGES[mark("instances", path!)])));
      } else if (!box.junction) {
        // A selected header fills the space just inside the frame.
        const band = box.purposeLines.length * 14 + 55,
          w = placed.width,
          i = 0.75;
        group.append(
          svg("path", {class: "node-header", d: `M${i},${band} V${i} H${w - i} V${band} Z`}),
          svg("path", {class: "node-rule", d: `M0,${band} H${w}`}),
        );
        const subtitle = box.boundary ? `${localName(path!)} · ${box.field}` : box.identity!.type;
        group.append(
          svg(
            "text",
            {x: 12, y: 24, class: "node-title"},
            short(box.boundary ? `${box.field} · to parent` : productName(box), 28),
          ),
          svg(
            "text",
            {x: 12, y: 43, class: "node-subtitle"},
            short(`${subtitle}${mark("instances", path!) ? ` · ${mark("instances", path!)}` : ""}`, 37),
          ),
          svg("title", {}, said(path!, subtitle, box.identity!.purpose, CHANGES[mark("instances", path!)])),
        );
        box.purposeLines.forEach((line, i) =>
          group.appendChild(svg("text", {x: 12, y: 61 + i * 14, class: "node-subtitle node-purpose"}, line)),
        );
      }
      // A wire ends flush on the box, so a port is the row it lands on
      // rather than a mark on the frame: the rows are ruled like a table and
      // the row itself is what a reader points at to follow its node.
      const rows = [...new Set((placed.ports || []).map(p => p.y + 3))].sort((a, b) => a - b);
      if (!symbol && !box.junction && !box.connector)
        rows
          .slice(1)
          .forEach((y, i) =>
            group.appendChild(
              svg("path", {class: "node-rule pin-rule", d: `M0,${(rows[i] + y) / 2} H${placed.width}`}),
            ),
          );
      if (box.junction) {
        const state = stateOf(
          "nets",
          box.sockets.flatMap(s => s.nets),
        );
        const dot = svg("circle", {
          cx: placed.width / 2,
          cy: placed.height / 2,
          r: 4,
          class: `junction-dot ${box.sockets[0]?.domain || ""} ${state}`,
        });
        // A part drawn as a junction is still a part: its dot selects it.
        if (box.instance) {
          activate(dot, () => ctx.pick("instances", path!));
          dot.setAttribute("aria-label", `${path} · ${box.identity?.type || "junction"}`);
          dot.appendChild(
            svg("title", {}, `${localName(path!)}${box.identity?.type ? ` · ${box.identity.type}` : ""}`),
          );
        }
        shape = group.appendChild(dot);
      }
      if (box.cable || box.connector) {
        if (box.cable) drawCable(box, placed, group);
        else drawConnector(box, placed, group);
        if (opener) group.appendChild(opener);
        canvas.appendChild(group);
        continue;
      }
      for (const p of placed.ports || []) {
        if (!shows(sockets.get(p.id))) continue;
        const socket = sockets.get(p.id)!;
        const [x, y] = [p.x + 3, p.y + 3],
          east = x > placed.width / 2;
        const text = socket.label || socket.name;
        // A port is pointed at by its label, so the card's body between
        // the labels still selects the card.
        const disclosure = socket.disclosure;
        const inset = disclosure ? 24 : 12;
        const reach = Math.min(disclosure ? placed.width : placed.width / 2, Math.min(text.length, 28) * 6 + inset + 8);
        const region =
          symbol || box.junction
            ? {x: x - 7, y: y - 7, width: 14, height: 14}
            : {x: east ? placed.width - reach : 0, y: y - 12, width: reach, height: 24};
        // A port on the followed node lights its half of the row on
        // the active ground, with a lime bar on the card's edge, as a table
        // row on it does. Neither takes a click.
        const ink: Element[] = [];
        const addInk = (element: SVGElement) => ink.push(group.appendChild(element));
        // The plate lies under the pin's label, from the card's edge, the
        // same on every card.
        if (!symbol && !box.junction)
          addInk(
            svg("rect", {
              x: east ? placed.width - reach : 0,
              y: y - 12,
              width: reach,
              height: 24,
              class: "socket-band",
            }),
          );
        const row = svg("rect", {
          ...region,
          class: `socket ${symbol || box.junction ? "anchor" : "row"} ${socket.domain} ${stateOf("ports", socket.ports) || stateOf("nets", socket.nets)}`,
          "data-port-id": socket.ports[0] || "",
          "aria-label": socket.ports[0] || `${box.id} ${socket.name}`,
        });
        // Select the part and light just the connections at this pin.
        const owner = path;
        if (owner && (!disclosure || disclosure.open)) {
          tracePin(row, socket);
          activate(row, () => pickSocket(owner, socket));
        }
        row.appendChild(svg("title", {}, `${text}\n${socket.nets.map(ctx.netLabel).join("\n")}`));
        group.appendChild(row);
        if (!symbol && !box.junction)
          addInk(
            svg("rect", {
              x: east ? placed.width - 4 : 0,
              y: y - 12,
              width: 4,
              height: 24,
              class: "socket-bar",
            }),
          );
        if (disclosure && ctx.toggleInterface) {
          const {id, name, open} = disclosure;
          const hint = `${open ? "Collapse" : "Expand"} ${name}`;
          // The entire folded row opens. Once open, leave the pin label
          // to select the pin and put the minus beside it.
          const control = open
            ? svg("rect", {
                x: east ? placed.width - 22 : 2,
                y: y - 11,
                width: 20,
                height: 22,
                fill: "transparent",
              })
            : row;
          if (open) {
            control.appendChild(svg("title", {}, hint));
            group.appendChild(control);
          }
          control.classList.add("interface-toggle");
          control.setAttribute("data-interface", name);
          control.setAttribute("aria-label", open ? hint : `Expand ${text}`);
          control.setAttribute("aria-expanded", String(open));
          activate(control, () => ctx.toggleInterface!(id));
          group.appendChild(
            svg("path", {
              class: "interface-mark",
              transform: `translate(${east ? placed.width - 12 : 12},${y})`,
              d: open ? "M-4 0 H4" : "M-4 0 H4 M0 -4 V4",
            }),
          );
        }
        if (symbol) {
          const side = anchorSide(symbol, x, y);
          const label = {
            WEST: {x: x + 8, y: y - 5, "text-anchor": "start"},
            EAST: {x: x - 8, y: y - 5, "text-anchor": "end"},
            NORTH: {x: x + 7, y: y + 13, "text-anchor": "start"},
            SOUTH: {x: x + 7, y: y - 7, "text-anchor": "start"},
          }[side];
          const contactLabel = box.instance!.kind === "component" ? socket.physicalName || socket.name : text;
          // A place made by mounting, a bridge shaft or a rail foot, is
          // drawn by the shape itself and has no marking to print; nor is
          // a pin of a drawing that writes its own names and numbers, or
          // whose shape says which pin is which.
          const built = PF.typeRecord(merged.design, box.instance!.type)?.construction || [];
          const marked = (port: string) => {
            const name = merged.ports.get(port)?.name;
            return name !== undefined && built.includes(name);
          };
          if (symbol.labels !== false && (!socket.ports.length || !socket.ports.every(marked)))
            group.appendChild(svg("text", {...label, class: "socket-label anchor-label"}, short(contactLabel, 28)));
        } else if (!box.junction)
          addInk(
            svg(
              "text",
              {
                x: east ? placed.width - inset : inset,
                y: p.y + 7,
                "text-anchor": east ? "end" : "start",
                class: "socket-label",
              },
              labelOf(socket),
            ),
          );
        onPins([socket], row, ...ink);
      }
      // The lines of a junction meet on its dot, where its ports are too:
      // the dot, which selects the part, stays on top of them.
      const dot = box.junction && group.querySelector(":scope > circle.junction-dot");
      if (dot) group.appendChild(dot);
      if (opener) group.appendChild(opener);
      canvas.appendChild(group);
    }
    // A cable's rows: each conductor runs straight through its row, in its
    // own colour, the screen dashed; its id inside the cable sits on the
    // line; a twisted pair is marked where its two rows cross. A row is
    // that conductor, to click and to follow.
    function drawCable(box: DrawnBox, placed: LaidNode, group: SVGGElement) {
      const at = new Map(
        (placed.ports || []).map(port => [`${sockets.get(port.id)?.row}#${sockets.get(port.id)?.end}`, port.y + 3]),
      );
      const centre = placed.width / 2,
        twist = 14;
      const rowsOf = box
        .rows!.map(row => ({...row, y: at.get(`${row.name}#a`) ?? at.get(`${row.name}#b`)}))
        .filter((row): row is PF.CableRow & {y: number} => row.y !== undefined);
      // Paint the hover background below the wire, number and pair crossing.
      const hits = svg("g");
      group.appendChild(hits);
      for (const [n, row] of rowsOf.entries()) {
        const one = merged.conductors.get(row.id);
        const ink = svg("g");
        group.appendChild(ink);
        const gap = row.name.length * 3.5 + 8,
          paired = row.pair && rowsOf[n + 1]?.pair === row.pair,
          partner = row.pair && rowsOf[n - 1]?.pair === row.pair;
        const classes = `edge cable-row ${row.screen ? "screen-row" : ""} ${mark("connections", row.id)}`;
        const look = PF.edgeColour(merged, {connections: [row.id]});
        const right = paired || partner ? centre + gap + twist : centre + gap;
        for (const d of [`M 0 ${row.y} H ${centre - gap}`, `M ${right} ${row.y} H ${placed.width}`]) {
          if (row.screen) ink.appendChild(svg("path", {d, class: classes, "stroke-dasharray": "5 4"}));
          else paintWire(ink, d, classes, look);
        }
        const label = group.appendChild(
          svg(
            "text",
            {
              x: centre,
              y: row.y + 4,
              "text-anchor": "middle",
              class: "socket-label cable-row-label",
            },
            row.name,
          ),
        );
        // The two rows of a pair cross between the label and the line.
        if (paired) {
          const y2 = rowsOf[n + 1].y,
            x0 = centre + gap,
            x1 = x0 + twist;
          group.appendChild(
            svg("path", {
              d: `M ${x0} ${row.y} C ${x0 + twist / 2} ${row.y}, ${x0 + twist / 2} ${y2}, ${x1} ${y2} M ${x0} ${y2} C ${x0 + twist / 2} ${y2}, ${x0 + twist / 2} ${row.y}, ${x1} ${row.y}`,
              class: "cable-twist",
              "data-pair": String(row.pair),
            }),
          );
        }
        const hit = svg("rect", {
          x: 0,
          y: row.y - 12,
          width: placed.width,
          height: 24,
          class: "socket row cable-row-hit",
          "data-conductor": row.id,
          "aria-label": `${localName(box.cable!)} ${row.name}`,
        });
        activate(hit, () => ctx.pick("connections", row.id));
        hit.appendChild(
          svg(
            "title",
            {},
            said(
              `${PF.connectionName(merged, row.id)}${row.screen ? " · screen" : ""}${row.pair ? ` · twisted pair ${row.pair}` : ""}`,
              one ? ctx.netLabel(PF.netOf(merged, one)) : null,
              CHANGES[mark("connections", row.id)],
            ),
          ),
        );
        hits.appendChild(hit);
        const strokes = [...ink.querySelectorAll(".edge")];
        updates.push(() => {
          const on = highlight.connections.has(row.id);
          const chosen = selected.kind === "connections" && selected.id === row.id;
          hit.classList.toggle("highlight", on);
          label.classList.toggle("highlight", on);
          for (const stroke of strokes) {
            stroke.classList.toggle("highlight", on);
            stroke.classList.toggle("selected", chosen);
          }
        });
      }
    }
    // A connector's rows: each contact read from the side its wire comes
    // in on: the stub with the contact's name over it, then the contact, a
    // pin's circle or a socket's cup, at the edge its mate meets. The two
    // ports of a contact are the two halves of its row, the wire's and the
    // mate's, each to point at and follow on its own. A contact with no
    // port behind it is met only at its face: its mark faces that port.
    function drawConnector(box: DrawnBox, placed: LaidNode, group: SVGGElement) {
      const {contacts, gender, other, stub} = box.connector!,
        path = box.instance!.path,
        w = placed.width,
        adapter = other !== undefined;
      const at = new Map((placed.ports || []).map(port => [port.id, {x: port.x + 3, y: port.y + 3}]));
      const east = (socket: PF.Socket) => at.get(socket.id)!.x > w / 2;
      // Where the stub ends: at the circle's or the cup's near side. An
      // adapter's starts at its other face's mark.
      const depth = (one: Gender | null | undefined) =>
        one === "male" ? 2 * CONTACT.pin : one === "female" ? CONTACT.cup : 0;
      const reach = w - depth(gender),
        start = adapter ? depth(other) : 0;
      for (const {pin, label, face, back} of contacts) {
        if (!at.has(face.id) || !shows(face)) continue;
        const y = at.get(face.id)!.y;
        const fromEast = back ? east(back) : !east(face);
        const x = (along: number) => round(fromEast ? w - along : along);
        const row = svg("g", {
          class: "contact",
          "data-contact": pin,
          "data-gender": gender || "unstated",
          "data-wire-side": fromEast ? "EAST" : "WEST",
        });
        const split = adapter ? w / 2 : stub;
        const halves: [PF.Socket, number, number][] = back
          ? [
              [back, 0, split],
              [face, split, w],
            ]
          : [[face, 0, w]];
        for (const [socket, from, to] of halves) {
          const left = Math.min(x(from), x(to)),
            width = Math.abs(x(to) - x(from));
          const band = row.appendChild(svg("rect", {x: left, y: y - 12, width, height: 24, class: "socket-band"}));
          const hit = svg("rect", {
            x: left,
            y: y - 12,
            width,
            height: 24,
            class: `socket row ${socket.domain} ${stateOf("ports", socket.ports) || stateOf("nets", socket.nets)}`,
            "data-port-id": socket.ports[0] || "",
            "aria-label": socket.ports[0] || `${box.id} ${socket.name}`,
          });
          tracePin(hit, socket);
          activate(hit, () => pickSocket(path, socket));
          hit.appendChild(svg("title", {}, `${label} · ${socket.name}\n${socket.nets.map(ctx.netLabel).join("\n")}`));
          onPins([socket], band, hit);
          row.appendChild(hit);
        }
        const art = svg("g", {class: `symbol contact-art ${mark("instances", path)}`});
        art.appendChild(svg("path", {d: `M${x(start)},${y} H${x(reach)}`, class: "contact-stub"}));
        // A contact's mark at an edge of its row, open toward that edge:
        // `inward` the way back from it, +1 from the row's start, -1 from
        // its end.
        const contact = (one: Gender | null | undefined, edge: number, inward: number) => {
          if (one === "male") {
            const r = CONTACT.pin,
              c = edge + inward * r;
            art.appendChild(
              svg("path", {
                d: `M${x(c - r)},${y} A${r},${r} 0 1 0 ${x(c + r)},${y} A${r},${r} 0 1 0 ${x(c - r)},${y}`,
                class: "contact-pin fill-surface",
              }),
            );
          }
          if (one === "female") {
            const r = CONTACT.cup;
            art.appendChild(
              svg("path", {
                d: `M${x(edge)},${y - r} A${r},${r} 0 0 ${(inward < 0) !== fromEast ? 0 : 1} ${x(edge)},${y + r}`,
                class: "contact-socket",
              }),
            );
          }
        };
        contact(gender, w, -1);
        if (adapter) contact(other, 0, 1);
        const number = svg(
          "text",
          {
            x: adapter ? round(w / 2) : x(stub - 2),
            y: y - 4,
            "text-anchor": adapter ? "middle" : fromEast ? "start" : "end",
            class: "contact-number contact-label",
          },
          label,
        );
        row.append(art, number);
        onPins(back ? [face, back] : [face], row, art, number);
        group.appendChild(row);
      }
    }
    const refresh = () => {
      selected = ctx.selected;
      highlight = ctx.highlight;
      const idx = highlight.snapshot === "previous" ? ctx.old : ctx.current;
      tracedParts = PF.tracedParts(idx, highlight.ports, ctx.domains);
      boundaryNets.clear();
      for (const id of highlight.ports) {
        const port = idx?.ports.get(id);
        if (port?.domain === domain && PF.within(port.instance, ctx.scope)) boundaryNets.add(port.net);
      }
      for (const update of updates) update();
    };
    refresh();
    ctx.finish(ticket, {view: "schematic"}, refresh);
  } catch (error) {
    if (!ctx.stale(ticket)) console.error(error);
  }
}
// The one control that opens or closes one module's box in place. It
// changes what this sheet draws and nothing else: no selection, no file.
function toggle(
  ctx: Pick<SheetContext, "toggleFrame" | "affected">,
  path: string,
  open: boolean,
  x: number,
  y: number,
) {
  const control = svg("g", {
    class: "frame-toggle",
    "data-frame-toggle": path,
    "data-frame-open": String(open),
    transform: `translate(${x},${y})`,
  });
  const changed = !open && ctx.affected?.has(path);
  if (changed) control.setAttribute("data-affected", "true");
  const hint = changed ? " · Changes inside" : "";
  control.append(
    svg("rect", {width: 18, height: 18, class: "frame-toggle-box"}),
    svg("path", {d: open ? "M 5 9 H 13" : "M 5 9 H 13 M 9 5 V 13", class: "frame-toggle-mark"}),
    svg("title", {}, `${open ? "Close" : "Open"} ${localName(path)} in place${hint}`),
  );
  control.setAttribute("aria-label", `${open ? "Close" : "Open"} ${path} in place${hint}`);
  activate(control, (event?: Event) => {
    event?.stopPropagation?.();
    ctx.toggleFrame!(path);
  });
  return control;
}

export {render, arrange, paint, paintWire, crossings};

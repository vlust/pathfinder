/* The schematic sheet: what is connected to what, laid out by ELK.
 *
 * This drawing answers what is connected to what. Where the hardware physically
 * sits is the layout's subject, and the two never share a coordinate system — they share the
 * instances, ports, and conductors they are both drawings of.
 */
// @ts-nocheck
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import ELK from "../elk.bundled.cjs";
const {svg, activate, short, localName, domainLabel, wrapText, roundedPath, cachedLayout, CHANGES, said, ticks, paint} =
  PFUI;
// How far a wire's corner is eased, in drawing units: enough to read as a
// bend in a conductor, small enough that neighbouring runs stay parallel.
// A line bends on a wide easing, so it reads as a line against the square
// cards it joins and never as the edge of one.
const CORNER = 14;
const round = value => Math.round(value * 100) / 100;
// A caption stacks a mono name over sans lines; the sans face stands taller
// above its baseline, so the lines are spaced for it rather than for mono.
const CAPTION_LINE = 15;
const layOut = cachedLayout(new ELK());
// How wide a line of text is drawn in a class, so the layouter keeps the
// room the caption takes and no more. A sheet not on screen measures
// nothing, and a monospace estimate stands in.
const measured = new Map();
function textWidth(text, cls) {
  const key = `${cls}\n${text}`;
  if (!measured.has(key)) {
    const node = svg("text", {class: cls, visibility: "hidden"}, text);
    document.getElementById("canvas").appendChild(node);
    const width = node.getComputedTextLength();
    node.remove();
    if (!width) return String(text).length * 7.8;
    measured.set(key, width);
  }
  return measured.get(key);
}
const anchorSide = PF.anchorSide;
const captionOf = box => `${box.identity.type}${box.identity.purpose ? ` · ${box.identity.purpose}` : ""}`;
// An interruption point: a flag as long as the net's name in it.
const POINT = {height: 18, y: 9};
// Where a net goes on from an interruption point: the other functions it
// is in, an io of the sheet, a part that stands in no function.
const goesOn = box => box.to.map(one => (one.kind === "io" ? `io ${one.name}` : one.name)).join(" · ");
// A function's frame: its name at the top and its doc under it, wrapped to
// a measure the frame is made wide enough for, before its parts.
const FUNCTION = {measure: 64, line: 14, head: 40};
function functionNode(frame) {
  const lines = [];
  for (const paragraph of PF.paragraphs(frame.function.doc || "")) {
    if (lines.length) lines.push("");
    lines.push(...wrapText(paragraph, FUNCTION.measure));
  }
  frame.docLines = lines;
  const top = FUNCTION.head + lines.length * FUNCTION.line + (lines.length ? 18 : 8);
  const width =
    Math.max(textWidth(frame.function.name, "node-title"), ...lines.map(line => textWidth(line, "function-doc"))) + 48;
  return {
    id: `frame:${frame.id}`,
    frame: frame.id,
    function: true,
    children: [],
    layoutOptions: {
      "elk.padding": `[top=${top},left=24,bottom=24,right=24]`,
      "elk.nodeSize.constraints": "MINIMUM_SIZE",
      "elk.nodeSize.minimum": `(${Math.ceil(width)},${top + 40})`,
    },
  };
}

function renderDomainState(ctx) {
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
function paintWire(target, d, classes, colour, attrs = {}) {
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
function internalRoutes(box, placed, inset) {
  const at = new Map(
    (placed.ports || []).map(port => {
      const x = port.x + 3,
        east = x > placed.width / 2;
      return [port.id, {x: east ? x - inset(port.id) : x + inset(port.id), y: port.y + 3, east}];
    }),
  );
  const column = east =>
    Math.max(0, ...[...at.values()].filter(p => p.east === east).map(p => (east ? placed.width - p.x : p.x)));
  const [left, right] = [column(false), placed.width - column(true)];
  const root = new Map(),
    find = id => {
      while (root.get(id) !== id) id = root.get(id);
      return id;
    };
  for (const {a, b} of box.joins) {
    for (const id of [a.id, b.id]) if (!root.has(id)) root.set(id, id);
    root.set(find(a.id), find(b.id));
  }
  const nodes = new Map();
  for (const id of root.keys()) {
    if (!nodes.has(find(id))) nodes.set(find(id), []);
    if (at.has(id)) nodes.get(find(id)).push(at.get(id));
  }
  // A node whose pins share one row needs no spine: the stub is already the
  // whole connection, and bending it would only add a corner to a straight line.
  const spread = [...nodes]
    .filter(([, pins]) => pins.some(pin => pin.y !== pins[0].y))
    .sort((a, b) => Math.min(...a[1].map(p => p.y)) - Math.min(...b[1].map(p => p.y)));
  const spine = new Map(spread.map(([node], i) => [node, left + ((right - left) * (i + 1)) / (spread.length + 1)]));
  return new Map(
    box.joins.map(({id, a, b}) => {
      const from = at.get(a.id),
        to = at.get(b.id),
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
// ELK routes orthogonal polylines, one per wire, and the wires of one
// authored net (not the transitive node: two wires joined elsewhere still
// only cross) share their runs. Where the lines of a net leave a point in
// three or four directions, the net branches there, and a dot says so:
// where one wire meets another's run, where two cross, and where two that
// shared a run turn apart. Every other crossing is left as two plain lines:
// the dot is the only mark, so its absence is already the statement that
// nothing connects there.
function crossings(routes, edgeMap) {
  const sections = new Map(),
    byNet = new Map(),
    junctions = new Map();
  for (const route of routes)
    for (const section of route.sections || []) {
      const points = [section.startPoint, ...(section.bendPoints || []), section.endPoint];
      const edge = edgeMap.get(route.id);
      const spans = points.slice(1).map((b, i) => {
        const a = points[i];
        return {a, b, horizontal: a.y === b.y, edge, length: Math.hypot(b.x - a.x, b.y - a.y)};
      });
      sections.set(section, spans);
      for (const net of edge?.nets || []) {
        const key = `${edge.domain}|${net}`;
        if (!byNet.has(key)) byNet.set(key, []);
        byNet.get(key).push(...spans.filter(s => s.length));
      }
    }
  const inside = (n, a, b) => n >= Math.min(a, b) && n <= Math.max(a, b);
  const on = (s, p) =>
    s.horizontal ? p.y === s.a.y && inside(p.x, s.a.x, s.b.x) : p.x === s.a.x && inside(p.y, s.a.y, s.b.y);
  const room = (s, p) => Math.min(Math.hypot(p.x - s.a.x, p.y - s.a.y), Math.hypot(p.x - s.b.x, p.y - s.b.y));
  const away = (p, q) => (q.x > p.x ? "E" : q.x < p.x ? "W" : q.y > p.y ? "S" : "N");
  for (const segments of byNet.values()) {
    if (new Set(segments.map(s => s.edge)).size < 2) continue;
    const points = new Map();
    const add = p => points.set(`${p.x},${p.y}`, p);
    for (const s of segments) {
      add(s.a);
      add(s.b);
    }
    for (const h of segments.filter(s => s.horizontal))
      for (const v of segments.filter(s => !s.horizontal)) {
        const p = {x: v.a.x, y: h.a.y};
        if (inside(p.x, h.a.x, h.b.x) && inside(p.y, v.a.y, v.b.y)) add(p);
      }
    for (const [key, p] of points) {
      if (junctions.has(key)) continue;
      const through = segments.filter(s => on(s, p));
      if (new Set(through.map(s => s.edge)).size < 2) continue;
      const ways = new Set(
        through.flatMap(s => [s.a, s.b].filter(q => q.x !== p.x || q.y !== p.y).map(q => away(p, q))),
      );
      if (ways.size < 3) continue;
      // The dot takes the colour of the wire that runs on through it.
      const edge = through.reduce((best, s) => (room(s, p) > room(best, p) ? s : best)).edge;
      junctions.set(key, {...p, edge});
    }
  }
  // A route turns on a small arc rather than a mitre, never more than half
  // of either leg, so a jog stays a jog. At a junction it turns square: an
  // eased corner there would leave the dot as a curve that reads as the
  // wire passing it by.
  const paths = new Map();
  for (const [section, spans] of sections) {
    let d = `M${section.startPoint.x},${section.startPoint.y}`;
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
      const toward = (p, q, t) => ({
        x: round(p.x + ((q.x - p.x) / Math.hypot(q.x - p.x, q.y - p.y)) * t),
        y: round(p.y + ((q.y - p.y) / Math.hypot(q.x - p.x, q.y - p.y)) * t),
      });
      const inAt = toward(span.b, span.a, r),
        outAt = toward(next.a, next.b, r);
      d += ` L${inAt.x},${inAt.y} Q${span.b.x},${span.b.y} ${outAt.x},${outAt.y}`;
    });
    paths.set(section, d);
  }
  return {paths, junctions: [...junctions.values()]};
}
// The hints a sheet's file states for one domain, by the sheet the scope
// was drawn from: its flow, its chains, its rows and columns.
function hintsFor(merged, scope, domain) {
  const sheet = merged.instances.get(scope)?.type;
  return merged.design.layouts?.flows?.[sheet]?.[domain] || null;
}
const ELK_DIRECTION = {right: "RIGHT", left: "LEFT", down: "DOWN", up: "UP"};
// Where everything on one domain's sheet stands: the projection laid out
// by ELK, from that domain's parts and lines only, in the flow its sheet's
// hints state. A chain, and a group along the flow, is kept in order by an
// edge nobody draws from each part to the next; a group across the flow is
// kept in one layer, each part after the one before it. The Layout of a
// system stands its process parts where this puts them on the P&ID.
async function arrange(merged, projection, scope) {
  const {boxes, edges, sockets} = projection;
  const hints = scope ? hintsFor(merged, scope, projection.domain) : null;
  const direction = ELK_DIRECTION[hints?.direction] || "RIGHT";
  const horizontal = direction === "RIGHT" || direction === "LEFT";
  const boxOf = name => boxes.find(box => !box.boundary && box.instance?.path === `${scope}/${name}`)?.id;
  const along = hints ? [...(hints.chains || []), ...((horizontal ? hints.rows : hints.columns) || [])] : [];
  const across = hints ? (horizontal ? hints.columns : hints.rows) || [] : [];
  const order = along
    .flatMap(group =>
      group
        .map(boxOf)
        .slice(1)
        .map((id, n) => [boxOf(group[n]), id]),
    )
    .filter(([a, b]) => a && b);
  const stacked = new Map(
    across
      .flatMap(group =>
        group
          .map(boxOf)
          .slice(1)
          .map((id, n) => [id, boxOf(group[n])]),
      )
      .filter(([a, b]) => a && b),
  );
  for (const box of boxes) {
    box.identity = box.instance ? PF.identity(box.instance) : null;
    // A cable's box has no head: what it is, its designator and its
    // product, is read by selecting it, and the sheet keeps to what runs
    // through it. The identity still names it to the inspector and on hover.
    if (box.cable) {
      const part = box.instance?.aspects?.part || {};
      box.identity = {
        type: [part.manufacturer, part.mpn].filter(Boolean).join(" ") || box.identity?.type || "Cable",
        purpose: "",
      };
    }
    // Circuit-only purposes belong in the inspector; the drawing already
    // names those nets on its wires (not again in terminal/ferrule captions).
    const circuitPurpose =
      box.identity?.purpose &&
      box.sockets.some(socket =>
        socket.nets.some(net => merged.nets.get(net)?.name?.split(".").at(-1) === box.identity.purpose),
      );
    box.purposeLines =
      !box.boundary && !box.cable && box.identity?.purpose && !circuitPurpose ? wrapText(box.identity.purpose, 38) : [];
    // The head holds the designator, the type and the purpose lines, and
    // ends where the first port row begins.
    // A cable's rows have a margin above and below, which selects the cable.
    box.headerHeight = box.cable ? 21 : 64 + box.purposeLines.length * 14;
    // A part's own net joins its pins, so each pin finds the port drawn
    // for it; a port drawn only by net is found by the net it carries.
    // One net of several pins is drawn from its first pin to each of the
    // others: one junction, however many pins it has.
    const socketFor = port =>
      box.sockets.find(s => s.ports.includes(port)) ||
      box.sockets.find(s => s.nets.includes(merged.ports.get(port)?.net));
    box.joins =
      !box.symbol?.drawn && box.instance?.kind === "component"
        ? [...merged.joins.keys()]
            .filter(id => merged.nets.get(id).owner === box.id)
            .flatMap(id => {
              const [first, ...others] = merged.nets.get(id).ports || [];
              return others.map((port, i) => ({
                id: others.length === 1 ? id : `${id}#${i + 1}`,
                net: id,
                a: socketFor(first),
                b: socketFor(port),
              }));
            })
            .filter(join => join.a && join.b && join.a.id !== join.b.id)
        : [];
    if (box.joins.length) box.headerHeight += 12;
  }
  // Ports face the box they connect to, so a wire leaves one side and
  // arrives on the other instead of doubling back around its own box. Which
  // side that is depends on placement, so the graph is laid out twice: once to
  // learn the order of the boxes, once with the ports turned to face it.
  const partners = new Map();
  for (const edge of edges)
    for (const [own, other] of [
      [edge.a, edge.b],
      [edge.b, edge.a],
    ]) {
      if (!partners.has(own)) partners.set(own, []);
      partners.get(own).push(sockets.get(other).box);
    }
  const fixedSides = PF.presentationSides(merged, boxes, edges, sockets);
  // A connector's sides, once the probe has placed what it meets.
  const facing = new Map();
  const fixed = id => facing.get(id) || fixedSides.get(id);
  // A harness's ports are grouped by the connector they are on, a flying
  // lead's by its cable, and a group stands together on the side that
  // faces what it plugs into: an umbilical has one end on each side, a
  // harness that splits has each group where its neighbour is. Nothing
  // is fixed: where the arranger cannot keep a side, it moves.
  const matingPorts = path => {
    const mating = merged.instances.get(path)?.aspects?.mating;
    return new Set((mating?.faces || (mating ? [{ports: mating.face}] : [])).flatMap(face => face.ports || []));
  };
  const groupOf = new Map(),
    onNet = new Map();
  for (const port of merged.design.ports) {
    if (!onNet.has(port.net)) onNet.set(port.net, []);
    onNet.get(port.net).push(port);
  }
  for (const box of boxes)
    if (box.instance?.aspects?.assembly?.kind === "harness")
      for (const socket of box.sockets) {
        // An io lands on a connector inside the harness: the part with a
        // mating face on the io's net. A socket drawn at a part's own port
        // is on that part.
        const inside = socket.nets
          .flatMap(net => onNet.get(net) || [])
          .filter(port => port.instance !== box.instance.path && PF.within(port.instance, box.instance.path));
        // At a connector's pins, its mating side and its wire side are two
        // groups: one meets the mate, the other leaves along its wires.
        const at =
          socket.ports.map(port => merged.ports.get(port)).find(Boolean) ||
          inside.find(port => merged.instances.get(port.instance)?.aspects?.mating) ||
          inside[0];
        const mating = at ? matingPorts(at.instance) : new Set();
        const on = at && (mating.size && !mating.has(at.name) ? `${at.instance}#wires` : at.instance);
        groupOf.set(socket.id, on || merged.conductors.get(socket.conductor)?.cable || socket.name.split(/[:.]/)[0]);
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
  const entered = new Set();
  for (const box of boxes)
    if (box.sockets.some(socket => groupOf.has(socket.id))) {
      const run = [...merged.systems.values()].flatMap(one => one.runs || []).find(one => one.id === box.instance.path);
      const entry = run?.legs.find(leg => leg.on && leg.on === run.from)?.plug;
      for (const socket of box.sockets) if (entry && groupOf.get(socket.id) === entry) entered.add(socket.id);
    }
  // A parent net with one destination belongs beside that pin. Reserve its
  // label space on the hardware node, then draw a straight lead after layout.
  // Shared parent nets keep their routed branches and junctions, and so does
  // one whose pin has another line: that line arrives where the tag would
  // stand, and would run through it.
  const boundaryIds = new Set(boxes.filter(box => box.boundary).map(box => box.id));
  const attached = new Map(),
    attachedSockets = new Set();
  const lines = id => edges.filter(e => e.a === id || e.b === id).length;
  for (const edge of edges) {
    const a = sockets.get(edge.a),
      b = sockets.get(edge.b);
    if (boundaryIds.has(a.box) === boundaryIds.has(b.box)) continue;
    const [parent, pin] = boundaryIds.has(a.box) ? [a, b] : [b, a],
      side = fixedSides.get(pin.id);
    if (!["WEST", "EAST"].includes(side) || lines(parent.id) !== 1 || lines(pin.id) !== 1) continue;
    // The tag already names the parent net; a lead whose label names the same
    // field (`x10.fill_out` beside the tag `cab.fill_out`) only repeats it.
    // A core that is itself the lead keeps its label: the tag names the
    // net, and only the label says which cable it runs in.
    const field = name => String(name).split(".").at(-1);
    const label =
      edge.quiet ||
      (!edge.connections.length && (parent.name === edge.label || field(parent.name) === field(edge.label)))
        ? null
        : short(edge.label);
    const length = Math.max(44, label ? label.length * 6 + 20 : 0);
    attached.set(edge.id, {edge, parent, pin, side, label, length});
    attachedSockets.add(parent.id);
  }
  // The side a tag stands on is the side its pin is drawn on, which a
  // connector's face can turn after the tags were chosen: a tag always
  // points out of its box, never across it.
  const tagSide = item => {
    const now = fixed(item.pin.id);
    return now === "WEST" || now === "EAST" ? now : item.side;
  };
  const mates = new Map();
  for (const edge of edges)
    for (const [own, other] of [
      [edge.a, edge.b],
      [edge.b, edge.a],
    ]) {
      if (!mates.has(own)) mates.set(own, []);
      mates.get(own).push(other);
    }
  function build(sides, tops) {
    const graph = {
      id: "view",
      layoutOptions: {
        "elk.algorithm": "layered",
        "elk.direction": direction,
        "elk.spacing.nodeNode": "45",
        "elk.layered.spacing.nodeNodeBetweenLayers": "100",
        "elk.edgeRouting": "ORTHOGONAL",
        "elk.padding": "[top=35,left=35,bottom=35,right=35]",
      },
      children: [],
      edges: [],
    };
    // Where each pin stands in its box: a sheet's io are stacked in the
    // order of the pins they meet, so their lines do not cross on the way.
    const pinY = new Map();
    const meets = socket => {
      const ys = (mates.get(socket.id) || [])
        .map(id =>
          tops?.has(sockets.get(id)?.box) && pinY.has(id) ? tops.get(sockets.get(id).box) + pinY.get(id) : null,
        )
        .filter(y => y !== null);
      return ys.length ? ys.reduce((a, b) => a + b, 0) / ys.length : Infinity;
    };
    for (const box of [...boxes.filter(one => !one.boundary), ...boxes.filter(one => one.boundary)]) {
      if (box.boundary && box.sockets.every(socket => attachedSockets.has(socket.id))) continue;
      // An interruption point is a flag sized to the net's name in it;
      // where the net goes on is its hover text. Its one port faces the line.
      if (box.interruption) {
        const socket = box.sockets[0],
          side = fixed(socket.id) || sides?.get(socket.id) || "WEST";
        box.label = short(socket.name, 32);
        const width = Math.ceil(textWidth(box.label, "net-tag-label")) + 24;
        box.width = width;
        box.height = POINT.height;
        pinY.set(socket.id, POINT.y);
        graph.children.push({
          id: box.id,
          width,
          height: POINT.height,
          layoutOptions: {"elk.portConstraints": sides ? "FIXED_POS" : "FREE"},
          ports: [
            {
              id: socket.id,
              width: 6,
              height: 6,
              x: side === "EAST" ? width - 3 : -3,
              y: POINT.y - 3,
              layoutOptions: {"elk.port.side": side},
            },
          ],
        });
        continue;
      }
      // A symbol places its own ports: the author fixed them, and the
      // drawing must not move a connection away from the shape it belongs to.
      const symbol = box.symbol?.drawn ? box.symbol.def : null;
      if (symbol) {
        box.width = symbol.width;
        box.height = symbol.height;
        // The caption is a node label so the layouter reserves room for it
        // above the shape instead of letting it land on a neighbour.
        // The shape says what the part is, as a symbol on any circuit
        // diagram does: the caption is its designator, its value as a
        // circuit diagram writes it (`14.7 kΩ 1%`, or a part number), and
        // what it is for; its type only where none of those is stated.
        const value = box.instance.kind === "component" ? PF.valueOf(merged, box.instance) : "";
        const caption = [
          short(localName(box.instance.path), 32),
          ...(value ? [short(value, 38)] : box.purposeLines.length ? [] : [box.identity.type]),
          ...box.purposeLines,
        ];
        box.captionLines = caption;
        const north = box.sockets.some(socket => fixedSides.get(socket.id) === "NORTH");
        const placement = north ? "OUTSIDE V_TOP H_LEFT" : "OUTSIDE V_TOP H_CENTER";
        graph.children.push({
          id: box.id,
          width: symbol.width,
          height: symbol.height,
          layoutOptions: {
            "elk.portConstraints": "FIXED_POS",
            "elk.nodeLabels.placement": placement,
            "elk.spacing.labelNode": "12",
          },
          labels: [
            {
              id: "caption",
              text: caption.join("\n"),
              width:
                Math.ceil(Math.max(...caption.map((line, i) => textWidth(line, i ? "node-subtitle" : "node-title")))) +
                6,
              height: caption.length * CAPTION_LINE + 4,
            },
          ],
          ports: box.sockets.map(socket => {
            const [x, y] = symbol.anchors[box.symbol.anchors.get(socket.id)];
            pinY.set(socket.id, y);
            return {
              id: socket.id,
              width: 6,
              height: 6,
              x: x - 3,
              y: y - 3,
              layoutOptions: {"elk.port.side": anchorSide(symbol, x, y)},
            };
          }),
        });
        continue;
      }
      const side = socket => fixed(socket.id) || sides?.get(socket.id) || "WEST";
      // The two columns share one grid of rows. A pin on the right joined
      // inside the part to one on the left takes that pin's row, so the
      // join runs straight across instead of crossing other rows; the
      // other pins on the right fill the rows left free, from the top.
      const order = box.sockets
        .filter(socket => !attachedSockets.has(socket.id))
        .sort(
          (a, b) =>
            (box.boundary && tops ? meets(a) - meets(b) : 0) ||
            (a.physicalName || a.name).localeCompare(b.physicalName || b.name, undefined, {numeric: true}),
        );
      const rowOf = new Map(),
        used = {WEST: new Set(), EAST: new Set()};
      // A cable's rows are its conductors, in its own order, both sides of
      // a conductor on one row.
      if (box.cable)
        for (const socket of order)
          rowOf.set(
            socket.id,
            box.rows.findIndex(row => row.name === socket.row),
          );
      const take = (socket, row) => {
        rowOf.set(socket.id, row);
        used[side(socket)].add(row);
      };
      // A harness: each side's groups one after another, a row apart.
      const grouped = !box.cable && order.some(socket => groupOf.has(socket.id));
      if (grouped)
        for (const one of ["WEST", "EAST"]) {
          let row = 0,
            last = null;
          const mine = order
            .filter(socket => side(socket) === one)
            .sort((a, b) =>
              String(groupOf.get(a.id)).localeCompare(String(groupOf.get(b.id)), undefined, {numeric: true}),
            );
          for (const socket of mine) {
            if (last !== null && groupOf.get(socket.id) !== last) row++;
            take(socket, row++);
            last = groupOf.get(socket.id);
          }
        }
      // A sheet's io keep the spacing of the pins they meet, so each line
      // runs straight where the pins allow it.
      const level = box.boundary && tops && order.some(socket => meets(socket) !== Infinity);
      if (level) {
        let prev = -1,
          base = null;
        for (const socket of order) {
          const at = meets(socket);
          if (at !== Infinity && base === null) base = at - 24 * (prev + 1);
          const row = at === Infinity ? prev + 1 : Math.max(prev + 1, Math.round((at - base) / 24));
          take(socket, row);
          prev = row;
        }
      }
      if (!box.cable && !grouped && !level)
        order.filter(socket => side(socket) === "WEST").forEach((socket, row) => take(socket, row));
      const across = socket =>
        box.joins
          .map(join => (join.a.id === socket.id ? join.b : join.b.id === socket.id ? join.a : null))
          .find(other => other && side(other) === "WEST" && rowOf.has(other.id) && !used.EAST.has(rowOf.get(other.id)));
      const east = order.filter(socket => side(socket) === "EAST");
      if (!box.cable && !grouped && !level)
        for (const socket of east) {
          const other = across(socket);
          if (other) take(socket, rowOf.get(other.id));
        }
      for (const socket of east.filter(socket => !rowOf.has(socket.id))) {
        let row = 0;
        while (used.EAST.has(row)) row++;
        take(socket, row);
      }
      const placed = order.map(socket => ({socket, side: side(socket), row: rowOf.get(socket.id)}));
      const rows = Math.max(0, ...placed.map(p => p.row + 1));
      const labelWidth = side =>
        Math.max(
          0,
          ...placed.filter(p => p.side === side).map(p => Math.min((p.socket.label || p.socket.name).length, 28) * 6),
        );
      const width = box.boundary
        ? Math.max(60, ...placed.map(p => p.socket.name.length * 6.5 + 24))
        : box.junction
          ? 16
          : box.cable
            ? Math.max(96, ...box.rows.map(row => row.name.length * 7 + 68))
            : Math.max(
                200,
                labelWidth("WEST") +
                  labelWidth("EAST") +
                  (box.joins.length ? 36 + Math.max(64, box.joins.length * 12) : 48),
                ...[box.identity?.type || "", ...box.purposeLines].map(line => line.length * 6 + 24),
              );
      const height = box.boundary
        ? Math.max(24, rows * 24)
        : box.junction
          ? 16
          : box.cable
            ? rows * 24 + 24
            : Math.max(92, rows * 24 + box.headerHeight + 8);
      box.width = width;
      box.height = height;
      for (const {socket, row} of placed) pinY.set(socket.id, (box.boundary ? 9 : box.headerHeight) + row * 24);
      graph.children.push({
        id: box.id,
        width,
        height,
        layoutOptions: {
          "elk.portConstraints": sides || box.sockets.some(s => fixedSides.has(s.id)) ? "FIXED_POS" : "FREE",
        },
        ports: placed.map(({socket, side, row}) => ({
          id: socket.id,
          width: 6,
          height: 6,
          x: box.junction ? 5 : side === "EAST" ? width - 3 : -3,
          y: box.junction ? 5 : (box.boundary ? 9 : box.headerHeight) + row * 24,
          layoutOptions: {"elk.port.side": side},
        })),
      });
    }
    for (const child of graph.children)
      for (const side of ["WEST", "EAST"]) {
        const pins = [...attached.values()].filter(item => item.pin.box === child.id && tagSide(item) === side);
        if (!pins.length) continue;
        const width = Math.max(...pins.map(item => item.length + item.parent.name.length * 6.5 + 18));
        // ELK ignores empty labels, even with explicit dimensions. This label
        // only reserves space; the individual net tags are painted below.
        (child.labels ||= []).push({
          id: `parent-space-${side}`,
          text: pins.map(item => item.parent.name).join("\n"),
          width,
          height: child.height,
          layoutOptions: {"elk.nodeLabels.placement": `OUTSIDE V_CENTER H_${side === "WEST" ? "LEFT" : "RIGHT"}`},
        });
      }
    // The probe pass only needs the order of the boxes; labels are left out
    // because free port placement with tiny junction nodes trips the layouter.
    // What the hints keep: an order nobody draws, and a part kept in the
    // layer of the one before it.
    order.forEach(([a, b], n) => graph.edges.push({id: `hint:${n}`, sources: [a], targets: [b]}));
    for (const child of graph.children)
      if (stacked.has(child.id))
        child.layoutOptions["elk.layered.crossingMinimization.inLayerSuccOf"] = stacked.get(child.id);
    for (const edge of edges) {
      if (attached.has(edge.id)) continue;
      const rank = id => ({EAST: 1, WEST: -1})[fixed(id)] || 0;
      let [source, target] = rank(edge.a) < rank(edge.b) ? [edge.b, edge.a] : [edge.a, edge.b];
      const own = [edge.a, edge.b].find(id => groupOf.has(id)),
        other = own === edge.a ? edge.b : edge.a;
      if (own && !groupOf.has(other)) [source, target] = entered.has(own) ? [other, own] : [own, other];
      graph.edges.push({
        id: edge.id,
        sources: [source],
        targets: [target],
        ...(sides && !edge.quiet
          ? {labels: [{text: short(edge.label), width: Math.min(edge.label.length, 42) * 6, height: 14}]}
          : {}),
      });
    }
    // The boxes keep the sheet's order: it is what the arranger starts from.
    const index = new Map(boxes.map((box, n) => [box.id, n]));
    graph.children.sort((a, b) => index.get(a.id) - index.get(b.id));
    // A module drawn open is a frame around its children: a node the
    // layouter lays out with them inside, under a head for its name.
    const frames = projection.frames || [];
    if (frames.length) {
      graph.layoutOptions["elk.hierarchyHandling"] = "INCLUDE_CHILDREN";
      const nodes = new Map(
        frames.map(frame => [
          frame.id,
          frame.function
            ? functionNode(frame)
            : {
                id: `frame:${frame.id}`,
                frame: frame.id,
                children: [],
                layoutOptions: {"elk.padding": "[top=52,left=24,bottom=24,right=24]"},
              },
        ]),
      );
      const into = id => (id ? nodes.get(id).children : null);
      const top = [];
      for (const child of graph.children) {
        const box = boxes.find(one => one.id === child.id);
        (into(box?.frame) || top).push(child);
      }
      for (const frame of frames) (into(frame.frame) || top).push(nodes.get(frame.id));
      graph.children = top;
    }
    return graph;
  }
  {
    const probe = await inPieces(build(null))
      .then(flatten)
      .catch(() => null);
    const centre = new Map((probe?.children || []).map(child => [child.id, child.x + child.width / 2]));
    const sides = new Map();
    for (const box of boxes) {
      // A group faces together: where its ports' neighbours are on average.
      const members = socket =>
        groupOf.has(socket.id) ? box.sockets.filter(one => groupOf.get(one.id) === groupOf.get(socket.id)) : [socket];
      for (const socket of box.sockets) {
        const seen = members(socket)
          .flatMap(one => partners.get(one.id) || [])
          .map(id => centre.get(id))
          .filter(x => x !== undefined);
        const towards = seen.length ? seen.reduce((a, b) => a + b, 0) / seen.length : Infinity;
        sides.set(socket.id, towards >= (centre.get(box.id) ?? 0) ? "EAST" : "WEST");
      }
    }
    // A connector is read across: its mating face on one side, its wires
    // on the other, each face pin on the row of the pin behind it. The face
    // turns towards what it meets, or away from where its wires go.
    for (const box of boxes) {
      if (box.boundary || box.cable || box.symbol?.drawn || box.instance?.kind !== "component") continue;
      const face = matingPorts(box.instance.path);
      if (!face.size) continue;
      const onFace = socket => socket.ports.some(port => face.has(merged.ports.get(port)?.name));
      const mean = list => {
        const xs = list
          .flatMap(socket => partners.get(socket.id) || [])
          .map(id => centre.get(id))
          .filter(x => x !== undefined);
        return xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null;
      };
      const own = centre.get(box.id) ?? 0;
      // A box of sockets, every pin a face, has no wire side to turn from.
      if (box.sockets.every(onFace) || !box.sockets.some(onFace)) continue;
      const front = mean(box.sockets.filter(onFace)),
        back = mean(box.sockets.filter(socket => !onFace(socket)));
      const west =
        front !== null && back !== null
          ? front < back
          : front !== null
            ? front < own
            : back !== null
              ? back > own
              : true;
      for (const socket of box.sockets) facing.set(socket.id, onFace(socket) === west ? "WEST" : "EAST");
    }
    // An io faces the connector pin it meets, as a part's pin does.
    for (const box of boxes)
      if (box.boundary)
        for (const socket of box.sockets) {
          const seen = new Set((mates.get(socket.id) || []).map(id => facing.get(id)).filter(Boolean));
          if (seen.size === 1) facing.set(socket.id, [...seen][0] === "WEST" ? "EAST" : "WEST");
        }
    const tops = new Map((probe?.children || []).map(child => [child.id, child.y]));
    const layout = flatten(await inPieces(build(sides, tops)));
    for (const item of attached.values()) {
      const {edge, parent, pin, label, length} = item,
        side = tagSide(item);
      const node = layout.children.find(node => node.id === pin.box),
        port = node.ports.find(port => port.id === pin.id);
      const start = {x: node.x + port.x + 3, y: node.y + port.y + 3};
      const end = {x: start.x + (side === "WEST" ? -length : length), y: start.y};
      let boundary = layout.children.find(node => node.id === parent.box);
      if (!boundary) {
        boundary = {id: parent.box, x: 0, y: 0, width: 0, height: 0, ports: []};
        layout.children.push(boundary);
      }
      boundary.ports.push({id: parent.id, x: end.x - boundary.x - 3, y: end.y - boundary.y - 3, parentSide: side});
      (layout.edges ||= []).push({
        id: edge.id,
        sections: [{startPoint: start, endPoint: end}],
        labels: label ? [{x: Math.min(start.x, end.x) + 10, y: start.y - 18, text: label}] : [],
      });
    }
    return {layout, boxes, edges, sockets};
  }
}
// No line crosses a function's frame, so each function is a drawing of
// its own: laid out alone, then the frames are set in rows in the sheet's
// order, to the proportions of a page, as a circuit diagram's pages are.
// What stands in no function is one more piece, first. A sheet with no
// function is laid out whole.
const PAGE = {gap: 60, margin: 35, ratio: 1.6};
async function inPieces(graph) {
  const framed = graph.children.filter(child => child.function);
  if (!framed.length) return layOut(graph);
  const pieceOf = new Map();
  const mark = (node, piece) => {
    pieceOf.set(node.id, piece);
    for (const port of node.ports || []) pieceOf.set(port.id, piece);
    for (const child of node.children || []) mark(child, piece);
  };
  const loose = graph.children.filter(child => !child.function);
  for (const child of loose) mark(child, "loose");
  for (const frame of framed) for (const child of frame.children) mark(child, frame.id);
  const edgesOf = piece =>
    graph.edges.filter(edge => pieceOf.get(edge.sources[0]) === piece && pieceOf.get(edge.targets[0]) === piece);
  const pieces = await Promise.all(
    [
      ...(loose.length
        ? [
            {
              id: "loose",
              children: loose,
              layoutOptions: {...graph.layoutOptions, "elk.padding": "[top=0,left=0,bottom=0,right=0]"},
            },
          ]
        : []),
      // A frame's least size is kept here, after its layout: given to the
      // layouter, it would centre the drawing in the frame by a fraction.
      ...framed.map(frame => ({
        id: frame.id,
        children: frame.children,
        frame,
        layoutOptions: {...graph.layoutOptions, "elk.padding": frame.layoutOptions["elk.padding"]},
      })),
    ].map(async piece => {
      const done = await layOut({
        id: piece.id,
        layoutOptions: piece.layoutOptions,
        children: piece.children,
        edges: edgesOf(piece.id),
      });
      const least = String(piece.frame?.layoutOptions["elk.nodeSize.minimum"] || "(0,0)")
        .match(/[\d.]+/g)
        .map(Number);
      // Whole units, so a frame's offset adds nothing to the decimals of
      // the points inside it.
      return {
        ...done,
        frame: piece.frame,
        width: Math.ceil(Math.max(done.width, least[0])),
        height: Math.ceil(Math.max(done.height, least[1])),
      };
    }),
  );
  // Rows as wide as a page of this much drawing would be.
  const area = pieces.reduce((sum, piece) => sum + piece.width * piece.height, 0);
  const across = Math.max(...pieces.map(piece => piece.width), Math.sqrt(area * PAGE.ratio));
  let x = PAGE.margin,
    y = PAGE.margin,
    row = 0,
    width = 0,
    line = [];
  // A frame stands in the middle of its row's height, so a short one
  // beside a tall one does not hang from the top. Whole units still.
  const centre = () => {
    for (const one of line) one.y += Math.round((row - one.height) / 2);
    line = [];
  };
  for (const piece of pieces) {
    if (x > PAGE.margin && x + piece.width > PAGE.margin + across) {
      centre();
      x = PAGE.margin;
      y += row + PAGE.gap;
      row = 0;
    }
    Object.assign(piece, {x, y});
    line.push(piece);
    x += piece.width + PAGE.gap;
    row = Math.max(row, piece.height);
    width = Math.max(width, x - PAGE.gap);
  }
  centre();
  const shift = (point, dx, dy) => point && {...point, x: point.x + dx, y: point.y + dy};
  const children = [],
    edges = [];
  for (const piece of pieces) {
    if (piece.frame) {
      children.push({
        ...piece.frame,
        x: piece.x,
        y: piece.y,
        width: piece.width,
        height: piece.height,
        children: piece.children,
      });
      edges.push(
        ...(piece.edges || []).map(edge => ({
          ...edge,
          container: edge.container === piece.id || !edge.container ? piece.frame.id : edge.container,
        })),
      );
      continue;
    }
    // What stands in no function keeps the sheet's own coordinates.
    children.push(...piece.children.map(child => ({...child, x: child.x + piece.x, y: child.y + piece.y})));
    edges.push(
      ...(piece.edges || []).map(edge =>
        edge.container && edge.container !== piece.id
          ? edge
          : {
              ...edge,
              container: graph.id,
              sections: (edge.sections || []).map(section => ({
                ...section,
                startPoint: shift(section.startPoint, piece.x, piece.y),
                endPoint: shift(section.endPoint, piece.x, piece.y),
                bendPoints: (section.bendPoints || []).map(point => shift(point, piece.x, piece.y)),
              })),
              labels: (edge.labels || []).map(label => shift(label, piece.x, piece.y)),
            },
      ),
    );
  }
  return {id: graph.id, x: 0, y: 0, width: width + PAGE.margin, height: y + row + PAGE.margin, children, edges};
}
// What ELK answers for a sheet with frames, in the sheet's own
// coordinates: every box with its place on the sheet, every frame with
// its own, and each line where its container puts it.
function flatten(layout) {
  const at = new Map([[layout.id, [0, 0]]]),
    children = [],
    frames = [];
  const walk = (node, [x, y]) => {
    for (const child of node.children || []) {
      const here = [x + child.x, y + child.y];
      at.set(child.id, here);
      if (child.frame) {
        frames.push({...child, x: here[0], y: here[1], children: undefined});
        walk(child, here);
      } else children.push({...child, x: here[0], y: here[1]});
    }
  };
  walk(layout, [0, 0]);
  const shift = (point, [dx, dy]) => point && {...point, x: point.x + dx, y: point.y + dy};
  const edges = (layout.edges || []).map(edge => {
    const by = at.get(edge.container) || [0, 0];
    if (!by[0] && !by[1]) return edge;
    return {
      ...edge,
      sections: (edge.sections || []).map(section => ({
        ...section,
        startPoint: shift(section.startPoint, by),
        endPoint: shift(section.endPoint, by),
        bendPoints: (section.bendPoints || []).map(point => shift(point, by)),
      })),
      labels: (edge.labels || []).map(label => shift(label, by)),
    };
  });
  return {...layout, children, edges, frames};
}
async function render(ctx, ticket) {
  // One domain's sheet, laid out from that domain's parts and lines only:
  // what the projection holds is what is arranged and what is drawn.
  const merged = ctx.merged,
    domain = ctx.domain,
    active = new Set([domain]);
  const shows = socket => socket.domain === domain;
  const projection = ctx.projection();
  renderDomainState(ctx);
  const {mark, stateOf, edgeState} = ctx;
  try {
    const {layout, boxes, edges, sockets} = await arrange(merged, projection, ctx.scope);
    if (ctx.stale(ticket)) return;
    for (const box of boxes) {
      const boundaryNets = box.boundary ? new Set(box.sockets.flatMap(s => s.nets)) : null;
      // A box on the followed node is recoloured, never resized or
      // relabelled: a highlight must not move the drawing it is read against.
      box.highlightCount = box.instance
        ? [...ctx.highlight.ports].filter(id => {
            const port = (ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current)?.ports.get(id);
            return (
              port &&
              PF.within(port.instance, box.instance.path) &&
              active.has(port.domain) &&
              (!boundaryNets || boundaryNets.has(port.net))
            );
          }).length
        : 0;
    }
    // A sheet is drawn on the page's drawing, or on the canvas the
    // caller hands it: a module's sheet shown beside the tree.
    const canvas = ctx.canvas || PFUI.$("canvas");
    canvas.replaceChildren();
    // Frames first: a module drawn open stands behind its children, and
    // so does a function, its name and its doc at the top.
    const framesById = new Map((projection.frames || []).map(frame => [frame.id, frame]));
    for (const frame of layout.frames || []) {
      const job = framesById.get(frame.frame);
      if (job?.function) {
        const group = svg("g", {
          transform: `translate(${frame.x},${frame.y})`,
          "data-function": job.function.name,
          class: "function",
        });
        const head = FUNCTION.head + job.docLines.length * FUNCTION.line + (job.docLines.length ? 6 : -4);
        group.append(
          svg("rect", {width: frame.width, height: frame.height, class: "function-frame"}),
          svg("path", {d: `M0,${head} H${frame.width}`, class: "function-rule"}),
          svg("text", {x: 16, y: 25, class: "node-title function-title"}, job.function.name),
        );
        job.docLines.forEach((line, i) =>
          group.appendChild(
            svg("text", {x: 16, y: FUNCTION.head + 8 + i * FUNCTION.line, class: "function-doc"}, line),
          ),
        );
        group.appendChild(svg("title", {}, said(job.function.name, "Function", job.function.doc, null)));
        canvas.appendChild(group);
        continue;
      }
      const path = frame.frame,
        instance = merged.instances.get(path),
        identity = PF.identity(instance);
      const chosen = ctx.selected.kind === "instances" && ctx.selected.id === path;
      const group = svg("g", {transform: `translate(${frame.x},${frame.y})`, "data-frame": path, "data-open": path});
      const rect = svg("rect", {
        width: frame.width,
        height: frame.height,
        class: `frame ${mark("instances", path)} ${chosen ? "selected" : ""}`,
      });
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
    const crossing = crossings(routes, edgeMap);
    // A line is on the focus when it builds one of the followed nets or is
    // one, and it is the subject when it, or the net it is, was chosen.
    const carrying = edge =>
      edge.connections.some(id => ctx.highlight.connections.has(id)) ||
      edge.nets.some(id => ctx.highlight.nets.has(id));
    // A line is one connection, or one net where nothing is built: a click
    // selects that, and follows the wire it is, else its node.
    const pickEdge = edge =>
      edge.connections.length ? ctx.pick("connections", edge.connections[0]) : ctx.pick("nets", edge.nets[0]);
    const chosen = edge =>
      (ctx.selected.kind === "connections" && edge.connections.includes(ctx.selected.id)) ||
      (ctx.selected.kind === "nets" && !edge.connections.length && edge.nets.includes(ctx.selected.id));
    const onEdgeFocus = edge => carrying(edge) || chosen(edge);
    const edgeClasses = edge =>
      `edge ${edge.domain} ${edgeState(edge)} ${carrying(edge) ? "highlight" : ""} ${chosen(edge) ? "selected" : ""}`;
    // A connection on the focus is drawn after the ones that are not, so it
    // runs over its neighbours instead of under them. Order is the only way
    // to say that on a sheet where every wire is the same kind of object.
    const raised = [];
    for (const route of routes) {
      const edge = edgeMap.get(route.id),
        state = edgeState(edge);
      const onFocus = onEdgeFocus(edge);
      const group = svg("g", {
        "data-edge-id": edge.id,
        "data-connections": edge.connections.join(" "),
        "data-nets": edge.nets.join(" "),
        class: onFocus ? "on-trace" : "",
      });
      const ink = svg("g");
      group.appendChild(ink);
      for (const section of route.sections || []) {
        const d = crossing.paths.get(section),
          classes = edgeClasses(edge);
        if (edge.domain === "electrical") paintWire(ink, d, classes, PF.edgeColour(merged, edge, ctx.scope));
        else ink.append(svg("path", {d, class: classes}));
        const hit = svg("path", {d, class: "edge-hit", "aria-label": edge.label});
        activate(hit, () => pickEdge(edge));
        group.appendChild(hit);
      }
      for (const label of route.labels || []) {
        const text = svg("text", {x: label.x, y: label.y + 11, class: "edge-label"}, short(edge.label));
        text.addEventListener("click", () => pickEdge(edge));
        group.appendChild(text);
      }
      // What the line's look says, in words: nothing built on it, a
      // colour nobody stated, what a comparison found.
      const look = edge.domain === "electrical" ? PF.edgeColour(merged, edge, ctx.scope) : {};
      const net = PF.words(edge.domain).net;
      const what = edge.connections.length
        ? PF.connectionKind(merged.conductors.get(edge.connections[0]), merged)
        : net.charAt(0).toUpperCase() + net.slice(1);
      group.appendChild(
        svg(
          "title",
          {},
          said(
            edge.label,
            what,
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
      if (onFocus) raised.push(group);
      else canvas.appendChild(group);
    }
    for (const group of raised) canvas.appendChild(group);
    // Junctions belong to the wires they sit on, so they stand back or
    // stand forward with them rather than as one layer of their own.
    const marks = svg("g", {class: "crossing-marks"});
    const raisedMarks = svg("g", {class: "crossing-marks on-trace"});
    const layerFor = edge => (onEdgeFocus(edge) ? raisedMarks : marks);
    for (const junction of crossing.junctions) {
      const colour = junction.edge.domain === "electrical" ? PF.edgeColour(merged, junction.edge, ctx.scope) : null;
      const dot = svg("circle", {
        cx: junction.x,
        cy: junction.y,
        r: 4,
        class: `junction-dot ${edgeClasses(junction.edge)}`,
        ...(colour?.inks && !edgeState(junction.edge) ? {style: `fill:${colour.inks[0]}`} : {}),
      });
      dot.appendChild(svg("title", {}, "Connected junction"));
      dot.addEventListener("click", () => pickEdge(junction.edge));
      layerFor(junction.edge).appendChild(dot);
    }
    canvas.append(marks, raisedMarks);
    const boxMap = new Map(boxes.map(box => [box.id, box]));
    for (const placed of layout.children || []) {
      const box = boxMap.get(placed.id),
        path = box.instance?.path;
      const count = box.highlightCount,
        symbol = box.symbol?.drawn ? box.symbol.def : null;
      const selected = ctx.selected;
      // Hardware is on the focus when one of its own ports is, or when it
      // is the subject. Everything else on the sheet stands back.
      const onFocus =
        !!count ||
        (selected.kind === "instances" && selected.id === path) ||
        box.joins.some(join => ctx.highlight.nets.has(join.net)) ||
        box.sockets.some(socket => socket.nets.some(net => ctx.highlight.nets.has(net)));
      // A module's box, all of it, is entered by a double click.
      const group = svg("g", {
        transform: `translate(${placed.x},${placed.y})`,
        "data-instance": box.id,
        "data-symbol": symbol ? box.symbol.name : "",
        class: onFocus ? "on-trace" : "",
        ...(box.instance?.kind === "module" && !box.boundary && !PF.fromLibrary(box.instance)
          ? {"data-open": path}
          : {}),
      });
      // An interruption point: the line ends at a flag that points on, the
      // net's name in it; where it goes on is said on hover. It is the
      // net: a click selects it, and it lights with it.
      if (box.interruption) {
        const p = (placed.ports || [])[0],
          socket = box.sockets[0];
        if (p && shows(socket)) {
          const y = p.y + 3,
            east = p.x + 3 > placed.width / 2,
            w = placed.width,
            tip = 9;
          const active = socket.nets.some(net => ctx.highlight.nets.has(net));
          const flag = east
            ? `M${w},${y - 8} H${tip} L0,${y} L${tip},${y + 8} H${w} Z`
            : `M0,${y - 8} H${w - tip} L${w},${y} L${w - tip},${y + 8} H0 Z`;
          const point = svg("g", {
            class: `interruption ${socket.domain} ${stateOf("nets", socket.nets)} ${active ? "highlight" : ""}`,
            "data-interruption": box.net,
            "aria-label": `${socket.name} · continues in ${goesOn(box)}`,
          });
          point.append(
            svg("path", {d: flag, class: "interruption-flag"}),
            svg(
              "text",
              {x: east ? w - 7 : 7, y: y + 3.5, "text-anchor": east ? "end" : "start", class: "net-tag-label"},
              box.label,
            ),
            svg(
              "title",
              {},
              `${socket.name}\nContinues in ${goesOn(box)}\n${socket.nets.map(ctx.netLabel).join("\n")}`,
            ),
          );
          activate(point, () => ctx.pick("nets", box.net));
          group.appendChild(point);
        }
        canvas.appendChild(group);
        continue;
      }
      if (box.boundary) {
        for (const p of placed.ports || []) {
          if (!shows(sockets.get(p.id))) continue;
          const socket = sockets.get(p.id),
            x = p.x + 3,
            y = p.y + 3,
            east = p.parentSide ? p.parentSide === "WEST" : x > placed.width / 2,
            sign = east ? -1 : 1;
          const active = socket.nets.some(net => ctx.highlight.nets.has(net));
          const tag = svg("g", {
            class: `parent-net ${socket.domain} ${stateOf("nets", socket.nets)} ${active ? "highlight" : ""}`,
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
            class: `box ${symbol ? "symbol-frame" : box.instance?.aspects?.assembly ? "assembly" : ""} ${box.boundary ? "boundary" : ""} ${mark("instances", path)} ${count && !symbol ? "highlight" : ""} ${selected.kind === "instances" && selected.id === path && (box.boundary ? selected.boundary === box.id : !selected.boundary) ? "selected" : ""}`,
          });
      if (rect && path) {
        activate(rect, () => ctx.pick("instances", path));
        rect.setAttribute(
          "aria-label",
          `${path} · ${box.boundary ? `${box.field} connections to parent` : box.identity.type}`,
        );
      }
      if (rect) group.appendChild(rect);
      // Any module but a library's leaf can be drawn open in place. Its
      // control goes on last, over the head band a highlight fills.
      const opener =
        ctx.toggleFrame && box.instance?.kind === "module" && !box.boundary && !PF.fromLibrary(box.instance)
          ? toggle(ctx, path, false, placed.width - 26, 8)
          : null;
      // Pins of one node share their spine, so a followed or changed link
      // is drawn over the quiet ones rather than under them.
      // How far into the box a pin's label reaches, which is where its
      // internal connection begins.
      const labelOf = socket => short(socket.label || socket.name, 28);
      const routes = internalRoutes(box, placed, id => 18 + labelOf(sockets.get(id)).length * 6);
      const attention = ({net}) => (mark("nets", net) ? 1 : 0) + (ctx.highlight.nets.has(net) ? 2 : 0);
      // A join inside a part is drawn in the part's ink.
      const colour = null;
      for (const {id, net, a, b} of [...box.joins]
        .filter(join => shows(join.a))
        .sort((x, y) => attention(x) - attention(y))) {
        const d = routes.get(id);
        const wire = svg("path", {
          d,
          class: `edge internal-connection ${a.domain} ${mark("nets", net)} ${ctx.highlight.nets.has(net) ? "highlight" : ""}`,
          "data-net-id": net,
          "data-join": id,
        });
        const hit = svg("path", {d, class: "edge-hit", "aria-label": `${box.identity.type} · ${a.name} to ${b.name}`});
        activate(hit, () => ctx.pick("instances", path));
        if (colour && a.domain === "electrical") {
          paintWire(group, d, wire.getAttribute("class"), colour, {"data-net-id": net, "data-join": id});
          group.appendChild(hit);
        } else group.append(wire, hit);
      }
      if (symbol) {
        paint(symbol, group, `${mark("instances", path)} ${count && box.sockets.length <= 2 ? "highlight" : ""}`);
        const caption = captionOf(box),
          label = placed.labels?.find(l => l.id === "caption");
        const at = {x: (label?.x ?? 0) + (label?.width ?? placed.width) / 2, y: (label?.y ?? -40) + 12};
        box.captionLines.forEach((line, i) => {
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
          text.addEventListener("click", () => ctx.pick("instances", path));
          group.appendChild(text);
        });
        group.appendChild(
          svg("title", {}, said(path, caption, `Drawn as ${box.symbol.name}`, CHANGES[mark("instances", path)])),
        );
      } else if (box.cable) {
        group.append(
          svg("path", {class: "card-ticks", d: ticks(placed.width, frameHeight)}),
          svg("title", {}, said(path, box.identity.type, null, CHANGES[mark("instances", path)])),
        );
      } else if (!box.junction) {
        // The head sits just inside the frame so the frame stays one
        // unbroken line, and ends where the first port row begins; a
        // rule divides what the part is from the ports it offers. A card
        // carries registration marks on its corners, as a panel floating
        // above tesco's panes does.
        const band = box.purposeLines.length * 14 + 55,
          w = placed.width,
          i = 0.75;
        group.append(
          svg("path", {class: "node-header", d: `M${i},${band} V${i} H${w - i} V${band} Z`}),
          svg("path", {class: "node-rule", d: `M0,${band} H${w}`}),
        );
        if (!box.boundary) group.appendChild(svg("path", {class: "card-ticks", d: ticks(w, frameHeight)}));
        const subtitle = box.boundary ? `${localName(path)} · ${box.field}` : box.identity.type;
        group.append(
          svg(
            "text",
            {x: 12, y: 24, class: "node-title"},
            short(box.boundary ? `${box.field} · to parent` : localName(path), 28),
          ),
          svg(
            "text",
            {x: 12, y: 43, class: "node-subtitle"},
            short(`${subtitle}${mark("instances", path) ? ` · ${mark("instances", path)}` : ""}`, 37),
          ),
          svg("title", {}, said(path, subtitle, box.identity.purpose, CHANGES[mark("instances", path)])),
        );
        box.purposeLines.forEach((line, i) =>
          group.appendChild(svg("text", {x: 12, y: 61 + i * 14, class: "node-subtitle node-purpose"}, line)),
        );
      }
      // A wire ends flush on the box, so a port is the row it lands on
      // rather than a mark on the frame: the rows are ruled like a table and
      // the row itself is what a reader points at to follow its node.
      const rows = [...new Set((placed.ports || []).map(p => p.y + 3))].sort((a, b) => a - b);
      if (!symbol && !box.junction)
        rows
          .slice(1)
          .forEach((y, i) =>
            group.appendChild(
              svg("path", {class: "node-rule pin-rule", d: `M0,${(rows[i] + y) / 2} H${placed.width}`}),
            ),
          );
      if (box.junction) {
        const colour = null;
        const active = box.sockets.some(socket => socket.nets.some(n => ctx.highlight.nets.has(n)));
        const state = stateOf(
          "nets",
          box.sockets.flatMap(s => s.nets),
        );
        const dot = svg("circle", {
          cx: placed.width / 2,
          cy: placed.height / 2,
          r: 4,
          class: `junction-dot ${box.sockets[0]?.domain || ""} ${state} ${active ? "highlight" : ""} ${box.instance && selected.kind === "instances" && selected.id === path ? "selected" : ""}`,
          ...(colour?.inks && !state ? {style: `fill:${colour.inks[0]}`} : {}),
        });
        // A part drawn as a junction is still a part: its dot selects it.
        if (box.instance) {
          activate(dot, () => ctx.pick("instances", path));
          dot.setAttribute("aria-label", `${path} · ${box.identity?.type || "junction"}`);
          dot.appendChild(svg("title", {}, `${localName(path)}${box.identity?.type ? ` · ${box.identity.type}` : ""}`));
        }
        group.appendChild(dot);
      }
      if (box.cable) {
        drawCable(box, placed, group);
        if (opener) group.appendChild(opener);
        canvas.appendChild(group);
        continue;
      }
      for (const p of placed.ports || []) {
        if (!shows(sockets.get(p.id))) continue;
        const socket = sockets.get(p.id),
          active = socket.nets.some(n => ctx.highlight.nets.has(n));
        const [x, y] = [p.x + 3, p.y + 3],
          east = x > placed.width / 2;
        const text = socket.label || socket.name;
        // A port is pointed at by its label, so the card's body between
        // the labels still selects the card.
        const reach = Math.min(placed.width / 2, Math.min(text.length, 28) * 6 + 20);
        const region =
          symbol || box.junction
            ? {x: x - 7, y: y - 7, width: 14, height: 14}
            : {x: east ? placed.width - reach : 0, y: y - 12, width: reach, height: 24};
        // A port on the followed node lights its half of the row on
        // the active ground, with a lime bar on the card's edge, as a table
        // row on it does. Neither takes a click.
        // The plate lies under the pin's label, from the card's edge, the
        // same on every card.
        if (!symbol && !box.junction)
          group.appendChild(
            svg("rect", {
              x: east ? placed.width - reach : 0,
              y: y - 12,
              width: reach,
              height: 24,
              class: `socket-band ${active ? "highlight" : ""}`,
            }),
          );
        const row = svg("rect", {
          ...region,
          class: `socket ${symbol || box.junction ? "anchor" : "row"} ${socket.domain} ${stateOf("ports", socket.ports) || stateOf("nets", socket.nets)} ${active ? "highlight" : ""}`,
          "data-port-id": socket.ports[0] || "",
          "aria-label": socket.ports[0] || `${box.id} ${socket.name}`,
        });
        // A port is a way in: it selects its part and highlights its node,
        // so its row is marked.
        const owner = path;
        if (owner)
          activate(row, () =>
            socket.nets.length === 1 ? ctx.select("instances", owner, socket.nets[0]) : ctx.pick("instances", owner),
          );
        row.appendChild(svg("title", {}, `${text}\n${socket.nets.map(ctx.netLabel).join("\n")}`));
        group.appendChild(row);
        if (!symbol && !box.junction)
          group.appendChild(
            svg("rect", {
              x: east ? placed.width - 4 : 0,
              y: y - 12,
              width: 4,
              height: 24,
              class: `socket-bar ${active ? "highlight" : ""}`,
            }),
          );
        if (symbol) {
          const side = anchorSide(symbol, x, y);
          const label = {
            WEST: {x: x + 8, y: y - 5, "text-anchor": "start"},
            EAST: {x: x - 8, y: y - 5, "text-anchor": "end"},
            NORTH: {x: x + 7, y: y + 13, "text-anchor": "start"},
            SOUTH: {x: x + 7, y: y - 7, "text-anchor": "start"},
          }[side];
          const contactLabel = box.instance.kind === "component" ? socket.physicalName || socket.name : text;
          // A place made by mounting, a bridge shaft or a rail foot, is
          // drawn by the shape itself and has no marking to print; nor is
          // a pin of a drawing that writes its own names and numbers, or
          // whose shape says which pin is which.
          const built = merged.design.types?.[box.instance.type]?.construction || [];
          if (
            symbol.labels !== false &&
            (!socket.ports.length || !socket.ports.every(port => built.includes(merged.ports.get(port)?.name)))
          )
            group.appendChild(svg("text", {...label, class: "socket-label anchor-label"}, short(contactLabel, 28)));
        } else if (!box.junction)
          group.appendChild(
            svg(
              "text",
              {
                x: east ? placed.width - 12 : 12,
                y: p.y + 7,
                "text-anchor": east ? "end" : "start",
                class: `socket-label ${active ? "highlight" : ""}`,
              },
              labelOf(socket),
            ),
          );
      }
      if (opener) group.appendChild(opener);
      canvas.appendChild(group);
    }
    // A cable's rows: each conductor runs straight through its row, in its
    // own colour, the screen dashed; its id inside the cable sits on the
    // line; a twisted pair is marked where its two rows cross. A row is
    // that conductor, to click and to follow.
    function drawCable(box, placed, group) {
      const at = new Map(
        (placed.ports || []).map(port => [`${sockets.get(port.id)?.row}#${sockets.get(port.id)?.end}`, port.y + 3]),
      );
      const centre = placed.width / 2,
        twist = 14;
      const rowsOf = box.rows
        .map(row => ({...row, y: at.get(`${row.name}#a`) ?? at.get(`${row.name}#b`)}))
        .filter(row => row.y !== undefined);
      for (const [n, row] of rowsOf.entries()) {
        const one = merged.conductors.get(row.id),
          chosenRow = ctx.selected.kind === "connections" && ctx.selected.id === row.id;
        const followed = ctx.highlight.connections.has(row.id);
        const gap = row.name.length * 3.5 + 8,
          paired = row.pair && rowsOf[n + 1]?.pair === row.pair,
          partner = row.pair && rowsOf[n - 1]?.pair === row.pair;
        const classes = `edge cable-row ${row.screen ? "screen-row" : ""} ${mark("connections", row.id)} ${followed ? "highlight" : ""} ${chosenRow ? "selected" : ""}`;
        const look = PF.edgeColour(merged, {connections: [row.id]});
        const right = paired || partner ? centre + gap + twist : centre + gap;
        for (const d of [`M 0 ${row.y} H ${centre - gap}`, `M ${right} ${row.y} H ${placed.width}`]) {
          if (row.screen) group.appendChild(svg("path", {d, class: classes, "stroke-dasharray": "5 4"}));
          else paintWire(group, d, classes, look);
        }
        group.appendChild(
          svg(
            "text",
            {
              x: centre,
              y: row.y + 4,
              "text-anchor": "middle",
              class: `socket-label cable-row-label ${followed ? "highlight" : ""}`,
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
              class: `cable-twist`,
              "data-pair": row.pair,
            }),
          );
        }
        const hit = svg("rect", {
          x: 0,
          y: row.y - 12,
          width: placed.width,
          height: 24,
          class: `socket row cable-row-hit ${followed ? "highlight" : ""}`,
          "data-conductor": row.id,
          "aria-label": `${localName(box.cable)} ${row.name}`,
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
        group.appendChild(hit);
      }
    }
    ctx.finish(ticket, {view: "schematic"});
  } catch (error) {
    if (!ctx.stale(ticket)) console.error(error);
  }
}
// The one control that opens or closes one module's box in place. It
// changes what this sheet draws and nothing else: no selection, no file.
function toggle(ctx, path, open, x, y) {
  const control = svg("g", {
    class: "frame-toggle",
    "data-frame-toggle": path,
    "data-frame-open": String(open),
    transform: `translate(${x},${y})`,
  });
  control.append(
    svg("rect", {width: 18, height: 18, class: "frame-toggle-box"}),
    svg("path", {d: open ? "M 5 9 H 13" : "M 5 9 H 13 M 9 5 V 13", class: "frame-toggle-mark"}),
    svg("title", {}, `${open ? "Close" : "Open"} ${localName(path)} in place`),
  );
  control.setAttribute("aria-label", `${open ? "Close" : "Open"} ${path} in place`);
  activate(control, event => {
    event?.stopPropagation?.();
    ctx.toggleFrame(path);
  });
  return control;
}

export {render, arrange, paint, paintWire, crossings};

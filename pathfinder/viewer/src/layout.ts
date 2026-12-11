/* The Layout view: which physical objects are here, where, and how they connect.
 *
 * Layout is a question, not a drawing. A harness answers it with its authored
 * loom, a cabinet with a measured layout answers it at scale, a system with
 * its interconnect drawing, and a scope with nothing recorded answers it by
 * saying so. This module decides which representation applies and hands the
 * sheet to it; it never decides whether the question may be asked, because a
 * scope with no layout file still has hardware somewhere.
 *
 * Nothing on the interconnect drawing is measured. Its process parts stand
 * as on the P&ID, which is the picture of that hardware until a skid has
 * real positions; no distance there is a length.
 */
import type {Context} from "./context.ts";
import type {Attached, BoardLayout, Body, Instance, Joint, Leg, Run, System} from "./design.gen.ts";
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import * as PFSchematic from "./schematic.ts";
import * as PFLoom from "./loom.ts";
import * as PFPanel from "./panel.ts";
import * as PFBoard from "./board.ts";
import * as Arrange from "./arrange/index.ts";
const {svg, activate, short, localName, CHANGES, said, ticks} = PFUI;
const HEADER = 62,
  ROW = 36,
  TAB = 13;

/** How much of a layout the recorded data gives. */
export type Availability = "ready" | "partial" | "unavailable";
/** What a scope can show physically, which drawing answers it, and what
 * that drawing is drawn from. */
export type Capability = {availability: Availability; label?: string} & (
  | {provider: "panel"; provenance: string; arranged: PF.Arranged; idx: PF.Index}
  | {provider: "loom"; provenance: string; loom: PF.Loom; unplaced: Instance[]; idx: PF.Index}
  | {provider: "component"; provenance: string; representation: PF.ViewDef; idx: PF.Index; loom?: undefined}
  | {provider: "board"; provenance: string; board: BoardLayout; idx: PF.Index}
  | {provider: "board"; reason: string; idx: PF.Index; board?: undefined}
  | {provider: "interconnections"; system: System}
  | {provider: "none"; reason: string}
);
/** A capability of one provider. */
export type Offered<P extends Capability["provider"]> = Extract<Capability, {provider: P}>;

// A point or a direction on the interconnect drawing.
type Pt = [number, number];
// A turn of a symbol: where a point of a w by h drawing goes, where a
// direction points, how large the drawing stands, and its SVG matrix.
interface Turn {
  point(point: Pt, w: number, h: number): Pt;
  dir(dir: Pt): Pt;
  size(w: number, h: number): Pt;
  matrix(w: number, h: number): string;
}
// A part's symbol on the interconnect drawing: its drawing, and where each
// port's anchor stands on it.
interface Shape {
  def: Cabled;
  name: string;
  anchors: Map<string, Pt>;
  domain: PF.Domain;
}
// A symbol that may state where a cable lands on it.
type Cabled = PF.SymbolDef & {cables?: Record<string, Pt>};
// One part of a symbol unit: its shape, turned and offset in the unit;
// once the unit is framed, where its anchors and its cable stand in it.
interface Member {
  path: string;
  shape: Shape;
  turn: Turn;
  offset: Pt;
  attached?: Attached;
  anchors?: Map<string, Pt>;
  cable?: {at: Pt; outward: Pt; stated: boolean};
  cabled?: boolean;
}
// A leg of a run, and the run it is a leg of.
interface Plugged {
  leg: Leg;
  run: Run;
}
// A place on a unit a line ends at: an anchor of a symbol, a connector of
// a body with the legs plugged into it, or the leads a leg lands as.
interface Place {
  id: string;
  at?: Pt;
  outward?: Pt;
  edge?: Pt;
  connector?: string;
  legs?: Plugged[];
  leg?: Leg;
  run?: Run;
}
// What the interconnect drawing stands: a symbol with what is attached to
// it, a body, a card, a leg that lands on nothing, or two harnesses
// plugged into each other.
type Unit = {id: string; ports: Place[]; width?: number; height?: number} & (
  | {kind: "symbol"; members: Member[]}
  | {kind: "body"; body: Body}
  | {kind: "card"}
  | {kind: "open"; leg: Leg; run: Run}
  | {kind: "joint"; joint: Joint}
);
// Where a leg of a run ends: the place, its leg, and the unit it is on.
interface Landing {
  id: string;
  leg: Leg;
  unit: string;
  member?: string;
  anchor?: Pt;
}
interface Line {
  run: Run;
  ends: Landing[];
  pairs: [Landing, Landing][];
}
/** The interconnect drawing before it is laid out. */
export interface Plan {
  units: Map<string, Unit>;
  lines: Line[];
  memberOf: Map<string, Member>;
}
// The interconnect drawing laid out: every unit, port and label placed.
interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
interface Laid extends Rect {
  id: string;
  children: (Rect & {id: string; ports?: (Rect & {id: string})[]})[];
  edges?: {id: string; points: {x: number; y: number}[]; labels?: (Rect & {text: string})[]}[];
}

// What this scope can show physically, and what it cannot. `unavailable` is a
// statement about the recorded data, never about the reader's right to ask:
// the view stays selected and says what is missing.
function capability(ctx: Pick<Context, "snapshotFor" | "merged">, scope: string): Capability {
  // An authored layout is a claim about where hardware sits. It outranks an
  // arrangement the viewer invented to make the boundaries readable.
  const idx = ctx.snapshotFor("instances", scope),
    instance = idx.instances.get(scope);
  // A cabinet's layout is the panel as it is built, drawn to scale.
  const arranged = idx.arrangements.get(scope);
  if (arranged)
    return {
      provider: "panel",
      availability: arranged.unplaced?.length ? "partial" : "ready",
      label: arranged.rack ? "Rack elevation · to scale" : "Panel layout · to scale",
      provenance: arranged.source || "Authored layout",
      arranged,
      idx,
    };
  // A harness on its formboard.
  const loom = PF.loom(idx, scope);
  if (loom) {
    const placed = loom.points.filter(point => point.kind === "placement");
    const unplaced: Instance[] = [];
    const omitted = (parent: string) => {
      for (const child of idx.design.instances.filter(one => one.parent === parent)) {
        if (
          placed.some(point => PF.within(child.path, point.instance)) ||
          loom.routed.includes(child.path) ||
          loom.unrouted.includes(child.path)
        )
          continue;
        // Placing one descendant does not place all its siblings. A placed
        // module, however, is one body whose contents stay inside it.
        if (placed.some(point => PF.within(point.instance!, child.path))) omitted(child.path);
        else unplaced.push(child);
      }
    };
    omitted(scope);
    const partial = unplaced.length > 0 || loom.unrouted.length > 0;
    return {
      provider: "loom",
      availability: partial ? "partial" : "ready",
      label: "Loom layout · not to scale",
      provenance: loom.source || "Authored Layout",
      loom,
      unplaced,
      idx,
    };
  }
  const representation = PF.views(idx, scope).find((one): one is PF.ViewDef => !one.missing);
  if (instance!.kind === "component" && representation)
    return {
      provider: "component",
      availability: "ready",
      label: representation.label,
      provenance: representation.source || "Authored component representation",
      representation,
      idx,
    };
  // A board is drawn as it is laid out, as pf-board read it back from its
  // KiCad file. One nobody has laid out yet is still a board: the view
  // stays offered and says how its layout is made.
  if (PF.aspects(instance).assembly?.kind === "board") {
    const board = idx.boards.get(scope);
    if (board)
      return {
        provider: "board",
        availability: board.unplaced?.length || board.ratsnest?.length || board.shorts?.length ? "partial" : "ready",
        label: "Board layout · to scale",
        provenance: board.file,
        board,
        idx,
      };
    return {
      provider: "board",
      availability: "unavailable",
      label: "No board layout yet",
      reason: `${localName(scope)} has no layout yet.`,
      idx,
    };
  }
  // A cable is what runs between places and is not one itself: it has no
  // layout to open, and what it is made of is in its schematic.
  if (PF.carries(idx, scope))
    return {
      provider: "none",
      availability: "unavailable",
      label: "No layout of its own",
      reason: `${localName(scope)} is a cable; its ${PF.words("electrical").built}s are in its parent's schematic.`,
    };
  // A harness is laid out on its formboard: without one, where its
  // conductors run is not recorded, and the schematic already shows what
  // they join. A drawing above it that runs it shows it there (`seenIn`).
  if (PF.aspects(instance).assembly?.kind === "harness")
    return {
      provider: "none",
      availability: "unavailable",
      label: "No formboard recorded",
      reason: `No formboard is authored for ${localName(scope)}.`,
    };
  // A system's top level, as pf-system derived it: what stands here and
  // what runs between it.
  const system = ctx.merged.systems.get(scope);
  if (system) return {provider: "interconnections", availability: "ready", label: "Interconnect drawing", system};
  // With nothing to draw, words are the only channel left. They say what is
  // missing and stop there.
  return {
    provider: "none",
    availability: "unavailable",
    label: "No layout recorded",
    reason: `No layout is authored for ${localName(scope)}.`,
  };
}

/** The hardware a layout draws, by path: what a selection can light on it. */
function drawnParts(chosen: Capability): string[] {
  switch (chosen.provider) {
    case "panel":
      return [...Object.keys(chosen.arranged.placed), ...(chosen.arranged.items || []).map(item => item.id)];
    case "loom":
      return chosen.loom.points.flatMap(point => (point.instance ? [point.instance] : []));
    case "board":
      return (chosen.board?.footprints || []).flatMap(footprint => (footprint.instance ? [footprint.instance] : []));
    case "interconnections": {
      const {bodies, parts, runs} = chosen.system;
      return [...bodies.flatMap(body => [body.path, ...body.connectors]), ...parts, ...runs.map(run => run.id)];
    }
    default:
      return [];
  }
}
/** Where a scope's Layout is: its own layout, or, where it has none, the
 * layout of the nearest module above it that draws some of its parts,
 * with how many it draws. A module none of whose parts any layout above
 * it draws has no Layout, as one with no layout above it. */
export interface Seen {
  at: string;
  chosen: Capability;
  parts: number;
}
const seenCache = new WeakMap<object, Map<string, Seen>>();
function seenIn(ctx: Pick<Context, "snapshotFor" | "merged">, scope: string): Seen {
  let known = seenCache.get(ctx.merged);
  if (!known) seenCache.set(ctx.merged, (known = new Map()));
  const kept = known.get(scope);
  if (kept) return kept;
  const own = capability(ctx, scope);
  let seen: Seen = {at: scope, chosen: own, parts: 0};
  // A cable is in its parent's schematic and nowhere else on its own.
  if (own.provider === "none" && !PF.carries(ctx.merged, scope))
    for (let at = ctx.merged.instances.get(scope)?.parent; at; at = ctx.merged.instances.get(at)?.parent) {
      const above = capability(ctx, at);
      if (above.provider === "none") continue;
      const parts = new Set(drawnParts(above).filter(path => PF.within(path, scope))).size;
      if (parts) {
        seen = {at, chosen: above, parts};
        break;
      }
    }
  known.set(scope, seen);
  return seen;
}

/** A module with no layout of its own is drawn where its parent's layout
 * draws it: that layout, its parts lit, under a note that says whose it
 * is and opens it. The open module stays the open one, and so does the
 * breadcrumb; the selection is the reader's as before. */
function borrowed(ctx: Context, seen: Seen): Context {
  const open = ctx.scope;
  const note = PFUI.$("view-borrowed");
  const at = PFUI.el("button", localName(seen.at), "view-borrowed-open");
  at.type = "button";
  at.title = `Open ${seen.at} with ${localName(open)} selected`;
  at.dataset.open = seen.at;
  at.addEventListener("click", () => {
    ctx.enter(seen.at);
    ctx.select("instances", open);
  });
  const count = seen.parts === 1 ? "its one part" : `its ${seen.parts} parts`;
  note.replaceChildren(
    PFUI.el("strong", localName(open)),
    " has no layout of its own. Shown in the layout of ",
    at,
    `, ${count} lit.`,
  );
  note.hidden = false;
  return Object.create(ctx, {
    scope: {get: () => seen.at},
    selects: {value: (path: string) => ctx.selects(path) || PF.within(path, open)},
    finish: {
      value: (ticket: number, data?: Record<string, string | undefined>) =>
        ctx.finish(ticket, {...data, borrowed: seen.at}),
    },
  }) as Context;
}

function render(ctx: Context, ticket: number) {
  const seen = seenIn(ctx, ctx.scope);
  const chosen = seen.chosen;
  if (seen.at !== ctx.scope) ctx = borrowed(ctx, seen);
  if (chosen.provider === "panel") return PFPanel.render(ctx, ticket, chosen);
  if (chosen.provider === "board") return PFBoard.render(ctx, ticket, chosen);
  if (chosen.provider === "loom" || chosen.provider === "component") return PFLoom.render(ctx, ticket, chosen);
  if (chosen.provider === "interconnections") return interconnections(ctx, ticket, chosen);
  // A scope with no layout is not offered Layout; a rebuild can still
  // leave one here, and then the sheet is empty.
  PFUI.$("canvas").replaceChildren();
  PFUI.$("canvas").setAttribute("aria-label", `Layout of ${ctx.scope}`);
  ctx.setLayout({width: 400, height: 250});
  ctx.finish(ticket, {view: "layout", provider: chosen.provider, availability: chosen.availability});
}

// How a drawing is turned so one of its anchors faces a direction: each
// maps a point of a w by h drawing, an outward direction, and gives the
// SVG matrix. The first that turns an attached part's anchor to face its
// host's is the one used, so a part is turned only when it has to be.
const TURNS: Turn[] = [
  {point: ([x, y]) => [x, y], dir: ([dx, dy]) => [dx, dy], size: (w, h) => [w, h], matrix: () => "matrix(1 0 0 1 0 0)"},
  {
    point: ([x, y], w) => [w - x, y],
    dir: ([dx, dy]) => [-dx, dy],
    size: (w, h) => [w, h],
    matrix: w => `matrix(-1 0 0 1 ${w} 0)`,
  },
  {
    point: ([x, y], _w, h) => [x, h - y],
    dir: ([dx, dy]) => [dx, -dy],
    size: (w, h) => [w, h],
    matrix: (_w, h) => `matrix(1 0 0 -1 0 ${h})`,
  },
  {
    point: ([x, y], w, h) => [w - x, h - y],
    dir: ([dx, dy]) => [-dx, -dy],
    size: (w, h) => [w, h],
    matrix: (w, h) => `matrix(-1 0 0 -1 ${w} ${h})`,
  },
  {
    point: ([x, y], _w, h) => [h - y, x],
    dir: ([dx, dy]) => [-dy, dx],
    size: (w, h) => [h, w],
    matrix: (_w, h) => `matrix(0 1 -1 0 ${h} 0)`,
  },
  {
    point: ([x, y], w) => [y, w - x],
    dir: ([dx, dy]) => [dy, -dx],
    size: (w, h) => [h, w],
    matrix: w => `matrix(0 -1 1 0 0 ${w})`,
  },
];
const OUTWARD: Record<PF.Side, Pt> = {WEST: [-1, 0], EAST: [1, 0], NORTH: [0, -1], SOUTH: [0, 1]};
const sideOf = ([dx, dy]: Pt): PF.Side => (dx < 0 ? "WEST" : dx > 0 ? "EAST" : dy < 0 ? "NORTH" : "SOUTH");

// Where a cable lands on a symbol: the cable anchor it states, or else the
// middle of its outline's top edge. A symbol needs no second drawing to
// take a cable.
function cablePoint(def: Pick<Cabled, "cables" | "width">): {at: Pt; stated: boolean} {
  const stated = Object.values(def.cables || {})[0];
  return stated ? {at: stated, stated: true} : {at: [def.width / 2, 0], stated: false};
}

// What the drawing is made of, read from the derived system and from the
// P&ID's symbols: nothing here decides where a run lands or what folds.
//
// Each part with a symbol is drawn with it: its P&ID symbol, else its
// electrical one. A part attached to another is drawn with it as one unit,
// turned so its port's anchor meets the other's. Bodies, and parts with no
// symbol, are cards. Each run is one line, or one bundle from one of its
// connectors to every other leg, with an end on every leg pf-system folded.
function planOf(idx: PF.Index, system: System): Plan {
  const symbols = new Map<string, Shape>();
  for (const domain of PF.DOMAINS) {
    for (const box of PF.projectSchematic(idx, system.assembly, domain).boxes) {
      if (!box.instance || box.boundary || !box.symbol?.drawn || !system.parts.includes(box.id)) continue;
      const anchors = new Map<string, Pt>();
      const symbol = box.symbol;
      for (const socket of box.sockets)
        for (const port of socket.ports) anchors.set(port, symbol.def!.anchors[symbol.anchors!.get(socket.id)!]);
      // The P&ID's drawing wins: it is the picture of the hardware.
      if (domain === "fluidic" || !symbols.has(box.id))
        symbols.set(box.id, {def: symbol.def!, name: symbol.name, anchors, domain});
    }
  }
  const host = new Map(
    (system.attached || []).filter(one => symbols.has(one.part) && symbols.has(one.to)).map(one => [one.part, one]),
  );
  const root = (path: string) => {
    while (host.has(path)) path = host.get(path)!.to;
    return path;
  };
  // Each unit: a symbol with what is attached to it, or a card.
  const units = new Map<string, Unit>();
  const memberOf = new Map<string, Member>();
  for (const path of system.parts.filter(path => symbols.has(path) && !host.has(path))) {
    const shape = symbols.get(path)!;
    const member: Member = {path, shape, turn: TURNS[0], offset: [0, 0]};
    units.set(path, {id: path, kind: "symbol", members: [member], ports: []});
    memberOf.set(path, member);
  }
  // Attached parts, nearest to their unit's root first.
  const depth = (path: string) => {
    let n = 0;
    while (host.has(path)) {
      path = host.get(path)!.to;
      n++;
    }
    return n;
  };
  for (const path of [...host.keys()].sort((a, b) => depth(a) - depth(b))) {
    const one = host.get(path)!,
      on = memberOf.get(one.to);
    if (!on) continue;
    const shape = symbols.get(path)!,
      mine = shape.anchors.get(one.port),
      theirs = on.shape.anchors.get(one.at);
    if (!mine || !theirs) continue;
    const place = (point: Pt): Pt => {
      const [w, h] = [on.shape.def.width, on.shape.def.height],
        [x, y] = on.turn.point(point, w, h);
      return [x + on.offset[0], y + on.offset[1]];
    };
    const facing = on.turn.dir(OUTWARD[PF.anchorSide(on.shape.def, ...theirs)]);
    const own = OUTWARD[PF.anchorSide(shape.def, ...mine)];
    const turn =
      TURNS.find(t => {
        const [dx, dy] = t.dir(own);
        return dx === -facing[0] && dy === -facing[1];
      }) || TURNS[0];
    const [w, h] = [shape.def.width, shape.def.height],
      at = place(theirs),
      turned = turn.point(mine, w, h);
    const member: Member = {path, shape, turn, offset: [at[0] - turned[0], at[1] - turned[1]], attached: one};
    const unit = units.get(root(path))!;
    if (unit.kind === "symbol") unit.members.push(member);
    memberOf.set(path, member);
  }
  // A unit's frame is the box around its members, from its own origin.
  for (const unit of units.values()) {
    if (unit.kind !== "symbol") continue;
    const corners = unit.members.flatMap(member => {
      const [w, h] = member.turn.size(member.shape.def.width, member.shape.def.height);
      return [
        [member.offset[0], member.offset[1]],
        [member.offset[0] + w, member.offset[1] + h],
      ];
    });
    const [left, top] = [Math.min(...corners.map(c => c[0])), Math.min(...corners.map(c => c[1]))];
    for (const member of unit.members) member.offset = [member.offset[0] - left, member.offset[1] - top];
    unit.width = Math.max(...corners.map(c => c[0])) - left;
    unit.height = Math.max(...corners.map(c => c[1])) - top;
  }
  // Where a point of a member's own drawing is in its unit, and which way
  // it faces there.
  const inUnit = (member: Member, point: Pt): {at: Pt; outward: Pt} => {
    const [w, h] = [member.shape.def.width, member.shape.def.height],
      [x, y] = member.turn.point(point, w, h);
    return {
      at: [x + member.offset[0], y + member.offset[1]],
      outward: member.turn.dir(OUTWARD[PF.anchorSide(member.shape.def, ...point)]),
    };
  };
  for (const unit of units.values())
    for (const member of unit.kind === "symbol" ? unit.members : []) {
      member.anchors = new Map([...member.shape.anchors].map(([port, point]) => [port, inUnit(member, point).at]));
      const cable = cablePoint(member.shape.def);
      member.cable = {...inUnit(member, cable.at), stated: cable.stated};
    }
  // A body is drawn with every connector it is reached at, whether a run
  // lands on it or not.
  for (const body of system.bodies)
    if (idx.instances.has(body.path))
      units.set(body.path, {
        id: body.path,
        kind: "body",
        body,
        ports: body.connectors.map(connector => ({id: `conn:${connector}`, connector, legs: []})),
      });
  for (const path of system.parts.filter(path => !memberOf.has(path) && idx.instances.has(path)))
    units.set(path, {id: path, kind: "card", ports: []});
  // Where two harnesses plug into each other: a place of its own, both
  // housings at it, each taking the other harness's leg.
  for (const joint of system.joints || [])
    units.set(joint.id, {
      id: joint.id,
      kind: "joint",
      joint,
      ports: joint.housings.map(housing => ({id: `conn:${housing}`, connector: housing, legs: []})),
    });
  const unitOf = (path: string) => units.get(memberOf.has(path) ? root(path) : path);

  // One line per run of two legs, a bundle for more; an end on every leg,
  // landing where the leg is.
  const lines = system.runs.map((run): Line => {
    const ends = run.legs
      .map((leg, n): Landing | null => {
        const id = `port:${run.id}#${n}`;
        if (!leg.on) {
          const open: Unit = {id: `open:${run.id}#${n}`, kind: "open", leg, run, ports: [{id}]};
          units.set(open.id, open);
          return {id, leg, unit: open.id};
        }
        const unit = unitOf(leg.on);
        if (!unit) return null;
        const member = memberOf.get(leg.on);
        if (unit.kind === "symbol" && member) {
          // A pipe lands on the anchor of the port it is on; anything else
          // lands where the symbol takes a cable.
          const point =
            run.kind === "pipe" && leg.ports?.length
              ? {
                  at: member.anchors!.get(leg.ports[0]),
                  outward: inUnit(member, member.shape.anchors.get(leg.ports[0])!).outward,
                }
              : member.cable!;
          if (!point.at) return null;
          if (point === member.cable) member.cabled = true;
          unit.ports.push({id, at: point.at, outward: point.outward});
          return {id, leg, unit: unit.id, member: member.path, anchor: point.at};
        }
        // A leg mated to a body's connector lands on that connector.
        const mated = leg.connector && unit.ports.find(port => port.connector === leg.connector);
        if (mated) {
          mated.legs!.push({leg, run});
          return {id: mated.id, leg, unit: unit.id};
        }
        unit.ports.push({id, leg, run});
        return {id, leg, unit: unit.id};
      })
      .filter((end): end is Landing => !!end);
    // A run of two legs is one line between them. A bundle of more starts
    // at one of its own ends, never at a point of its own: where pf-system
    // says it leaves from, else its first connector, else its first leg.
    // From there one line runs to every other leg, all on one net, so the
    // router lays them along one trunk that parts where they go apart.
    if (ends.length < 3) return {run, ends, pairs: ends.length === 2 ? [[ends[0], ends[1]]] : []};
    const source =
      ends.find(end => end.leg.on && end.leg.on === run.from) ||
      ends.find(end => end.leg.connector || end.leg.plug) ||
      ends[0];
    const pairs = ends.filter(end => end !== source).map((end): [Landing, Landing] => [source, end]);
    return {run, ends, pairs};
  });
  return {units, lines, memberOf};
}

// The interconnect drawing of a system: its process parts with their P&ID
// symbols, standing in the order and direction they stand on the P&ID; its
// bodies, with a mark where each leg of a run lands; and one line per cable
// or pipe and one bundle per harness, as pf-system derived and folded
// them. Nothing on it is measured, and two marks near each other join
// nothing.
async function interconnections(ctx: Context, ticket: number, chosen: Offered<"interconnections">) {
  const idx = ctx.merged,
    system = chosen.system,
    scope = ctx.scope;
  const plan = planOf(idx, system);
  // The P&ID's arrangement seeds the layout: the process parts keep its
  // columns and, where that costs no more than a crossing or two, its order
  // down each, so they stand as they stand there.
  const pid = PF.projectSchematic(idx, scope, "fluidic");
  // It follows the sheet's fluidic hints, as the P&ID does.
  const seated = pid.boxes.length ? await PFSchematic.arrange(idx, pid, scope).catch(() => null) : null;
  if (ctx.stale(ticket)) return;
  const seats = new Map((seated?.layout.children || []).map(node => [node.id, node]));
  const seat = new Map<string, Pt>();
  for (const unit of plan.units.values()) {
    const at = unit.kind === "symbol" && seats.get(unit.id);
    if (at) seat.set(unit.id, [at.x + at.width / 2, at.y + at.height / 2]);
  }
  const below = Math.max(0, ...[...seats.values()].map(node => node.y + node.height)) + 260;
  // Everything else stands below them, under what it is joined to.
  const neighbours = new Map<string, string[]>();
  for (const line of plan.lines) {
    // A run's legs are neighbours.
    const ids = [...new Set(line.ends.map(end => end.unit))];
    for (const id of ids) neighbours.set(id, [...(neighbours.get(id) || []), ...ids.filter(other => other !== id)]);
  }
  // A body a run leaves stands before where the run goes, in the flow.
  const leaves = new Map<string, string[]>();
  for (const line of plan.lines)
    for (const end of line.ends)
      if (end.leg.on && end.leg.on === line.run.from && plan.units.get(end.unit)?.kind === "body")
        leaves.set(end.unit, [
          ...(leaves.get(end.unit) || []),
          ...line.ends.filter(other => other.unit !== end.unit).map(other => other.unit),
        ]);
  for (let pass = 0; pass < 4; pass++)
    for (const unit of plan.units.values()) {
      if (seat.has(unit.id)) continue;
      const known = (neighbours.get(unit.id) || []).map(id => seat.get(id)).filter((at): at is Pt => !!at);
      if (!known.length) continue;
      const ahead = (leaves.get(unit.id) || []).map(id => seat.get(id)).filter((at): at is Pt => !!at);
      const x =
        ahead.length && ahead.length === known.length
          ? Math.min(...ahead.map(at => at[0])) - 360
          : known.reduce((sum, at) => sum + at[0], 0) / known.length;
      const y = unit.kind === "open" ? known.reduce((sum, at) => sum + at[1], 0) / known.length : below;
      seat.set(unit.id, [x, y]);
    }
  let spare = Math.max(0, ...[...seat.values()].map(at => at[0])) + 240;
  for (const unit of plan.units.values())
    if (!seat.has(unit.id)) {
      seat.set(unit.id, [spare, below]);
      spare += 240;
    }

  // The arranger places and routes it, keeping the order across the flow
  // the seats give where that costs no more than a crossing or two.
  const boxes: Arrange.Box[] = [];
  const captioned = new Map<string, number>();
  for (const unit of plan.units.values()) {
    if (unit.kind === "symbol") {
      // Each port stands on the frame where its anchor faces out of it; a
      // stub runs in from there to an anchor inside the frame.
      // The unit stands with room for its parts' captions, each above its
      // part or below it where a cable comes in from above, so that no
      // line crosses them: a line to a port on top runs above that room.
      const [width, height] = [unit.width!, unit.height!];
      const below = unit.members.map(member => !!member.cabled && member.cable!.outward?.[1] < -0.5);
      const room = {top: below.some(one => !one) ? 44 : 8, bottom: below.some(one => one) ? 48 : 8};
      captioned.set(unit.id, room.top);
      const pins = new Map<string, {side: Arrange.Side; at: number; depth: number}>();
      for (const port of unit.ports) {
        const side = sideOf(port.outward!),
          [x, y] = port.at!;
        const onFrame: Record<PF.Side, Pt> = {WEST: [0, y], EAST: [width, y], NORTH: [x, 0], SOUTH: [x, height]};
        port.edge = onFrame[side];
        const across = side === "WEST" || side === "EAST";
        pins.set(port.id, {
          side,
          at: across ? y + room.top : x,
          depth: side === "NORTH" ? room.top : side === "SOUTH" ? room.bottom : 0,
        });
      }
      boxes.push({
        id: unit.id,
        pins: [...pins].map(([id, pin]) => ({id, side: pin.side})),
        shape: () => ({width, height: height + room.top + room.bottom, pins}),
      });
    } else if (unit.kind === "body" || unit.kind === "card") {
      // A card's marks stand in rows under its head, each on the side that
      // faces where its line goes.
      const lines = captionLines(idx, unit.id);
      const width = Math.max(
        190,
        ...lines.map(line => line.length * 8 + 28),
        ...unit.ports.map(port => portName(idx, port).length * 6.4 + 48),
      );
      unit.width = width;
      boxes.push({
        id: unit.id,
        pins: unit.ports.map(port => ({id: port.id})),
        shape: sides => {
          const rows = {WEST: 0, EAST: 0};
          const out = {WEST: 2, EAST: 2};
          const pins = new Map<string, {side: Arrange.Side; at: number; depth: number}>();
          for (const port of unit.ports) {
            const side = sides.get(port.id) === "EAST" ? "EAST" : "WEST";
            // A connector a run is plugged into has the plug standing out
            // of the wall; the line ends at the plug's back.
            const plugged = port.legs?.length ? TAB : 2;
            out[side] = Math.max(out[side], plugged);
            pins.set(port.id, {side, at: HEADER + rows[side]++ * ROW, depth: -plugged});
          }
          unit.height = Math.max(74, HEADER + Math.max(rows.WEST, rows.EAST) * ROW);
          return {width, height: unit.height, pins, margin: {left: out.WEST, right: out.EAST}};
        },
      });
    } else if (unit.kind === "joint") {
      // Two plugs pushed into each other, one each side, a line to the
      // back of each.
      const width = 2 * JOINT_HALF;
      unit.width = width;
      unit.height = 22;
      boxes.push({
        id: unit.id,
        pins: unit.ports.map(port => ({id: port.id})),
        clearance: 8,
        shape: sides => {
          // The first plug on the side the arranger gives it, the other
          // opposite it.
          const first: Arrange.Side = sides.get(unit.ports[0]?.id) === "EAST" ? "EAST" : "WEST";
          const pins = new Map(
            unit.ports.map((port, n) => [
              port.id,
              {side: (n === 0 ? first : first === "EAST" ? "WEST" : "EAST") as Arrange.Side, at: 11, depth: 0},
            ]),
          );
          return {width, height: 22, pins, margin: {top: 18, bottom: 4}};
        },
      });
    } else {
      // A leg that lands on nothing: its mark, and what it goes to below it.
      unit.width = unit.height = 14;
      const room = Math.max(unit.leg.io!.length * 6.4, 14) / 2 - 7;
      boxes.push({
        id: unit.id,
        pins: unit.ports.map(port => ({id: port.id})),
        shape: sides => ({
          width: 14,
          height: 14,
          pins: new Map(unit.ports.map(port => [port.id, {side: sides.get(port.id)!, at: 7}])),
          margin: {bottom: unit.leg.plug ? 30 : 16, left: room, right: room},
        }),
      });
    }
  }
  const wires: Arrange.Wire[] = [];
  const named = new Map<string, string>();
  for (const line of plan.lines) {
    const text = lineLabel(idx, line.run);
    // A line's name rides on it; a bundle's rides on its line to the leg
    // that takes the most, the way its trunk goes.
    const most = line.pairs.reduce(
      (best, [, to], n) => ((to.leg.ends?.length || 0) > (line.pairs[best][1].leg.ends?.length || 0) ? n : best),
      0,
    );
    line.pairs.forEach(([a, b], n) => {
      const id = `line:${line.run.id}#${n}`;
      const label = n === most;
      if (label) named.set(id, text);
      wires.push({
        id,
        a: a.id,
        b: b.id,
        ...(line.pairs.length > 1 ? {net: line.run.id} : {}),
        // A harness is drawn as a jacket wider than a line: its name keeps
        // clear of it.
        ...(label ? {label: {width: text.length * 6.2, height: line.run.kind === "harness" ? 22 : 13}} : {}),
      });
    });
  }
  // The process parts keep the P&ID's columns: each stands after every part
  // of the column before it.
  const columns: string[][] = [];
  for (const [id, at] of [...seat]
    .filter(([id]) => plan.units.get(id)?.kind === "symbol" && seats.has(id))
    .sort(([, p], [, q]) => p[0] - q[0])) {
    const last = columns.at(-1);
    if (last && at[0] - seat.get(last[0])![0] <= 40) last.push(id);
    else columns.push([id]);
  }
  const chains = columns.slice(1).flatMap((column, n) => columns[n].flatMap(a => column.map(b => [a, b])));
  const drawing = Arrange.arrange({
    direction: "right",
    boxes,
    wires,
    hints: {chains},
    spacing: {box: 60, rank: 120, wire: 18, boxWire: 30},
    previous: {boxes: new Map([...seat].map(([id, at]) => [id, {rank: 0, across: at[1]}]))},
  });
  const PAD = {left: 48, top: 60};
  const laid: Laid = {
    id: "layout",
    x: 0,
    y: 0,
    width: drawing.width + 96,
    height: drawing.height + 108,
    children: [...drawing.boxes].map(([id, box]) => ({
      id,
      x: box.x + PAD.left,
      y: box.y + PAD.top + (captioned.get(id) || 0),
      width: box.width,
      height: plan.units.get(id)?.height ?? box.height,
      ports: [...box.pins].map(([pin, at]) => ({
        id: pin,
        x: at.x - box.x - 1,
        y: at.y - box.y - (captioned.get(id) || 0) - 1,
        width: 2,
        height: 2,
      })),
    })),
    edges: [...drawing.wires].map(([id, wire]) => {
      return {
        id,
        points: wire.points.map(p => ({x: p.x + PAD.left, y: p.y + PAD.top})),
        labels:
          wire.label && named.has(id)
            ? [{...wire.label, x: wire.label.x + PAD.left, y: wire.label.y + PAD.top, text: named.get(id)!}]
            : [],
      };
    }),
  };
  if (ctx.stale(ticket)) return;
  draw(ctx, plan, laid, system);
  ctx.setLayout({width: Math.max(laid.width || 0, 400), height: Math.max(laid.height || 0, 250)});
  ctx.finish(ticket, {
    view: "layout",
    provider: "interconnections",
    availability: chosen.availability,
    runs: String(plan.lines.length),
  });
}

// What a part or a body is called above its drawing.
const captionLines = (idx: PF.Index, path: string) => [
  short(localName(path), 28),
  PF.identity(idx.instances.get(path)).type,
];
// What a line says: a run's designator, and a pipe's size or a cord's
// length beside it.
const lineLabel = (idx: PF.Index, run: Run) =>
  runRecord(run) === "connections" ? PF.connectionLabel(idx, run.id) : run.designator;
// What a leg is called where it lands on a body: the connector it is
// mated to, the jack a cord plugs into, or the leads.
const placeName = (idx: PF.Index, leg: Leg | undefined) => {
  if (leg?.connector) return localName(leg.connector);
  const [one] = leg?.ports || [];
  if (leg?.ports?.length === 1 && idx.ports.get(one)?.domain === "network") return localName(one);
  return `${leg?.ports?.length || 0} lead${leg?.ports?.length === 1 ? "" : "s"}`;
};
// What a place on a card is called: its connector, or the leads there.
const portName = (idx: PF.Index, port: Place) =>
  port.connector ? localName(port.connector) : placeName(idx, port.leg);
// A run is a cable or a harness, which is hardware, or one connection: a
// pipe, a conductor or a cord.
const runRecord = (run: Run) =>
  run.kind === "pipe" || run.kind === "conductor" || run.kind === "cord" ? "connections" : "instances";
const pickRun = (ctx: Context, run: Run) => ctx.pick(runRecord(run), run.id);
const runChosen = (ctx: Context, run: Run) =>
  runRecord(run) === "connections"
    ? ctx.selected.kind === "connections" && ctx.selected.id === run.id
    : ctx.selects(run.id);

function draw(ctx: Context, plan: Plan, laid: Laid, _system: System) {
  const canvas = PFUI.$("canvas"),
    idx = ctx.merged;
  canvas.replaceChildren();
  canvas.setAttribute("aria-label", `System interconnections of ${ctx.scope}`);
  const placed = new Map(laid.children.map(node => [node.id, node]));
  const portAt = new Map<string, Pt>();
  for (const node of laid.children)
    for (const port of node.ports || [])
      portAt.set(port.id, [node.x + port.x + port.width / 2, node.y + port.y + port.height / 2]);
  const stubs = new Map<string, Pt>();
  for (const unit of plan.units.values())
    if (unit.kind === "symbol") {
      const node = placed.get(unit.id)!;
      for (const port of unit.ports) {
        const at: Pt = [node.x + port.at![0], node.y + port.at![1]];
        portAt.set(port.id, [node.x + port.edge![0], node.y + port.edge![1]]);
        // A line ends on the anchor itself, through a stub where the anchor
        // stands inside the unit's frame.
        stubs.set(port.id, at);
      }
    }
  // Lines first, so the hardware they run between sits on top of them.
  // Where each line ends is kept, so the mark it ends at stands there.
  const routes = new Map((laid.edges || []).map(edge => [edge.id, edge]));
  const ends = new Map<string, Pt>(),
    dirs = new Map<string, Pt>();
  for (const line of plan.lines) {
    const run = line.run;
    const traced = tracedIn(ctx, run);
    const followed = traced.length > 0;
    const chosen = runChosen(ctx, run),
      state = ctx.mark(runRecord(run), run.id);
    const group = svg("g", {
      "data-run": run.id,
      "data-run-kind": run.kind,
      class:
        `run carrier ${run.kind === "pipe" ? "pipe" : run.kind === "harness" ? "harness" : run.kind === "cord" ? "cord" : "cable wiring"} ${state}` +
        (followed ? " carrying" : "") +
        (chosen ? " selected" : "") +
        (followed || chosen ? " on-trace" : ""),
    });
    let caption: (Rect & {text: string}) | null | undefined = null;
    // Followed conductors go over every leg of their run, so a trunk the
    // legs share never hides the way one of them takes.
    const over: SVGElement[] = [];
    const key = (leg: Leg | undefined) => (!leg ? "" : leg.connector || leg.on || `open:${leg.io}`);
    for (const [n, [from, to]] of line.pairs.entries()) {
      const route = routes.get(`line:${run.id}#${n}`);
      if (!route) continue;
      {
        const points = route.points.map((p): Pt => [p.x, p.y]);
        if (stubs.has(from.id)) points.unshift(stubs.get(from.id)!);
        if (stubs.has(to.id)) points.push(stubs.get(to.id)!);
        ends.set(from.id, points[0]);
        ends.set(to.id, points.at(-1)!);
        // Which way the line arrives at each end, so a plug there lies along it.
        dirs.set(from.id, arriving([...points].reverse()));
        dirs.set(to.id, arriving(points));
        const d = PFUI.roundedPath(
          points.map(([x, y]) => ({x, y})),
          run.kind === "harness" ? 14 : 8,
        );
        const attrs = {
          d,
          "data-leg": key(from.leg),
          "data-leg-to": key(to.leg),
          "data-from": points[0].join(","),
          "data-to": points.at(-1)!.join(","),
        };
        // What is followed along this stretch: a conductor runs along the
        // legs its ends are in, so a harness that splits shows the way it
        // takes and no other. A bundle's lines all start at its source, so
        // one between two other legs takes both their lines, which share
        // the trunk to where it parts.
        // A stretch the trace does not take stands back with everything else.
        const along = traced.filter(
          id =>
            onLeg(to.leg, id) &&
            (onLeg(from.leg, id) || run.legs.some(leg => leg !== from.leg && leg !== to.leg && onLeg(leg, id))),
        );
        const off = followed && !along.length ? "off-trace" : "";
        if (run.kind === "harness")
          group.append(
            svg("path", {...attrs, class: `carrier-casing ${along.length ? "carrying" : ""} ${off}`}),
            svg("path", {d, class: `carrier-fill ${off}`}),
          );
        else
          group.append(
            svg("path", {
              ...attrs,
              class: `edge run-line ${run.kind === "pipe" ? "fluidic" : run.kind === "cord" ? "network" : "electrical"} ${off}`,
            }),
          );
        // The conductors inside, drawn as the harness view draws them; a
        // pipe and a cord have none to show.
        if (run.kind !== "pipe" && run.kind !== "cord")
          over.push(
            ...PFLoom.conductorsAlong(
              idx,
              points,
              along.map(id => idx.conductors.get(id)).filter((one): one is PF.IndexedConductor => !!one),
              {
                band: 5,
                round: run.kind === "harness" ? 14 : 8,
              },
            ),
          );
        const hit = svg("path", {d, class: "carrier-hit"});
        activate(hit, () => pickRun(ctx, run));
        if (run.kind === "harness") hit.dataset.open = run.id;
        hit.setAttribute("aria-label", `${run.designator}`);
        group.appendChild(hit);
      }
      caption ||= route.labels?.[0];
    }
    group.append(...over);
    if (caption) {
      // The name stands at the top of the room kept for it beside the
      // line, which for a harness takes in half its jacket.
      const text = svg(
        "text",
        {
          x: caption.x + caption.width / 2,
          y: caption.y + 10,
          "text-anchor": "middle",
          class: "carrier-label",
        },
        caption.text,
      );
      text.addEventListener("click", () => pickRun(ctx, run));
      group.appendChild(text);
    }
    // What it is, and in words the domain its colour shows.
    const domains = [
      ...new Set(
        run.connections
          .map(id => {
            const net = idx.connections.get(id)?.net;
            return net === undefined ? undefined : idx.nets.get(net)?.domain;
          })
          .filter(Boolean),
      ),
    ];
    group.appendChild(
      svg(
        "title",
        {},
        said(
          run.designator,
          {
            harness: "Harness",
            cable: "Cable",
            pipe: "Pipe",
            cord: "Cord",
            conductor: PF.connectionKind(idx.connections.get(run.id), idx),
          }[run.kind],
          domains.map(domain => PF.words(domain).name).join(", ") || null,
          CHANGES[state],
        ),
      ),
    );
    canvas.appendChild(group);
  }
  // A run plugged into a part drawn as its symbol has its plug where the
  // line meets the part, named, as a card has it in its wall.
  // A bundle's source is an end of each of its lines: its plug is drawn once.
  const plugs = [],
    plugged = new Set<string>();
  for (const line of plan.lines)
    for (const pair of line.pairs)
      for (const end of pair) {
        if (!end.leg?.plug || plan.units.get(end.unit)?.kind !== "symbol" || !portAt.has(end.id)) continue;
        if (plugged.has(end.id)) continue;
        plugged.add(end.id);
        plugs.push(plugAt(ctx, end.leg, line.run, ends.get(end.id) || portAt.get(end.id)!, dirs.get(end.id)));
      }
  for (const unit of plan.units.values()) {
    const node = placed.get(unit.id);
    if (!node) continue;
    if (unit.kind === "symbol") drawSymbols(ctx, unit, node, canvas);
    else if (unit.kind === "body" || unit.kind === "card") drawCard(ctx, unit, node, portAt, ends, canvas);
    else if (unit.kind === "joint") drawJoint(ctx, unit, node, portAt, canvas);
    else if (unit.kind === "open" && unit.leg.plug) {
      // A harness that leaves the system through its own housing ends in
      // that housing, named, where it plugs into what is outside.
      const x = node.x + node.width / 2,
        y = node.y + node.height / 2;
      const group = plugAt(ctx, unit.leg, unit.run, [x, y], dirs.get(unit.ports[0].id));
      group.dataset.openEnd = `${unit.run.id}#${unit.leg.io}`;
      group.appendChild(
        svg("text", {x, y: y + 34, "text-anchor": "middle", class: "boundary-label"}, `to ${unit.leg.io}`),
      );
      canvas.appendChild(group);
    } else if (unit.kind === "open") {
      const x = node.x + node.width / 2,
        y = node.y + node.height / 2;
      const group = svg("g", {"data-open-end": `${unit.run.id}#${unit.leg.io}`, class: "carrier-open-end"});
      const ring = svg("g", {class: "carrier-free-end"});
      ring.append(
        svg("rect", {x: x - 10, y: y - 10, width: 20, height: 20, class: "boundary-hit"}),
        ...mark("leads", x - TAB / 2, y),
      );
      activate(ring, () => pickRun(ctx, unit.run));
      group.append(
        ring,
        svg("text", {x, y: y + 22, "text-anchor": "middle", class: "boundary-label"}, unit.leg.io),
        svg("title", {}, `${unit.run.designator} · ${unit.leg.io} · lands on nothing`),
      );
      canvas.appendChild(group);
    }
  }
  canvas.append(...plugs);
}

// The conductors of a run that the trace follows, as the harness view
// follows them: a part's pin, a conductor or a net selected anywhere.
function tracedIn(ctx: Context, run: Run) {
  const shown: ReadonlySet<string> = ctx.domains;
  return run.connections.filter(id => {
    if (!ctx.highlight.connections.has(id)) return false;
    const one = idx(ctx).conductors.get(id),
      net = one && PF.netOf(idx(ctx), one);
    return shown.has((net && idx(ctx).nets.get(net)?.domain) || "electrical");
  });
}
// Whether one of a conductor's ends is in a leg.
const onLeg = (leg: Leg, id: string) => (leg.ends || []).some(end => end.startsWith(`${id}#`));
// The direction a polyline arrives at its last point.
function arriving(points: Pt[]): Pt {
  const end = points.at(-1)!;
  const from = [...points].reverse().find(p => Math.hypot(p[0] - end[0], p[1] - end[1]) > 0.5) || [end[0] - 1, end[1]];
  const length = Math.hypot(end[0] - from[0], end[1] - from[1]);
  return [(end[0] - from[0]) / length, (end[1] - from[1]) / length];
}
// A plug as the harness view draws it, in its side view, at the size of
// the system's narrower bundles: lying along the line it ends, its mating
// end at `at`, marked where a followed conductor passes through it.
const PLUG_SCALE = 0.65;
function plugGlyph(at: Pt, dir: Pt = [1, 0], {carrying = false, chosen = false} = {}) {
  const {art, glyph} = PFLoom.glyphArt("connector", dir, {followed: carrying, frameClass: chosen ? "selected" : ""});
  const tip = glyph.tip * PLUG_SCALE;
  const placed = svg("g", {
    transform: `translate(${at[0] - dir[0] * tip},${at[1] - dir[1] * tip}) scale(${PLUG_SCALE})`,
  });
  placed.appendChild(art);
  return {placed, tip};
}
// A run's own housing at one end: the plug mark at the point, its name
// beside it, and one click selects it.
function plugAt(ctx: Context, leg: Leg, run: Run, [x, y]: Pt, dir: Pt = [1, 0]) {
  const chosen = !!leg.plug && ctx.selects(leg.plug);
  const carrying = tracedIn(ctx, run).some(id => onLeg(leg, id));
  const group = svg("g", {
    "data-plug": leg.plug,
    "data-run": run.id,
    "data-at": `${x},${y}`,
    class: `boundary-access plug-side ${chosen ? "selected" : ""} ${carrying ? "carrying on-trace" : ""}`,
  });
  const {placed, tip} = plugGlyph([x, y], dir, {carrying, chosen});
  // Its name beside it: to the right of a plug that stands upright, above
  // one that lies across.
  const [mx, my] = [x - (dir[0] * tip) / 2, y - (dir[1] * tip) / 2],
    upright = Math.abs(dir[1]) > Math.abs(dir[0]);
  group.append(
    placed,
    svg(
      "text",
      {
        x: upright ? mx + 14 : mx,
        y: upright ? my + 4 : my - 13,
        "text-anchor": upright ? "start" : "middle",
        class: "boundary-label",
      },
      localName(leg.plug!),
    ),
    svg("title", {}, `${localName(leg.plug!)} · ${run.designator}'s plug${leg.on ? ` on ${localName(leg.on)}` : ""}`),
  );
  activate(group, () => ctx.pick("instances", leg.plug!));
  return group;
}

// Half a joint's width: room for one plug's side view.
const JOINT_HALF = 30;
// Where two harnesses plug into each other: each harness's plug, at the end
// of its line, pushed into the other's in the middle, each named and each
// its own place to click.
function drawJoint(
  ctx: Context,
  unit: Extract<Unit, {kind: "joint"}>,
  node: Rect,
  portAt: ReadonlyMap<string, Pt>,
  canvas: Element,
) {
  const middle: Pt = [node.x + node.width / 2, node.y + node.height / 2];
  const group = svg("g", {"data-joint": unit.id, class: "joint"});
  for (const port of unit.ports) {
    const at = portAt.get(port.id);
    for (const {leg, run} of port.legs || []) {
      // The plug lies from its line's end to the middle, its mating end
      // there.
      const east = !!at && at[0] > middle[0];
      group.appendChild(plugAt(ctx, leg, run, middle, [east ? -1 : 1, 0]));
    }
  }
  group.appendChild(
    svg(
      "title",
      {},
      `${unit.joint.housings.map(localName).join(" mated to ")} · ${unit.joint.runs.map(localName).join(" to ")}`,
    ),
  );
  canvas.appendChild(group);
}

// A symbol unit: each member painted as the Schematic paints its symbol,
// turned as the unit needs it, and captioned above.
function drawSymbols(ctx: Context, unit: Extract<Unit, {kind: "symbol"}>, node: Rect, canvas: Element) {
  for (const member of unit.members) {
    const path = member.path,
      selected = ctx.selects(path);
    const followed = [...ctx.highlight.ports].some(id => idx(ctx).ports.get(id)?.instance === path);
    const [w, h] = [member.shape.def.width, member.shape.def.height];
    const origin = [node.x + member.offset[0], node.y + member.offset[1]];
    const anchors = Object.fromEntries([...member.anchors!].map(([port, [x, y]]) => [port, [node.x + x, node.y + y]]));
    const group = svg("g", {
      "data-part": path,
      "data-symbol": member.shape.name,
      "data-domain": member.shape.domain,
      "data-anchors": JSON.stringify(anchors),
      "data-cable-anchor": JSON.stringify([node.x + member.cable!.at[0], node.y + member.cable!.at[1]]),
      "data-cable-stated": String(member.cable!.stated),
      class: followed || selected ? "on-trace" : "",
    });
    const [tw, th] = member.turn.size(w, h);
    const frame = svg("rect", {
      x: origin[0],
      y: origin[1],
      width: tw,
      height: th,
      class: `box symbol-frame ${ctx.mark("instances", path)} ${selected ? "selected" : ""}`,
    });
    activate(frame, () => ctx.pick("instances", path));
    frame.setAttribute("aria-label", `${path} · ${PF.identity(idx(ctx).instances.get(path)).type}`);
    group.appendChild(frame);
    PFSchematic.paint(member.shape.def, group, `${ctx.mark("instances", path)} ${followed ? "highlight" : ""}`, {
      transform: `translate(${origin[0]},${origin[1]}) ${member.turn.matrix(w, h)}`,
    });
    const [title, type] = captionLines(idx(ctx), path);
    // The caption stands above the part, or below it where its cable and
    // plug come in from above, so neither covers the other.
    const below = member.cabled && member.cable!.outward?.[1] < -0.5;
    const top = below ? origin[1] + th + 38 : origin[1] - 10,
      centre = origin[0] + tw / 2;
    for (const [n, line] of [title, type].entries()) {
      const text = svg(
        "text",
        {
          x: centre,
          y: top - (1 - n) * 15,
          "text-anchor": "middle",
          class: `${n ? "node-subtitle" : "node-title"} caption`,
        },
        line,
      );
      text.addEventListener("click", () => ctx.pick("instances", path));
      group.appendChild(text);
    }
    group.appendChild(
      svg("title", {}, said(path, type, `Drawn as ${member.shape.name}`, CHANGES[ctx.mark("instances", path)])),
    );
    canvas.appendChild(group);
  }
}
const idx = (ctx: Pick<Context, "merged">) => ctx.merged;

// A body, or a part with no symbol: the card every sheet draws. Each
// connector it is reached at is a receptacle inside its wall, named, and
// where a run is plugged into it, the plug stands out of the wall, flange
// home, as the loom draws it. Leads that land without a connector are one
// mark, named by how many there are.
function drawCard(
  ctx: Context,
  unit: Unit,
  node: Rect,
  portAt: ReadonlyMap<string, Pt>,
  ends: ReadonlyMap<string, Pt>,
  canvas: Element,
) {
  const path = unit.id,
    instance = idx(ctx).instances.get(path)!,
    identity = PF.identity(instance);
  const selected = ctx.selects(path);
  const followed = [...ctx.highlight.ports].some(id => PF.within(idx(ctx).ports.get(id)?.instance || "", path));
  const group = svg("g", {
    "data-equipment": path,
    transform: `translate(${node.x},${node.y})`,
    class: followed || selected ? "on-trace" : "",
  });
  const shape = svg("rect", {
    x: 0,
    y: 0,
    width: node.width,
    height: node.height,
    class: `box ${instance.aspects?.assembly ? "assembly" : ""} ${ctx.mark("instances", path)} ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`,
  });
  activate(shape, () => ctx.pick("instances", path));
  if (instance.kind === "module") shape.dataset.open = path;
  shape.setAttribute("aria-label", `${path} · ${identity.type}`);
  group.append(
    shape,
    svg("path", {class: "card-ticks", d: ticks(node.width, node.height)}),
    svg("text", {x: 14, y: 26, class: "node-title"}, short(localName(path), 22)),
    svg("text", {x: 14, y: 41, class: "node-subtitle"}, short(identity.type, 26)),
    svg("title", {}, said(path, identity.type, CHANGES[ctx.mark("instances", path)])),
  );
  for (const port of unit.ports) {
    const at = portAt.get(port.id);
    if (!at) continue;
    const y = at[1] - node.y,
      east = at[0] - node.x > node.width / 2,
      wall = east ? node.width : 0,
      out = east ? 1 : -1;
    const runs = port.connector ? port.legs!.map(one => one.run) : [port.run!];
    const end = ends.get(port.id) || at;
    const place = svg("g", {
      "data-place": port.connector || `${path}#leads`,
      "data-run": runs.map(run => run.id).join(" "),
      "data-at": `${end[0]},${end[1]}`,
      class: "boundary-access",
    });
    const name = portName(idx(ctx), port),
      inside = east ? node.width - TAB : 0;
    // Each half of a mated pair is its own place to click, marked when it
    // is the one selected: the receptacle inside the wall is the body's
    // housing, the plug outside it the harness's.
    const chosen = (path: string) => ctx.selects(path);
    // Where a followed conductor plugs in, both halves are marked.
    const carrying = (port.connector ? port.legs! : port.leg ? [{leg: port.leg, run: port.run!}] : []).some(
      ({leg, run}) => tracedIn(ctx, run).some(id => onLeg(leg, id)),
    );
    place.classList.toggle("carrying", carrying);
    if (port.connector) {
      place.classList.toggle("selected", chosen(port.connector));
      place.append(
        svg("rect", {x: inside - (east ? 6 : 0), y: y - 11, width: TAB + 6, height: 22, class: "boundary-hit"}),
        ...mark("connector", inside, y),
      );
    } else place.append(...mark("leads", inside, y));
    for (const {leg, run} of port.connector ? port.legs! : []) {
      const plugged = !!leg.plug && chosen(leg.plug);
      const plug = svg("g", {
        "data-plug": leg.plug || "",
        "data-run": run.id,
        class: `boundary-access plug-side ${plugged ? "selected" : ""} ${carrying ? "carrying" : ""}`,
      });
      // The plug outside the wall, mated to the receptacle inside it.
      plug.append(
        plugGlyph([wall, y], [-out, 0], {carrying, chosen: plugged}).placed,
        svg("title", {}, `${leg.plug ? localName(leg.plug) : run.designator} · ${run.designator}'s plug`),
      );
      if (leg.plug) activate(plug, () => ctx.pick("instances", leg.plug!));
      group.appendChild(plug);
    }
    place.append(
      svg(
        "text",
        {x: east ? inside - 6 : TAB + 6, y: y + 4, "text-anchor": east ? "end" : "start", class: "boundary-label"},
        name,
      ),
      svg(
        "title",
        {},
        `${name} · ${localName(path)}'s ${port.connector ? "connector" : "leads"}` +
          `${runs.length ? ` · ${runs.map(run => run.designator).join(", ")}` : " · nothing plugged in"}`,
      ),
    );
    if (port.connector) activate(place, () => ctx.pick("instances", port.connector!));
    group.appendChild(place);
  }
  canvas.appendChild(group);
}

// Each kind of access gets its own mark, so a connector is not read as a set
// of terminals. These distinguish what was recorded; none of them claims that
// two halves mate. Where two meet, it is the derived mate that put them there.
//
// A carrier's connector is the plug it is, seen from the side as the loom
// draws it: a pale shell with its dark flange pushed home against the
// equipment's square. `wall` is the side the wall is on, or 0 for a mark
// that is not a carrier's.
function mark(kind: string, x: number, y: number, wall = 0): SVGElement[] {
  const half = TAB / 2;
  if (kind === "connector" && wall)
    return [
      svg("rect", {x, y: y - half, width: TAB, height: TAB, rx: 3.5, class: "boundary-mark plug"}),
      svg("rect", {
        x: wall > 0 ? x + TAB - 4 : x,
        y: y - half + 1.5,
        width: 4,
        height: TAB - 3,
        rx: 1,
        class: "plug-flange",
      }),
    ];
  if (kind === "connector" || kind === "pads")
    return [svg("rect", {x, y: y - half, width: TAB, height: TAB, class: "boundary-mark"})];
  if (kind === "terminals" || kind === "entry")
    return [
      svg("rect", {x, y: y - half, width: TAB, height: TAB, class: "boundary-mark"}),
      svg("path", {d: `M ${x + half} ${y - half} L ${x + half} ${y + half}`, class: "boundary-detail"}),
    ];
  if (kind === "leads")
    return [svg("path", {d: `M ${x} ${y} L ${x + TAB} ${y}`, class: "boundary-mark exposed-leads"})];
  if (kind === "port") return [svg("circle", {cx: x + half, cy: y, r: half, class: "boundary-mark"})];
  return [svg("path", {d: `M ${x} ${y - half} L ${x + TAB} ${y} L ${x} ${y + half} Z`, class: "boundary-mark"})];
}

export {capability, seenIn, render, planOf, cablePoint};

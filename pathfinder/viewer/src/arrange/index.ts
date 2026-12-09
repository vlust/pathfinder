/* Pathfinder's arranger: a sheet's boxes, frames and wires in, every box,
 * pin, wire, name and junction placed out. Pure: no DOM, no clock, the same
 * answer for the same sheet.
 *
 * The sheet is arranged as if it flowed to the right; a sheet that flows
 * another way is turned to the right on the way in and back on the way out,
 * so every stage has one direction to think about.
 *
 * A frame is arranged from the inside out, as the frames nest: its contents
 * are a level of their own (level.ts), and a wire that leaves the frame
 * leaves it through a pin on the frame's west or east edge, on the side
 * where what it meets stands. The frame then stands in its parent's level as
 * one box with those pins. So a frame is a rectangle that nothing outside it
 * runs through, its parts stand together, and its wires cross its edge where
 * they must. Wires of one net that leave a frame on one side leave it as one.
 *
 * What is not connected is arranged apart and packed in rows of a page's
 * proportions, in the sheet's order, so a change to one piece leaves the
 * others where they were.
 */
import {decideSides, type Flow, type SidePin} from "./sides.ts";
import {layLevel, simplify, type LaidLevel, type LevelNode, type LevelPin, type LevelWire} from "./level.ts";
import type {
  Box,
  Direction,
  Drawing,
  Graph,
  Junction,
  Margin,
  Memory,
  PlacedBox,
  Point,
  Rect,
  RoutedWire,
  Side,
  Spacing,
} from "./types.ts";

export type * from "./types.ts";

const SPACING: Spacing = {box: 40, boxWire: 20, wire: 12, rank: 64, piece: 60};
// How far apart the runs above or below a box are, where wires leave its
// north or south pins for a channel.
const ROW = 10;
// A page's proportions, for packing what is not connected.
const PAGE = 1.6;

type Canon = "W" | "E" | "N" | "S";
const vertical = (d: Direction) => d === "down" || d === "up";
// A side of the drawing as the arranger sees it, flowing right.
function canon(side: Side, d: Direction): Canon {
  const table: Record<Direction, Record<Side, Canon>> = {
    right: {WEST: "W", EAST: "E", NORTH: "N", SOUTH: "S"},
    left: {WEST: "E", EAST: "W", NORTH: "N", SOUTH: "S"},
    down: {NORTH: "W", SOUTH: "E", WEST: "N", EAST: "S"},
    up: {SOUTH: "W", NORTH: "E", WEST: "N", EAST: "S"},
  };
  return table[d][side];
}
function uncanon(side: Canon, d: Direction): Side {
  for (const one of ["WEST", "EAST", "NORTH", "SOUTH"] as Side[]) if (canon(one, d) === side) return one;
  return "WEST";
}

interface CanonPin {
  id: string;
  box: number;
  side: Canon;
  at: number;
  depth: number;
}
interface CanonBox {
  box: Box;
  width: number;
  height: number;
  margin: Required<Margin>;
  pins: Map<string, CanonPin>;
  /** Where each pin's wire meets the side of the box it leaves by. */
  exits: Map<string, LevelPin>;
}
interface Segment {
  wire: number;
  id: string;
  a: string;
  b: string;
  net: string | null;
  label?: {width: number; height: number; at: string};
}
/** A level's answer, with the pieces it was packed from put together. */
interface Placed {
  width: number;
  height: number;
  nodes: Map<string, Point>;
  /** Border pins, by id: where each came to stand across the flow. */
  borders: Map<string, number>;
  wires: Map<string, Point[]>;
  labels: Map<string, Rect>;
  junctions: (Point & {wire: string})[];
  memory: Map<string, {rank: number; across: number}>;
}

export function arrange(graph: Graph): Drawing {
  const direction = graph.direction || "right";
  const spacing = {...SPACING, ...graph.spacing};
  const frames = graph.frames || [];
  const frameById = new Map(frames.map(frame => [frame.id, frame]));
  const boxIndex = new Map(graph.boxes.map((box, i) => [box.id, i]));
  // --- Pins and their sides -----------------------------------------------
  const sidePins: SidePin[] = [];
  const pinIndex = new Map<string, number>();
  graph.boxes.forEach((box, b) =>
    box.pins.forEach(pin => {
      pinIndex.set(pin.id, sidePins.length);
      const fixed = pin.side && canon(pin.side, direction);
      const prefer = pin.prefer && canon(pin.prefer, direction);
      sidePins.push({
        id: pin.id,
        box: b,
        fixed,
        group: pin.group,
        prefer: prefer === "W" || prefer === "E" ? prefer : undefined,
      });
    }),
  );
  const wires = graph.wires.filter(wire => pinIndex.has(wire.a) && pinIndex.has(wire.b) && wire.a !== wire.b);
  const hint = (groups: string[][] | undefined) =>
    (groups || []).map(group => group.map(id => boxIndex.get(id)).filter((i): i is number => i !== undefined));
  const chains = hint(graph.hints?.chains).flatMap(group =>
    group.slice(1).map((b, i): [number, number] => [group[i], b]),
  );
  const rows = hint(graph.hints?.rows);
  const stacks = hint(graph.hints?.stacks).filter(group => group.length > 1);
  const along = [...chains, ...rows.flatMap(group => group.slice(1).map((b, i): [number, number] => [group[i], b]))];
  const {flow, ranks} = decideSides({
    boxes: graph.boxes.length,
    pins: sidePins,
    apart: graph.boxes.flatMap((box, b) => (box.apart || []).map(([a, c]) => ({box: b, a, b: c}))),
    wires: wires.map(wire => ({a: pinIndex.get(wire.a)!, b: pinIndex.get(wire.b)!, net: wire.net})),
    chains: along,
    stacks,
  });
  const sides = new Map<string, Side>();
  // --- Shapes ---------------------------------------------------------------
  const boxes: CanonBox[] = graph.boxes.map((box, b) => {
    const drawn = new Map<string, Side>();
    for (const pin of box.pins) {
      const p = pinIndex.get(pin.id)!;
      const side = pin.side || uncanon(flow[p], direction);
      drawn.set(pin.id, side);
      sides.set(pin.id, side);
    }
    const shape = box.shape(drawn);
    const turned = vertical(direction);
    const width = turned ? shape.height : shape.width,
      height = turned ? shape.width : shape.height;
    const m = shape.margin || {};
    const mt = m.top || 0,
      mr = m.right || 0,
      mb = m.bottom || 0,
      ml = m.left || 0;
    const margin =
      direction === "right"
        ? {top: mt, right: mr, bottom: mb, left: ml}
        : direction === "left"
          ? {top: mt, right: ml, bottom: mb, left: mr}
          : direction === "down"
            ? {top: ml, right: mb, bottom: mr, left: mt}
            : {top: ml, right: mt, bottom: mr, left: mb};
    const pins = new Map<string, CanonPin>();
    for (const [id, place] of shape.pins) {
      const side = canon(place.side, direction);
      // Along a side, as the turned box reads it.
      let at = place.at;
      if (direction === "left" && (place.side === "NORTH" || place.side === "SOUTH")) at = shape.width - at;
      if (direction === "up" && (place.side === "WEST" || place.side === "EAST")) at = shape.height - at;
      pins.set(id, {id, box: b, side, at, depth: place.depth || 0});
    }
    // A north or south pin's wire runs up or down to a row of its own, then
    // along it to the channel on the side it leaves by. Rows are stacked so
    // that runs to one side never cross each other, and never share a row.
    // Pins drawn on one point (a package's several ground pins on one
    // anchor) are one place to the wiring, and leave on one row.
    const exits = new Map<string, LevelPin>();
    for (const end of ["N", "S"] as const) {
      const here = [...pins.values()].filter(pin => pin.side === end);
      const out = (pin: CanonPin) => flow[pinIndex.get(pin.id)!] ?? "E";
      const west = here.filter(pin => out(pin) === "W").sort((a, b) => a.at - b.at);
      const east = here.filter(pin => out(pin) === "E").sort((a, b) => b.at - a.at);
      const rowOf = new Map<string, number>();
      for (const pin of [...west, ...east]) {
        const point = `${out(pin)}|${pin.at}|${pin.depth}`;
        if (!rowOf.has(point)) rowOf.set(point, rowOf.size);
        const lift = (rowOf.get(point)! + 1) * ROW;
        exits.set(pin.id, {
          id: pin.id,
          node: b,
          side: out(pin),
          x: pin.at,
          realY: end === "N" ? pin.depth : height - pin.depth,
          y: end === "N" ? -lift : height + lift,
        });
      }
      if (rowOf.size) {
        if (end === "N") margin.top += rowOf.size * ROW + 4;
        else margin.bottom += rowOf.size * ROW + 4;
      }
    }
    for (const pin of pins.values())
      if (pin.side === "W" || pin.side === "E")
        exits.set(pin.id, {
          id: pin.id,
          node: b,
          side: pin.side,
          x: pin.side === "W" ? pin.depth : width - pin.depth,
          realY: pin.at,
          y: pin.at,
        });
    return {box, width, height, margin, pins, exits};
  });
  // --- Frames, from the inside out ---------------------------------------
  const parentOf = (frame: string | null | undefined) => (frame && frameById.has(frame) ? frame : null);
  const chainOf = (frame: string | null): (string | null)[] => {
    const chain: (string | null)[] = [];
    for (let at = frame; at; at = parentOf(frameById.get(at)!.frame)) chain.push(at);
    chain.push(null);
    return chain;
  };
  const boxFrame = graph.boxes.map(box => parentOf(box.frame));
  const depth = (frame: string) => chainOf(frame).length;
  // The boxes under each frame, for its rank along the flow.
  const under = new Map<string, number[]>();
  boxFrame.forEach((frame, b) => {
    for (const one of chainOf(frame)) if (one) under.set(one, [...(under.get(one) || []), b]);
  });
  const meanRank = (frame: string) => {
    const list = under.get(frame) || [];
    return list.length ? list.reduce((s, b) => s + ranks[b], 0) / list.length : 0;
  };
  // Each wire, cut where it crosses a frame's edge.
  const segmentsIn = new Map<string | null, Segment[]>();
  const borderPins = new Map<string | null, {id: string; side: Flow}[]>();
  const portSide = new Map<string, Flow>();
  const portFrame = new Map<string, string>();
  const add = (level: string | null, segment: Segment) => {
    if (!segmentsIn.has(level)) segmentsIn.set(level, []);
    segmentsIn.get(level)!.push(segment);
  };
  const wireSegments: string[][] = wires.map(() => []);
  const wiresAt = new Map<string, number>();
  for (const wire of wires) for (const end of [wire.a, wire.b]) wiresAt.set(end, (wiresAt.get(end) || 0) + 1);
  wires.forEach((wire, w) => {
    const pa = pinIndex.get(wire.a)!,
      pb = pinIndex.get(wire.b)!;
    const ba = sidePins[pa].box,
      bb = sidePins[pb].box;
    const ca = chainOf(boxFrame[ba]),
      cb = chainOf(boxFrame[bb]);
    const lca = ca.find(frame => cb.includes(frame)) ?? null;
    const net = wire.net ?? null;
    // The name goes beside the pin with fewer wires on it.
    const labelAt = wire.label && (wiresAt.get(wire.a)! <= wiresAt.get(wire.b)! ? wire.a : wire.b);
    // A wire leaving `frame` towards a box of rank `there`.
    const port = (frame: string, there: number, pin: number) => {
      const mean = meanRank(frame);
      const side: Flow = there > mean + 1e-9 ? "E" : there < mean - 1e-9 ? "W" : flow[pin];
      const id = `port:${frame}:${side}:${net ?? `#${w}`}`;
      if (!portSide.has(id)) {
        portSide.set(id, side);
        portFrame.set(id, frame);
        if (!borderPins.has(frame)) borderPins.set(frame, []);
        borderPins.get(frame)!.push({id, side});
      }
      return id;
    };
    const climb = (chain: (string | null)[], pin: string, p: number, there: number) => {
      const ends: string[] = [pin];
      for (const frame of chain) {
        if (frame === lca) break;
        ends.push(port(frame!, there, p));
      }
      return ends;
    };
    const up = climb(ca, wire.a, pa, ranks[bb]);
    const down = climb(cb, wire.b, pb, ranks[ba]);
    const levels = (chain: (string | null)[]) => chain.slice(0, chain.indexOf(lca));
    const la = levels(ca),
      lb = levels(cb);
    const label = (a: string, b: string) =>
      wire.label && labelAt && (labelAt === a || labelAt === b) ? {...wire.label, at: labelAt} : undefined;
    const parts: Segment[] = [];
    la.forEach((frame, i) => {
      const segment = {wire: w, id: `${wire.id}@${frame}`, a: up[i], b: up[i + 1], net};
      parts.push({...segment, label: label(segment.a, segment.b)});
      add(frame, parts.at(-1)!);
    });
    {
      const segment = {wire: w, id: `${wire.id}@${lca ?? ""}`, a: up.at(-1)!, b: down.at(-1)!, net};
      parts.push({...segment, label: label(segment.a, segment.b)});
      add(lca, parts.at(-1)!);
    }
    for (let i = lb.length - 1; i >= 0; i--) {
      const segment = {wire: w, id: `${wire.id}@${lb[i]}`, a: down[i + 1], b: down[i], net};
      parts.push({...segment, label: label(segment.a, segment.b)});
      add(lb[i], parts.at(-1)!);
    }
    wireSegments[w] = parts.map(part => part.id);
  });
  // Every level, deepest first.
  const order = [...frames].sort((a, b) => depth(b.id) - depth(a.id)).map(frame => frame.id);
  const frameShape = new Map<string, {width: number; height: number; offset: Point; pins: Map<string, LevelPin>}>();
  const laid = new Map<string | null, Placed>();
  const previous = graph.previous?.boxes;
  // Each level from the inside out; `across` is where the wire through each
  // border pin goes on outside the frame, once that is known.
  const layAll = (across: Map<string, number> | null) => {
    laid.clear();
    frameShape.clear();
    for (const level of [...order, null] as (string | null)[]) {
      const frame = level ? frameById.get(level)! : null;
      const nodes: LevelNode[] = [];
      const nodeIds: string[] = [];
      const pins: LevelPin[] = [];
      const pinAt = new Map<string, number>();
      const memberBoxes = graph.boxes.map((_, b) => b).filter(b => boxFrame[b] === level);
      for (const b of memberBoxes) {
        const shape = boxes[b];
        const n = nodes.length;
        nodes.push({
          id: shape.box.id,
          width: shape.width,
          height: shape.height,
          margin: shape.margin,
          order: b,
          clearance: shape.box.clearance,
          previous: previous?.get(shape.box.id),
        });
        nodeIds.push(shape.box.id);
        for (const [id, exit] of shape.exits) {
          pinAt.set(id, pins.length);
          pins.push({...exit, node: n});
        }
      }
      frames.forEach((child, f) => {
        if (parentOf(child.frame) !== level || !frameShape.has(child.id)) return;
        const shape = frameShape.get(child.id)!;
        const n = nodes.length;
        nodes.push({
          id: child.id,
          width: shape.width,
          height: shape.height,
          margin: {top: 0, right: 0, bottom: 0, left: 0},
          order: graph.boxes.length + f,
          previous: previous?.get(child.id),
        });
        nodeIds.push(child.id);
        for (const [id, pin] of shape.pins) {
          pinAt.set(id, pins.length);
          pins.push({...pin, node: n});
        }
      });
      for (const border of borderPins.get(level) || []) {
        pinAt.set(border.id, pins.length);
        pins.push({
          id: border.id,
          node: border.side === "W" ? "west" : "east",
          side: border.side === "W" ? "E" : "W",
          x: 0,
          y: 0,
          realY: 0,
          across: across?.get(border.id),
        });
      }
      const segments = (segmentsIn.get(level) || []).filter(s => pinAt.has(s.a) && pinAt.has(s.b));
      const levelWires: LevelWire[] = segments.map(s => ({
        id: s.id,
        a: pinAt.get(s.a)!,
        b: pinAt.get(s.b)!,
        net: s.net,
        ...(s.label ? {label: {width: s.label.width, height: s.label.height, at: pinAt.get(s.label.at)!}} : {}),
      }));
      // Hints between boxes of this level, or the frames they stand in.
      const local = new Map<number, number>();
      const lift = (b: number) => {
        let at: string | null = boxFrame[b];
        if (at === level) return nodeIds.indexOf(graph.boxes[b].id);
        while (at && parentOf(frameById.get(at)!.frame) !== level) at = parentOf(frameById.get(at)!.frame);
        return at && parentOf(frameById.get(at)!.frame) === level ? nodeIds.indexOf(at) : -1;
      };
      for (let b = 0; b < graph.boxes.length; b++) local.set(b, lift(b));
      const pairs = (list: [number, number][]) =>
        list
          .map(([a, b]): [number, number] => [local.get(a)!, local.get(b)!])
          .filter(([a, b]) => a >= 0 && b >= 0 && a !== b);
      const groups = (list: number[][]) =>
        list.map(group => [...new Set(group.map(b => local.get(b)!).filter(v => v >= 0))]).filter(g => g.length > 1);
      const padding = frame?.padding;
      const placed = layOut(
        nodes,
        nodeIds,
        pins,
        levelWires,
        pairs(along),
        groups(stacks),
        rows.filter(row => row.every(b => boxFrame[b] === level)).map(row => row.map(b => local.get(b)!)),
        spacing,
        padding ? {west: padding.left, east: padding.right} : undefined,
      );
      laid.set(level, placed);
      if (frame) {
        const hasWest = pins.some(p => p.node === "west"),
          hasEast = pins.some(p => p.node === "east");
        const offset = {x: hasWest ? 0 : frame.padding.left, y: frame.padding.top};
        const width = Math.max(placed.width + offset.x + (hasEast ? 0 : frame.padding.right), frame.minWidth || 0);
        const height = Math.max(placed.height + frame.padding.top + frame.padding.bottom, frame.minHeight || 0);
        const framePins = new Map<string, LevelPin>();
        for (const border of borderPins.get(level) || []) {
          const at = offset.y + (placed.borders.get(border.id) ?? 0);
          framePins.set(border.id, {
            id: border.id,
            node: 0,
            side: border.side,
            x: border.side === "W" ? 0 : width,
            realY: at,
            y: at,
          });
        }
        frameShape.set(level!, {width: Math.ceil(width), height: Math.ceil(height), offset, pins: framePins});
      }
    }
  };
  // --- Put together, outside in ------------------------------------------
  const shift = (p: Point, by: Point) => ({x: p.x + by.x, y: p.y + by.y});
  const compose = () => {
    const origin = new Map<string | null, Point>([[null, {x: 0, y: 0}]]);
    const frameRects = new Map<string, Rect>();
    for (const level of [null, ...[...order].reverse()] as (string | null)[]) {
      const placed = laid.get(level)!,
        base = origin.get(level)!;
      for (const child of frames) {
        if (parentOf(child.frame) !== level || !placed.nodes.has(child.id)) continue;
        const at = placed.nodes.get(child.id)!,
          shape = frameShape.get(child.id)!;
        const rect = {x: base.x + at.x, y: base.y + at.y, width: shape.width, height: shape.height};
        frameRects.set(child.id, rect);
        origin.set(child.id, {x: rect.x + shape.offset.x, y: rect.y + shape.offset.y});
      }
    }
    const placedBoxes = new Map<string, {rect: Rect; shape: CanonBox}>();
    graph.boxes.forEach((box, b) => {
      const level = boxFrame[b];
      const placed = laid.get(level),
        base = origin.get(level);
      const at = placed?.nodes.get(box.id);
      if (!at || !base) return;
      placedBoxes.set(box.id, {
        rect: {...shift(at, base), width: boxes[b].width, height: boxes[b].height},
        shape: boxes[b],
      });
    });
    const segmentRoute = new Map<string, Point[]>();
    const segmentLabel = new Map<string, Rect>();
    const junctions: Junction[] = [];
    const segmentWire = new Map<string, string>();
    wires.forEach((wire, w) => {
      for (const id of wireSegments[w]) segmentWire.set(id, wire.id);
    });
    for (const [level, placed] of laid) {
      const base = origin.get(level)!;
      for (const [id, points] of placed.wires)
        segmentRoute.set(
          id,
          points.map(p => shift(p, base)),
        );
      for (const [id, rect] of placed.labels) segmentLabel.set(id, {...rect, ...shift(rect, base)});
      for (const j of placed.junctions) junctions.push({...shift(j, base), wire: segmentWire.get(j.wire) || j.wire});
    }
    const routed = new Map<string, {points: Point[]; label?: Rect}>();
    wires.forEach((wire, w) => {
      const points: Point[] = [];
      let label: Rect | undefined;
      for (const id of wireSegments[w]) {
        points.push(...(segmentRoute.get(id) || []));
        label ??= segmentLabel.get(id);
      }
      routed.set(wire.id, {points: simplify(points), label});
    });
    return {frameRects, placedBoxes, segmentRoute, junctions, routed};
  };
  // A frame is laid out before what is around it, so its border pins first
  // stand in the order its inside wants. Once the sheet is placed, each
  // frame is laid out again with its border pins in the order of what they
  // meet outside, which uncrosses the wires at its edge, and the sheet with
  // it. Two passes: down the frames and up again.
  layAll(null);
  let composed = compose();
  if (frames.length && [...borderPins.values()].some(list => list.length > 1)) {
    const across = new Map<string, number[]>();
    for (const [level, segments] of segmentsIn)
      for (const segment of segments) {
        const route = composed.segmentRoute.get(segment.id);
        if (!route?.length) continue;
        for (const [end, far] of [
          [segment.a, route[route.length - 1]],
          [segment.b, route[0]],
        ] as const) {
          const frame = portFrame.get(end);
          if (frame === undefined || parentOf(frameById.get(frame)!.frame) !== level) continue;
          across.set(end, [...(across.get(end) || []), far.y]);
        }
      }
    layAll(new Map([...across].map(([id, ys]) => [id, ys.reduce((a, b) => a + b, 0) / ys.length])));
    composed = compose();
  }
  const {frameRects, placedBoxes, junctions, routed} = composed;
  const root = laid.get(null)!;
  const canonWidth = root.width,
    canonHeight = root.height;
  // --- Turned back to the sheet's direction -----------------------------
  const point = (p: Point): Point =>
    direction === "right"
      ? p
      : direction === "left"
        ? {x: canonWidth - p.x, y: p.y}
        : direction === "down"
          ? {x: p.y, y: p.x}
          : {x: p.y, y: canonWidth - p.x};
  const rect = (r: Rect): Rect => {
    const a = point({x: r.x, y: r.y}),
      b = point({x: r.x + r.width, y: r.y + r.height});
    return {
      x: Math.min(a.x, b.x),
      y: Math.min(a.y, b.y),
      width: Math.abs(b.x - a.x),
      height: Math.abs(b.y - a.y),
    };
  };
  const outBoxes = new Map<string, PlacedBox>();
  for (const [id, {rect: r, shape}] of placedBoxes) {
    const pins = new Map<string, Point & {side: Side}>();
    for (const pin of shape.pins.values()) {
      const local =
        pin.side === "W"
          ? {x: pin.depth, y: pin.at}
          : pin.side === "E"
            ? {x: shape.width - pin.depth, y: pin.at}
            : pin.side === "N"
              ? {x: pin.at, y: pin.depth}
              : {x: pin.at, y: shape.height - pin.depth};
      pins.set(pin.id, {...point(shift(local, r)), side: uncanon(pin.side, direction)});
    }
    const m = shape.margin;
    const margin =
      direction === "right"
        ? m
        : direction === "left"
          ? {top: m.top, right: m.left, bottom: m.bottom, left: m.right}
          : direction === "down"
            ? {top: m.left, right: m.bottom, bottom: m.right, left: m.top}
            : {top: m.right, right: m.bottom, bottom: m.left, left: m.top};
    outBoxes.set(id, {...rect(r), pins, margin});
  }
  const outWires = new Map<string, RoutedWire>();
  for (const [id, {points, label}] of routed)
    outWires.set(id, {points: points.map(point), ...(label ? {label: rect(label)} : {})});
  const memory: Memory = {boxes: new Map()};
  for (const placed of laid.values()) for (const [id, one] of placed.memory) memory.boxes.set(id, one);
  return {
    width: vertical(direction) ? canonHeight : canonWidth,
    height: vertical(direction) ? canonWidth : canonHeight,
    boxes: outBoxes,
    frames: new Map([...frameRects].map(([id, r]) => [id, rect(r)])),
    wires: outWires,
    junctions: junctions.map(j => ({...point(j), wire: j.wire})),
    sides,
    memory,
  };
}

/** A level laid out: as one drawing where a wire leaves it through its
 * border, else each connected piece on its own, packed. */
function layOut(
  nodes: LevelNode[],
  ids: string[],
  pins: LevelPin[],
  wires: LevelWire[],
  chains: [number, number][],
  stacks: number[][],
  rows: number[][],
  spacing: Spacing,
  border?: {west: number; east: number},
): Placed {
  const bordered = pins.some(pin => pin.node === "west" || pin.node === "east");
  const pieces: number[][] = [];
  if (bordered || nodes.length <= 1) pieces.push(nodes.map((_, i) => i));
  else {
    const root = nodes.map((_, i) => i);
    const find = (i: number): number => (root[i] === i ? i : (root[i] = find(root[i])));
    const join = (a: number, b: number) => {
      root[find(a)] = find(b);
    };
    for (const wire of wires) join(pins[wire.a].node as number, pins[wire.b].node as number);
    for (const [a, b] of chains) join(a, b);
    for (const group of [...stacks, ...rows]) for (const v of group.slice(1)) join(group[0], v);
    const byRoot = new Map<number, number[]>();
    nodes.forEach((_, i) => {
      const r = find(i);
      if (!byRoot.has(r)) byRoot.set(r, []);
      byRoot.get(r)!.push(i);
    });
    pieces.push(...byRoot.values());
    pieces.sort((a, b) => Math.min(...a.map(i => nodes[i].order)) - Math.min(...b.map(i => nodes[i].order)));
  }
  const done = pieces.map(members => {
    const local = new Map(members.map((v, i) => [v, i]));
    const pinMap = new Map<number, number>();
    const subPins: LevelPin[] = [];
    pins.forEach((pin, p) => {
      if (typeof pin.node === "number" && !local.has(pin.node)) return;
      pinMap.set(p, subPins.length);
      subPins.push({...pin, node: typeof pin.node === "number" ? local.get(pin.node)! : pin.node});
    });
    const subWires = wires
      .filter(wire => pinMap.has(wire.a) && pinMap.has(wire.b))
      .map(wire => ({
        ...wire,
        a: pinMap.get(wire.a)!,
        b: pinMap.get(wire.b)!,
        ...(wire.label ? {label: {...wire.label, at: pinMap.get(wire.label.at) ?? -1}} : {}),
      }));
    const inside = (list: number[]) => list.every(v => local.has(v));
    const result: LaidLevel = layLevel({
      nodes: members.map(v => nodes[v]),
      pins: subPins,
      wires: subWires,
      chains: chains.filter(inside).map(([a, b]) => [local.get(a)!, local.get(b)!]),
      stacks: stacks.filter(inside).map(group => group.map(v => local.get(v)!)),
      rows: rows.filter(inside).map(group => group.map(v => local.get(v)!)),
      spacing,
      border,
    });
    const borders = new Map<string, number>();
    for (const [p, y] of result.borders) borders.set(subPins[p].id, y);
    return {members, result, borders};
  });
  // Rows as wide as a page of this much drawing would be, each piece in
  // the middle of its row's height.
  const area = done.reduce((sum, one) => sum + one.result.width * one.result.height, 0);
  const across = Math.max(...done.map(one => one.result.width), Math.sqrt(area * PAGE));
  const out: Placed = {
    width: 0,
    height: 0,
    nodes: new Map(),
    borders: new Map(),
    wires: new Map(),
    labels: new Map(),
    junctions: [],
    memory: new Map(),
  };
  let x = 0,
    y = 0,
    row = 0;
  let line: {piece: (typeof done)[number]; x: number}[] = [];
  const flush = () => {
    for (const {piece, x: px} of line) {
      const dy = y + Math.round((row - piece.result.height) / 2);
      const by = {x: px, y: dy};
      piece.members.forEach((v, i) => {
        const at = piece.result.nodes[i];
        out.nodes.set(ids[v], {x: at.x + by.x, y: at.y + by.y});
        out.memory.set(ids[v], {rank: piece.result.ranks[i], across: at.y + nodes[v].height / 2});
      });
      for (const [id, points] of piece.result.wires)
        out.wires.set(
          id,
          points.map(p => ({x: p.x + by.x, y: p.y + by.y})),
        );
      for (const [id, r] of piece.result.labels) out.labels.set(id, {...r, x: r.x + by.x, y: r.y + by.y});
      for (const j of piece.result.junctions) out.junctions.push({...j, x: j.x + by.x, y: j.y + by.y});
      for (const [id, at] of piece.borders) out.borders.set(id, at + by.y);
      out.width = Math.max(out.width, px + piece.result.width);
    }
    line = [];
  };
  for (const piece of done) {
    if (line.length && x + piece.result.width > across) {
      flush();
      y += row + spacing.piece;
      x = 0;
      row = 0;
    }
    line.push({piece, x});
    x += piece.result.width + spacing.piece;
    row = Math.max(row, piece.result.height);
  }
  flush();
  out.height = y + row;
  return out;
}

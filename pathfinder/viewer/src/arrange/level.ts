/* One level of a sheet: the boxes and closed frames that stand side by side
 * in one frame (or on the sheet), laid out as a layered drawing that flows
 * to the right. The caller turns the sheet so that it does.
 *
 * The stages are Sugiyama's, each done the way that suits a schematic:
 *
 * 1. Ranks (rank.ts): network simplex, every wire forward and short.
 * 2. Long wires cross the ranks between their ends through points of their
 *    own, which take a place in each rank's order like a box. A wire leaves
 *    a pin into the channel on that pin's side, so a pin that faces away
 *    from where its wire goes still gets a proper loop.
 * 3. Order across the flow: layer sweeps that put each box where the pins
 *    it meets want it (barycentres of pin positions, not of boxes), kept
 *    only where they cross fewer wires. A net crosses a rank as one line,
 *    as a bus; the order with the net parted, or with a loop's two ends
 *    pulled together, is drawn too and kept where its routes cross fewer
 *    wires for few more bends.
 * 4. Places across the flow: network simplex again (Gansner's placement),
 *    every connected pair pulled level with its pin, which makes most wires
 *    exactly straight, and long wires straighter than short ones.
 * 5. Routes: each channel between two ranks holds the vertical runs. The
 *    runs of one net in a channel are one trunk, so wires of one net share
 *    their run on purpose and a junction is wherever a trunk branches. The
 *    trunks are ordered so that they cross least and given tracks; a channel is as wide as its tracks and
 *    the names written on its wires need.
 */
import {Programme} from "./simplex.ts";
import {greedyOrder, netWeights, rank} from "./rank.ts";
import type {Point, Rect, Spacing} from "./types.ts";

export interface LevelNode {
  id: string;
  width: number;
  height: number;
  margin: {top: number; right: number; bottom: number; left: number};
  /** The sheet's order: what the arrangement starts from. */
  order: number;
  /** The least room to its neighbours across the flow. */
  clearance?: number;
  previous?: {rank: number; across: number};
}
/** A pin on a level: on a node, or on the level's west or east border,
 * where a wire leaves the frame. `y` is where the wire meets the node's
 * side, from its top; `x` and `realY` are where the wire really ends. */
export interface LevelPin {
  id: string;
  node: number | "west" | "east";
  side: "W" | "E";
  y: number;
  x: number;
  realY: number;
  /** A border pin's place in its border's order, where it is known. */
  across?: number;
}
export interface LevelWire {
  id: string;
  a: number;
  b: number;
  net: string | null;
  /** The name written beside the wire, at the end of pin `at`. */
  label?: {width: number; height: number; at: number};
}
export interface Level {
  nodes: LevelNode[];
  pins: LevelPin[];
  wires: LevelWire[];
  chains: [number, number][];
  stacks: number[][];
  rows: number[][];
  spacing: Spacing;
  /** The least width of the channel inside each border. */
  border?: {west: number; east: number};
}
export interface LaidLevel {
  width: number;
  height: number;
  nodes: Point[];
  /** Where each border pin came to stand, by pin. */
  borders: Map<number, number>;
  wires: Map<string, Point[]>;
  labels: Map<string, Rect>;
  junctions: (Point & {wire: string})[];
  ranks: number[];
}

type Dir = "L" | "R";
interface Element {
  layer: number;
  node?: number;
  border?: "west" | "east";
  height: number;
  width: number;
  top: number;
  bottom: number;
  order: number;
  /** A place in the rank's order nothing may change. */
  fixed?: number;
  /** The net a wire's own point in a rank carries. */
  net?: string | null;
  /** Merged into its neighbour of the same net, and no longer drawn. */
  gone?: boolean;
}
interface Attach {
  element: number;
  offset: number;
  dir: Dir;
  /** The pin, where the attachment is a pin's. */
  pin?: number;
}
interface Visit {
  wire: number;
  channel: number;
  attaches: Attach[];
  /** The y of the end the wire enters by and leaves by, in its path. */
  entry: Attach;
  exit: Attach;
}

export function layLevel(level: Level): LaidLevel {
  const {nodes, pins, wires, spacing} = level;
  const hasWest = pins.some(p => p.node === "west"),
    hasEast = pins.some(p => p.node === "east");
  // --- 1. Ranks ---------------------------------------------------------
  const WEST = nodes.length,
    EAST = nodes.length + 1;
  const index = (pin: LevelPin) => (pin.node === "west" ? WEST : pin.node === "east" ? EAST : pin.node);
  const forward: {from: number; to: number; weight: number}[] = [],
    near: {a: number; b: number; weight: number}[] = [];
  const weights = netWeights(wires);
  wires.forEach((wire, w) => {
    const a = pins[wire.a],
      b = pins[wire.b],
      weight = weights[w];
    if (a.side === "E" && b.side === "W") forward.push({from: index(a), to: index(b), weight});
    else if (a.side === "W" && b.side === "E") forward.push({from: index(b), to: index(a), weight});
    else near.push({a: index(a), b: index(b), weight});
  });
  const chains = [...level.chains];
  for (let v = 0; v < nodes.length; v++) {
    if (hasWest) chains.push([WEST, v]);
    if (hasEast) chains.push([v, EAST]);
  }
  const ranks = rank({count: nodes.length + 2, forward, near, chains, stacks: level.stacks});
  // Ranks from 0 for the nodes; the borders stand one rank outside them.
  const lowest = nodes.length ? Math.min(...ranks.slice(0, nodes.length)) : 0;
  const nodeRank = ranks.slice(0, nodes.length).map(r => r - lowest + (hasWest ? 1 : 0));
  const top = Math.max(0, ...nodeRank);
  const layerOf = (pin: LevelPin) =>
    pin.node === "west" ? 0 : pin.node === "east" ? top + 1 : nodeRank[pin.node as number];
  const count = top + 1 + (hasEast ? 1 : 0);
  // --- 2. Elements --------------------------------------------------------
  const elements: Element[] = [];
  const nodeElement: number[] = [];
  nodes.forEach((node, i) => {
    nodeElement[i] = elements.length;
    elements.push({
      layer: nodeRank[i],
      node: i,
      height: node.height,
      width: node.width + node.margin.left + node.margin.right,
      top: node.margin.top,
      bottom: node.margin.bottom,
      order: node.order,
    });
  });
  const borderElement = new Map<number, number>();
  pins.forEach((pin, i) => {
    if (pin.node !== "west" && pin.node !== "east") return;
    borderElement.set(i, elements.length);
    elements.push({
      layer: layerOf(pin),
      border: pin.node,
      fixed: pin.across,
      height: 0,
      width: 0,
      top: 0,
      bottom: 0,
      order: nodes.length + i,
    });
  });
  const attachOf = (p: number): Attach => {
    const pin = pins[p];
    if (pin.node === "west" || pin.node === "east")
      return {element: borderElement.get(p)!, offset: 0, dir: pin.side === "E" ? "L" : "R", pin: p};
    return {element: nodeElement[pin.node], offset: pin.y, dir: pin.side === "E" ? "L" : "R", pin: p};
  };
  const channelOf = (p: number) => (pins[p].side === "E" ? layerOf(pins[p]) : layerOf(pins[p]) - 1);
  const dummies = new Map<string, number>();
  const visits: Visit[] = [];
  // Which way each wire runs from its first visit: reversed when it was
  // laid out from its b end.
  const reversed = new Uint8Array(wires.length);
  const wireVisits: Visit[][] = wires.map(() => []);
  wires.forEach((wire, w) => {
    let start = wire.a,
      end = wire.b;
    if (channelOf(start) > channelOf(end)) {
      [start, end] = [end, start];
      reversed[w] = 1;
    }
    const from = channelOf(start),
      to = channelOf(end);
    // A wire's own point in each rank it crosses. The ranks are ordered
    // with the points of one net in a rank as one, so that a net crosses a
    // rank as one line, as a bus is drawn; and with each wire's point free,
    // so that a net's wires part where they go different ways.
    const dummy = (layer: number) => {
      const key = `#${w}|${layer}`;
      let at = dummies.get(key);
      if (at === undefined) {
        at = elements.length;
        dummies.set(key, at);
        elements.push({
          layer,
          height: 0,
          width: 0,
          top: 0,
          bottom: 0,
          order: elements.length,
          net: wire.net,
        });
      }
      return at;
    };
    for (let c = from; c <= to; c++) {
      const entry: Attach = c === from ? attachOf(start) : {element: dummy(c), offset: 0, dir: "L"};
      const exit: Attach = c === to ? attachOf(end) : {element: dummy(c + 1), offset: 0, dir: "R"};
      const visit = {wire: w, channel: c, attaches: [entry, exit], entry, exit};
      visits.push(visit);
      wireVisits[w].push(visit);
    }
  });
  // --- 3. Order across the flow -----------------------------------------
  const layers: number[][] = Array.from({length: count}, () => []);
  elements.forEach((element, i) => layers[element.layer].push(i));
  const byChannel = new Map<number, Visit[]>();
  for (const visit of visits) {
    if (!byChannel.has(visit.channel)) byChannel.set(visit.channel, []);
    byChannel.get(visit.channel)!.push(visit);
  }
  const gapBetween = (a: number, b: number) => {
    const room = (e: number) => {
      const node = elements[e].node;
      return node === undefined ? null : (nodes[node].clearance ?? spacing.box);
    };
    const ra = room(a),
      rb = room(b);
    if (ra !== null && rb !== null) return Math.max(ra, rb);
    if (ra !== null || rb !== null) return Math.max(spacing.wire, Math.min(spacing.boxWire, ra ?? rb!));
    return spacing.wire;
  };
  // Where each element would stand if its layer were packed in its order.
  const estimate = new Float64Array(elements.length);
  const pack = (layer: number[]) => {
    let y = 0;
    layer.forEach((e, i) => {
      if (i) y += gapBetween(layer[i - 1], e);
      y += elements[e].top;
      estimate[e] = y;
      y += elements[e].height + elements[e].bottom;
    });
  };
  const at = (attach: Attach) => estimate[attach.element] + attach.offset;
  // What each element is pulled to by its neighbours in the layer before
  // (from the left) or after.
  // Whether the two ends of a loop, a wire that leaves and comes back into
  // one side of a rank, pull on each other as well.
  let loops = false;
  const partners = (channel: number, own: Dir) => {
    const pulls = new Map<number, number[]>();
    for (const visit of byChannel.get(channel) || []) {
      const loop = loops && visit.attaches.every(a => a.dir === own);
      for (const mine of visit.attaches) {
        if (mine.dir !== own) continue;
        for (const other of visit.attaches)
          if (loop ? other !== mine && other.element !== mine.element : other.dir !== own) {
            if (!pulls.has(mine.element)) pulls.set(mine.element, []);
            pulls.get(mine.element)!.push(at(other) - mine.offset);
          }
      }
    }
    return pulls;
  };
  const stackOf = new Map<number, number[]>();
  for (const stack of level.stacks) {
    const members = stack.map(v => nodeElement[v]);
    for (const e of members) stackOf.set(e, members);
  }
  // A stack stands together where its first member stands, in the order
  // the sheet wrote it in.
  const gather = (layer: number[]) => {
    const seen = new Set<number[]>();
    for (let i = 0; i < layer.length; i++) {
      const stack = stackOf.get(layer[i]);
      if (!stack || seen.has(stack)) continue;
      seen.add(stack);
      const rest = layer.filter(e => !stack.includes(e));
      layer.splice(0, layer.length, ...rest.slice(0, i), ...stack, ...rest.slice(i));
    }
    pack(layer);
  };
  const sortLayer = (k: number, pulls: Map<number, number[]>) => {
    const layer = layers[k];
    const key = new Map<number, number>();
    for (const e of layer) {
      const list = pulls.get(e);
      const centre = elements[e].height / 2;
      const fixed = elements[e].fixed;
      key.set(
        e,
        fixed !== undefined
          ? fixed
          : list?.length
            ? list.reduce((s, y) => s + y, 0) / list.length + centre
            : estimate[e] + centre,
      );
    }
    // A stack stands together, at where its members pull on the whole.
    for (const stack of new Set(layer.map(e => stackOf.get(e)).filter(one => !!one))) {
      const mean = stack!.reduce((s, e) => s + key.get(e)!, 0) / stack!.length;
      for (const e of stack!) key.set(e, mean);
    }
    layer.sort(
      (a, b) =>
        key.get(a)! - key.get(b)! ||
        (stackOf.get(a) ? elements[stackOf.get(a)![0]].order : elements[a].order) -
          (stackOf.get(b) ? elements[stackOf.get(b)![0]].order : elements[b].order) ||
        elements[a].order - elements[b].order,
    );
    gather(layer);
  };
  // Crossings between two ranks, by counting inversions (Barth, Mutzel and
  // Jünger): the wires sorted by where they leave, each crossing every wire
  // before it that arrives lower.
  // A loop, both of whose ends are on one side of the channel, crosses each
  // wire that meets that side between its ends, and each loop on that side
  // whose ends interleave with its own.
  const crossingsIn = (channel: number) => {
    const pairs: [number, number][] = [];
    const loops: {L: [number, number][]; R: [number, number][]} = {L: [], R: []};
    for (const visit of byChannel.get(channel) || []) {
      const left = visit.attaches.find(a => a.dir === "L"),
        right = visit.attaches.find(a => a.dir === "R");
      if (left && right) pairs.push([at(left), at(right)]);
      else {
        const ys = visit.attaches.map(at);
        loops[visit.attaches[0].dir].push([Math.min(...ys), Math.max(...ys)]);
      }
    }
    let looped = 0;
    for (const dir of ["L", "R"] as const)
      loops[dir].forEach(([lo, hi], i) => {
        for (const pair of pairs) {
          const y = dir === "L" ? pair[0] : pair[1];
          if (y > lo + 0.5 && y < hi - 0.5) looped++;
        }
        for (const [lo2, hi2] of loops[dir].slice(i + 1))
          if ((lo < lo2 && lo2 < hi && hi < hi2) || (lo2 < lo && lo < hi2 && hi2 < hi)) looped++;
      });
    if (pairs.length < 2) return looped;
    pairs.sort((p, q) => p[0] - q[0] || p[1] - q[1]);
    const values = [...new Set(pairs.map(p => p[1]))].sort((x, y) => x - y);
    const rankOf = new Map(values.map((v, i) => [v, i + 1]));
    const tree = new Int32Array(values.length + 1);
    let total = 0,
      seen = 0;
    for (const [, b] of pairs) {
      const r = rankOf.get(b)!;
      let below = 0;
      for (let i = r; i > 0; i -= i & -i) below += tree[i];
      total += seen - below;
      for (let i = r; i < tree.length; i += i & -i) tree[i]++;
      seen++;
    }
    return total + looped;
  };
  const crossings = () => {
    let total = 0;
    for (const channel of byChannel.keys()) total += crossingsIn(channel);
    return total;
  };
  // Neighbours in a rank change places wherever that crosses fewer wires
  // on either side of it: the sweeps move boxes far, this settles them.
  const transpose = () => {
    let better = true;
    for (let pass = 0; pass < 4 && better; pass++) {
      better = false;
      for (let k = 0; k < count; k++) {
        const layer = layers[k];
        for (let i = 0; i + 1 < layer.length; i++) {
          const a = layer[i],
            b = layer[i + 1];
          if (stackOf.get(a) || stackOf.get(b)) continue;
          if (elements[a].fixed !== undefined || elements[b].fixed !== undefined) continue;
          const before = crossingsIn(k - 1) + crossingsIn(k);
          layer[i] = b;
          layer[i + 1] = a;
          pack(layer);
          if (crossingsIn(k - 1) + crossingsIn(k) < before) better = true;
          else {
            layer[i] = a;
            layer[i + 1] = b;
            pack(layer);
          }
        }
      }
    }
  };
  const snapshot = () => layers.map(layer => [...layer]);
  const restore = (saved: number[][]) => {
    saved.forEach((layer, k) => {
      layers[k] = [...layer];
      pack(layers[k]);
    });
  };
  const sweep = (down: boolean) => {
    if (down) for (let k = 1; k < count; k++) sortLayer(k, partners(k - 1, "R"));
    else for (let k = count - 2; k >= 0; k--) sortLayer(k, partners(k, "L"));
  };
  // A start: the sheet's order, each layer then following the one before;
  // or, for a sheet drawn before, its boxes in the order they stood in.
  const start = (seeded: boolean) => {
    const prev = (e: number) => {
      const node = elements[e].node;
      return seeded && node !== undefined ? nodes[node].previous?.across : undefined;
    };
    for (let k = 0; k < count; k++) {
      const layer = layers[k];
      layer.sort(
        (a, b) =>
          (elements[a].fixed ?? prev(a) ?? Infinity) - (elements[b].fixed ?? prev(b) ?? Infinity) ||
          elements[a].order - elements[b].order,
      );
      gather(layer);
      if (!k) continue;
      sortLayer(k, partners(k - 1, "R"));
      if (!seeded) continue;
      const known = layer.filter(e => prev(e) !== undefined);
      const places = layer.map((e, i) => (prev(e) !== undefined ? i : -1)).filter(i => i >= 0);
      known.sort((a, b) => prev(a)! - prev(b)!);
      places.forEach((place, i) => {
        layer[place] = known[i];
      });
      gather(layer);
    }
  };
  // Each wire's own point in a rank, and the point its net shares there.
  const own = visits.map(visit => visit.attaches.map(attach => attach.element));
  const shared = new Map<number, number>();
  {
    const first = new Map<string, number>();
    elements.forEach((element, e) => {
      if (element.node !== undefined || element.border || element.net == null) return;
      const key = `${element.net}|${element.layer}`;
      if (!first.has(key)) first.set(key, e);
      shared.set(e, first.get(key)!);
    });
  }
  const mode = (bus: boolean) => {
    visits.forEach((visit, v) =>
      visit.attaches.forEach((attach, i) => {
        attach.element = bus ? (shared.get(own[v][i]) ?? own[v][i]) : own[v][i];
      }),
    );
    for (const layer of layers) layer.length = 0;
    elements.forEach((element, e) => {
      if (!bus || (shared.get(e) ?? e) === e) layers[element.layer].push(e);
    });
    for (const layer of layers) pack(layer);
  };
  const order = () => {
    let best: number[][] = [],
      fewest = Infinity;
    // The order a sheet drawn before keeps, and how many wires it crosses.
    let kept: {order: number[][]; crossings: number} | null = null;
    const seeds = nodes.some(node => node.previous) ? [true, false] : [false];
    for (const seed of seeds) {
      if (!seed) fewest = Infinity;
      start(seed);
      let current = crossings();
      if (current < fewest) {
        fewest = current;
        best = snapshot();
      }
      let idle = 0;
      for (let round = 0; round < 24 && idle < 4 && fewest > 0; round++) {
        sweep(round % 2 !== 1);
        current = crossings();
        if (current < fewest) {
          fewest = current;
          best = snapshot();
          idle = 0;
        } else idle++;
      }
      restore(best);
      transpose();
      current = crossings();
      if (current < fewest) {
        fewest = current;
        best = snapshot();
      }
      if (seed) kept = {order: best, crossings: fewest};
    }
    // A sheet that was drawn before keeps its order unless a fresh one
    // crosses clearly fewer wires: a drawing that jumps on every small edit
    // costs the reader more than a crossing or two.
    if (kept && fewest > kept.crossings - Math.max(2, kept.crossings / 10)) return kept;
    return {order: best, crossings: fewest};
  };
  // Wires of one net side by side in a rank cross it as one line, and a
  // point no wire stands on any more is gone.
  const settle = () => {
    const alias = new Map<number, number>();
    for (const layer of layers) {
      for (let i = 1; i < layer.length; i++) {
        const a = elements[layer[i - 1]],
          b = elements[layer[i]];
        if (a.node !== undefined || b.node !== undefined || a.border || b.border) continue;
        if (a.net == null || a.net !== b.net) continue;
        alias.set(layer[i], alias.get(layer[i - 1]) ?? layer[i - 1]);
      }
      const kept = layer.filter(e => !alias.has(e));
      layer.splice(0, layer.length, ...kept);
    }
    for (const visit of visits)
      for (const attach of visit.attaches) attach.element = alias.get(attach.element) ?? attach.element;
    const placed = new Set(layers.flat());
    elements.forEach((element, e) => {
      element.gone = !placed.has(e);
    });
  };
  // The bus is drawn first. Where it crosses wires, other orders are drawn
  // too: the net parted into its wires, and a loop's two ends pulled
  // together. One is kept only if, as routed, it crosses fewer wires: the
  // count between ranks only estimates what the routes cross. Pulling a
  // loop together inside a frame reshuffles the pins at its border, which
  // this level cannot weigh against the wires outside, so a frame with
  // border pins keeps its loops apart.
  const bends = (laid: LaidLevel) =>
    [...laid.wires.values()].reduce((n, points) => n + Math.max(0, points.length - 2), 0);
  mode(true);
  const first = order();
  restore(first.order);
  settle();
  const base = draw();
  if (!first.crossings) return base;
  const baseCrossings = drawnCrossings(base.wires),
    baseBends = bends(base);
  const drawn = [{laid: base, crossings: baseCrossings, bends: baseBends}];
  const parts = shared.size > new Set(shared.values()).size;
  const looped =
    !hasWest &&
    !hasEast &&
    visits.some(
      visit =>
        visit.attaches.every(a => a.dir === visit.attaches[0].dir) &&
        visit.attaches.every(a => elements[a.element].node !== undefined),
    );
  for (const [bus, pull] of [
    [false, false],
    [true, true],
    [false, true],
  ]) {
    if ((!bus && !parts) || (pull && !looped)) continue;
    loops = pull;
    mode(bus);
    const other = order();
    loops = false;
    if (other.crossings >= first.crossings) continue;
    restore(other.order);
    settle();
    const laid = draw();
    const crossings = drawnCrossings(laid.wires),
      turns = bends(laid);
    // Two more bends cost more than the crossing they save.
    if (crossings >= baseCrossings || turns - baseBends >= 2 * (baseCrossings - crossings)) continue;
    drawn.push({laid, crossings, bends: turns});
  }
  const fewest = (a: (typeof drawn)[0], b: (typeof drawn)[0]) => a.crossings - b.crossings || a.bends - b.bends;
  const best = drawn.toSorted(fewest)[0];
  if (!nodes.some(node => node.previous)) return best.laid;
  // A sheet drawn before keeps the order closest to the one it had, as the
  // sweeps do, unless another crosses clearly fewer wires: a net that parts
  // on one edit and joins on the next moves every box around it.
  const turned = (laid: LaidLevel) => {
    let count = 0;
    for (let i = 0; i < nodes.length; i++)
      for (let j = i + 1; j < nodes.length; j++) {
        const p = nodes[i].previous,
          q = nodes[j].previous;
        if (!p || !q || elements[nodeElement[i]].layer !== elements[nodeElement[j]].layer) continue;
        if (Math.sign(p.across - q.across) !== Math.sign(laid.nodes[i].y - laid.nodes[j].y)) count++;
      }
    return count;
  };
  const closest = drawn
    .map(one => ({...one, turned: turned(one.laid)}))
    .toSorted((a, b) => a.turned - b.turned || fewest(a, b))[0];
  return best.crossings < closest.crossings - Math.max(2, closest.crossings / 10) ? best.laid : closest.laid;
  function draw(): LaidLevel {
    // --- 4. Places across the flow ------------------------------------------
    const lp = new Programme();
    for (let e = 0; e < elements.length; e++) lp.variable();
    for (const layer of layers)
      for (let i = 1; i < layer.length; i++) {
        const a = layer[i - 1],
          b = layer[i];
        lp.atLeast(a, b, elements[a].height + elements[a].bottom + gapBetween(a, b) + elements[b].top);
      }
    const real = (e: number) => elements[e].node !== undefined;
    for (const visit of visits) {
      const left = visit.attaches.filter(a => a.dir === "L"),
        right = visit.attaches.filter(a => a.dir === "R");
      for (const l of left)
        for (const r of right) {
          const weight = real(l.element) && real(r.element) ? 1 : real(l.element) || real(r.element) ? 2 : 8;
          lp.near(l.element, r.element, l.offset - r.offset, weight);
        }
      // A loop back into one channel only asks to be short.
      if (!left.length || !right.length) {
        const [a, b] = visit.attaches;
        lp.near(a.element, b.element, a.offset - b.offset, 0.25);
      }
    }
    for (const row of level.rows)
      for (let i = 1; i < row.length; i++) {
        const a = nodeElement[row[i - 1]],
          b = nodeElement[row[i]];
        lp.near(a, b, (elements[a].height - elements[b].height) / 2, 4);
      }
    const ys = lp.solve();
    let least = Infinity;
    for (let e = 0; e < elements.length; e++) if (!elements[e].gone) least = Math.min(least, ys[e] - elements[e].top);
    const y = elements.map((_, e) => Math.round(ys[e] - least));
    const yOf = (a: Attach) => y[a.element] + a.offset;
    // --- 5. Routes --------------------------------------------------------
    interface Trunk {
      visits: Visit[];
      lo: number;
      hi: number;
      left: number[];
      right: number[];
      track: number;
      x: number;
    }
    const trunksOf = new Map<number, Trunk[]>();
    const trunkOfVisit = new Map<Visit, Trunk>();
    const close = (a: number, b: number) => Math.abs(a - b) < 0.5;
    for (const [channel, list] of byChannel) {
      // Visits of one net whose runs meet are one trunk.
      const root = list.map((_, i) => i);
      const find = (i: number): number => (root[i] === i ? i : (root[i] = find(root[i])));
      const range = (v: Visit) => {
        const ys = v.attaches.map(yOf);
        return [Math.min(...ys), Math.max(...ys)];
      };
      const ranges = list.map(range);
      for (let i = 0; i < list.length; i++)
        for (let j = i + 1; j < list.length; j++) {
          const net = wires[list[i].wire].net;
          if (net === null || net !== wires[list[j].wire].net) continue;
          if (ranges[i][0] <= ranges[j][1] + 0.5 && ranges[j][0] <= ranges[i][1] + 0.5) root[find(i)] = find(j);
        }
      const groups = new Map<number, Trunk>();
      list.forEach((visit, i) => {
        const r = find(i);
        if (!groups.has(r))
          groups.set(r, {visits: [], lo: Infinity, hi: -Infinity, left: [], right: [], track: -1, x: 0});
        const trunk = groups.get(r)!;
        trunk.visits.push(visit);
        trunk.lo = Math.min(trunk.lo, ranges[i][0]);
        trunk.hi = Math.max(trunk.hi, ranges[i][1]);
        for (const a of visit.attaches) {
          const list = a.dir === "L" ? trunk.left : trunk.right;
          if (!list.some(one => close(one, yOf(a)))) list.push(yOf(a));
        }
        trunkOfVisit.set(visit, trunk);
      });
      trunksOf.set(channel, [...groups.values()]);
    }
    // Tracks: an order of the trunks that crosses least, then the lowest
    // track each can take beside those it runs alongside.
    const tracksIn = new Map<number, number>();
    for (const [channel, trunks] of trunksOf) {
      const tall = trunks.filter(t => t.hi - t.lo > 0.5);
      const inside = (y: number, t: Trunk) => y > t.lo + 0.5 && y < t.hi - 0.5;
      const cost = (a: Trunk, b: Trunk) =>
        a.right.filter(y => inside(y, b)).length + b.left.filter(y => inside(y, a)).length;
      const overlap = (a: Trunk, b: Trunk) => a.lo <= b.hi + spacing.wire / 2 && b.lo <= a.hi + spacing.wire / 2;
      const edges: {from: number; to: number; weight: number}[] = [];
      for (let i = 0; i < tall.length; i++)
        for (let j = i + 1; j < tall.length; j++) {
          const a = tall[i],
            b = tall[j];
          if (!overlap(a, b)) continue;
          // A wire entering one trunk level with a wire leaving the other
          // would run on top of it: that order is not a choice.
          const must = (p: Trunk, q: Trunk) => p.left.some(y => q.right.some(z => close(y, z)));
          if (must(a, b)) edges.push({from: i, to: j, weight: 1e6});
          if (must(b, a)) edges.push({from: j, to: i, weight: 1e6});
          const ab = cost(a, b),
            ba = cost(b, a);
          if (ab < ba) edges.push({from: i, to: j, weight: ba - ab});
          else if (ba < ab) edges.push({from: j, to: i, weight: ab - ba});
        }
      // Ties go by height: a trunk higher up stands to the left, as wires
      // that leave a column in order and turn down do not cross.
      const sequence = greedyOrder(tall.length, edges);
      let tracks = 0;
      sequence.forEach((t, i) => {
        let track = 0;
        for (const u of sequence.slice(0, i)) if (overlap(tall[t], tall[u])) track = Math.max(track, tall[u].track + 1);
        tall[t].track = track;
        tracks = Math.max(tracks, track + 1);
      });
      tracksIn.set(channel, tracks);
    }
    // Names on wires: each beside the pin its wire leaves, in the zone of the
    // channel between that pin's rank and the first track.
    const zone = new Map<string, number>();
    const labelled: {wire: number; attach: Attach; channel: number}[] = [];
    wires.forEach((wire, w) => {
      if (!wire.label) return;
      for (const visit of wireVisits[w])
        for (const a of visit.attaches)
          if (a.pin === wire.label.at) {
            labelled.push({wire: w, attach: a, channel: visit.channel});
            const key = `${visit.channel}${a.dir}`;
            zone.set(key, Math.max(zone.get(key) || 0, wire.label.width + 12));
          }
    });
    // Ranks and channels along the flow.
    const layerWidth = layers.map(layer => Math.max(0, ...layer.map(e => elements[e].width)));
    const channelLeft = new Map<number, number>(),
      channelWidth = new Map<number, number>();
    const layerX: number[] = [];
    let x = 0;
    for (let c = -1; c < count; c++) {
      const tracks = tracksIn.get(c) || 0;
      const zones = (zone.get(`${c}L`) || 0) + (zone.get(`${c}R`) || 0);
      const inner = c >= 0 && c < count - 1;
      const pad = spacing.boxWire;
      let width = zones + (tracks ? 2 * pad + (tracks - 1) * spacing.wire : 0);
      if (inner) width = Math.max(width, spacing.rank);
      if (c === 0 && hasWest) width = Math.max(width, level.border?.west || 0);
      if (c === count - 2 && hasEast) width = Math.max(width, level.border?.east || 0);
      if (!inner && (tracks || zones)) width = Math.max(width, pad);
      width = Math.ceil(width);
      channelLeft.set(c, x);
      channelWidth.set(c, width);
      x += width;
      if (c + 1 < count) {
        layerX[c + 1] = x;
        x += Math.ceil(layerWidth[c + 1]);
      }
    }
    const width = x;
    // Each trunk's x: its track, after the names on the left of the channel.
    for (const [channel, trunks] of trunksOf) {
      const tracks = tracksIn.get(channel) || 0;
      const room = channelWidth.get(channel)! - (zone.get(`${channel}L`) || 0) - (zone.get(`${channel}R`) || 0);
      const first =
        channelLeft.get(channel)! + (zone.get(`${channel}L`) || 0) + (room - (tracks - 1) * spacing.wire) / 2;
      for (const trunk of trunks) trunk.x = trunk.track < 0 ? NaN : Math.round(first + trunk.track * spacing.wire);
    }
    const nodeAt: Point[] = nodes.map((node, i) => {
      const e = nodeElement[i],
        layer = elements[e].layer;
      return {
        x: Math.round(layerX[layer] + (layerWidth[layer] - elements[e].width) / 2 + node.margin.left),
        y: y[e],
      };
    });
    // Where a pin's wire ends, and where it meets the side of its box.
    const ends = (p: number): Point[] => {
      const pin = pins[p];
      if (pin.node === "west") return [{x: 0, y: y[borderElement.get(p)!]}];
      if (pin.node === "east") return [{x: width, y: y[borderElement.get(p)!]}];
      const node = nodeAt[pin.node],
        own = nodes[pin.node];
      const real = {x: node.x + pin.x, y: node.y + pin.realY};
      const side = {x: node.x + (pin.side === "E" ? own.width : 0), y: node.y + pin.y};
      return close(real.y, side.y) ? [real, side] : [real, {x: real.x, y: side.y}, side];
    };
    const routes = new Map<string, Point[]>();
    wires.forEach((wire, w) => {
      const list = wireVisits[w];
      const first = list[0].entry.pin!,
        last = list[list.length - 1].exit.pin!;
      const points: Point[] = [...ends(first)];
      for (const visit of list) {
        const trunk = trunkOfVisit.get(visit)!;
        const from = yOf(visit.entry),
          to = yOf(visit.exit);
        if (!Number.isNaN(trunk.x)) points.push({x: trunk.x, y: from}, {x: trunk.x, y: to});
      }
      points.push(...ends(last).reverse());
      const route = simplify(points);
      routes.set(wire.id, reversed[w] ? route.reverse() : route);
    });
    const labels = new Map<string, Rect>();
    for (const {wire, attach, channel} of labelled) {
      const {width: w, height: h} = wires[wire].label!;
      const left = channelLeft.get(channel)!,
        right = left + channelWidth.get(channel)!;
      labels.set(wires[wire].id, {
        x: Math.round(attach.dir === "L" ? left + 6 : right - 6 - w),
        y: yOf(attach) - h - 1,
        width: w,
        height: h,
      });
    }
    // Junctions: where a trunk branches, three ways or four.
    const junctions: (Point & {wire: string})[] = [];
    for (const trunks of trunksOf.values())
      for (const trunk of trunks) {
        if (Number.isNaN(trunk.x)) continue;
        const levels: number[] = [];
        for (const y of [...trunk.left, ...trunk.right]) if (!levels.some(one => close(one, y))) levels.push(y);
        for (const level of levels) {
          const ways =
            (trunk.left.some(y => close(y, level)) ? 1 : 0) +
            (trunk.right.some(y => close(y, level)) ? 1 : 0) +
            (level > trunk.lo + 0.5 ? 1 : 0) +
            (level < trunk.hi - 0.5 ? 1 : 0);
          if (ways < 3) continue;
          // The dot belongs to the wire that runs on through it.
          const through =
            trunk.visits.find(v => {
              const a = yOf(v.entry),
                b = yOf(v.exit);
              return Math.min(a, b) < level - 0.5 && Math.max(a, b) > level + 0.5;
            }) || trunk.visits.find(v => close(yOf(v.entry), level) || close(yOf(v.exit), level))!;
          junctions.push({x: trunk.x, y: level, wire: wires[through.wire].id});
        }
      }
    let height = 0;
    for (let e = 0; e < elements.length; e++)
      if (!elements[e].gone) height = Math.max(height, y[e] + elements[e].height + elements[e].bottom);
    const borders = new Map<number, number>();
    for (const [p, e] of borderElement) borders.set(p, y[e]);
    return {width, height, nodes: nodeAt, borders, wires: routes, labels, junctions, ranks: nodeRank};
  }
  // Where the routes of two different nets cross, each point once.
  function drawnCrossings(routes: Map<string, Point[]>): number {
    const netOf = new Map(wires.map((wire, w) => [wire.id, wire.net ?? `#${w}`]));
    const across: {x: number; lo: number; hi: number; net: string}[] = [],
      along: {y: number; lo: number; hi: number; net: string}[] = [];
    for (const [id, points] of routes)
      for (let i = 1; i < points.length; i++) {
        const a = points[i - 1],
          b = points[i];
        const net = netOf.get(id)!;
        if (Math.abs(a.x - b.x) < 0.5) across.push({x: a.x, lo: Math.min(a.y, b.y), hi: Math.max(a.y, b.y), net});
        else if (Math.abs(a.y - b.y) < 0.5) along.push({y: a.y, lo: Math.min(a.x, b.x), hi: Math.max(a.x, b.x), net});
      }
    const seen = new Set<string>();
    for (const v of across)
      for (const h of along)
        if (v.net !== h.net && v.x > h.lo + 0.5 && v.x < h.hi - 0.5 && h.y > v.lo + 0.5 && h.y < v.hi - 0.5)
          seen.add(`${Math.round(v.x)},${Math.round(h.y)}`);
    return seen.size;
  }
}

/** A polyline with its repeated points and straight-through corners gone. */
export function simplify(points: Point[]): Point[] {
  const out: Point[] = [];
  for (const p of points) {
    const last = out[out.length - 1];
    if (last && Math.abs(last.x - p.x) < 0.01 && Math.abs(last.y - p.y) < 0.01) continue;
    out.push({x: p.x, y: p.y});
    while (out.length >= 3) {
      const [a, b, c] = out.slice(-3);
      const straight =
        (Math.abs(a.x - b.x) < 0.01 && Math.abs(b.x - c.x) < 0.01) ||
        (Math.abs(a.y - b.y) < 0.01 && Math.abs(b.y - c.y) < 0.01);
      if (!straight) break;
      out.splice(out.length - 2, 1);
    }
  }
  return out;
}

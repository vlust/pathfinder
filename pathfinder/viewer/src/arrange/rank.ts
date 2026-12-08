/* Ranks: which column along the flow each box stands in.
 *
 * Network simplex layering (Gansner et al.) gives every box the rank that
 * makes the wires shortest in total while each wire that has a direction
 * runs forward by at least one rank. A wire with no direction, two pins on
 * one side, only asks to be short, which puts its ends in one rank where
 * nothing stops it. Hints are constraints of the same kind: a chain is an
 * order, a stack is one rank shared.
 *
 * Wires that run in a circle cannot all run forward. Before ranking, the
 * fewest (by weight) are let go of their direction, by the greedy ordering
 * of Eades, Lin and Smyth: such a wire then only asks to be short, and is
 * drawn as a loop back where its ends fall. A hint is let go last.
 */
import {Programme} from "./simplex.ts";

export interface Ranking {
  count: number;
  /** `to` stands after `from`. */
  forward: {from: number; to: number; weight: number}[];
  /** The two stand near each other, ideally in one rank. */
  near: {a: number; b: number; weight: number}[];
  /** Each after the one before it, in a chain the sheet states. */
  chains: [number, number][];
  /** Groups that share one rank. */
  stacks: number[][];
}

/** An order of `count` nodes in which the edges that run backwards weigh
 * little: those are the ones to let go. */
export function greedyOrder(count: number, edges: {from: number; to: number; weight: number}[]): number[] {
  const outs: number[][] = Array.from({length: count}, () => []),
    ins: number[][] = Array.from({length: count}, () => []);
  edges.forEach((edge, i) => {
    if (edge.from === edge.to) return;
    outs[edge.from].push(i);
    ins[edge.to].push(i);
  });
  const gone = new Uint8Array(count);
  const outW = new Float64Array(count),
    inW = new Float64Array(count);
  for (const edge of edges) {
    if (edge.from === edge.to) continue;
    outW[edge.from] += edge.weight;
    inW[edge.to] += edge.weight;
  }
  const head: number[] = [],
    tail: number[] = [];
  const remove = (v: number) => {
    gone[v] = 1;
    for (const i of outs[v]) inW[edges[i].to] -= edges[i].weight;
    for (const i of ins[v]) outW[edges[i].from] -= edges[i].weight;
  };
  const live = (v: number, list: number[][], end: "to" | "from") => list[v].some(i => !gone[edges[i][end]]);
  let left = count;
  while (left) {
    let changed = true;
    while (changed) {
      changed = false;
      for (let v = 0; v < count; v++) {
        if (gone[v]) continue;
        if (!live(v, outs, "to")) {
          tail.unshift(v);
          remove(v);
          left--;
          changed = true;
        } else if (!live(v, ins, "from")) {
          head.push(v);
          remove(v);
          left--;
          changed = true;
        }
      }
    }
    if (!left) break;
    let best = -1,
      score = -Infinity;
    for (let v = 0; v < count; v++)
      if (!gone[v] && outW[v] - inW[v] > score + 1e-9) {
        score = outW[v] - inW[v];
        best = v;
      }
    head.push(best);
    remove(best);
    left--;
  }
  return [...head, ...tail];
}

/** How much each wire weighs in a ranking: a net of k pins weighs as one
 * wire spread over its k - 1 wires (the star model of a hyperedge). A
 * supply or ground net touches nearly every part, so at full weight its
 * wires would pull every part into the rank beside its tag and stack the
 * sheet in one column; spread, a net counts as much as any one signal. */
export function netWeights(wires: {a: number; b: number; net?: string | null}[]): number[] {
  const pinsOf = new Map<string, Set<number>>();
  for (const wire of wires) {
    if (wire.net == null) continue;
    let set = pinsOf.get(wire.net);
    if (!set) pinsOf.set(wire.net, (set = new Set()));
    set.add(wire.a).add(wire.b);
  }
  return wires.map(wire => (wire.net == null ? 1 : 1 / Math.max(1, pinsOf.get(wire.net)!.size - 1)));
}

/** Each node's rank, the lowest 0. */
export function rank(problem: Ranking): number[] {
  const {count} = problem;
  // A stack is one node to the ranking.
  const root = Array.from({length: count}, (_, i) => i);
  const find = (v: number): number => (root[v] === v ? v : (root[v] = find(root[v])));
  for (const stack of problem.stacks) for (const v of stack.slice(1)) root[find(v)] = find(stack[0]);
  const HINT = 1000;
  const directed = [
    ...problem.forward.map(edge => ({from: find(edge.from), to: find(edge.to), weight: edge.weight, hint: false})),
    ...problem.chains.map(([from, to]) => ({from: find(from), to: find(to), weight: HINT, hint: true})),
  ].filter(edge => edge.from !== edge.to);
  const order = greedyOrder(count, directed);
  const position = new Int32Array(count);
  order.forEach((v, i) => {
    position[v] = i;
  });
  const lp = new Programme();
  for (let v = 0; v < count; v++) lp.variable();
  for (const edge of directed) {
    if (position[edge.from] < position[edge.to]) lp.atLeast(edge.from, edge.to, 1, edge.hint ? 0.01 : edge.weight);
    else if (!edge.hint) lp.near(edge.from, edge.to, 0, edge.weight);
  }
  for (const {a, b, weight} of problem.near) if (find(a) !== find(b)) lp.near(find(a), find(b), 0, weight);
  const solved = lp.solve();
  const ranks = Array.from({length: count}, (_, v) => solved[find(v)]);
  // Ranks are whole: an optimum of whole gaps is whole, up to rounding.
  const lowest = Math.min(...ranks);
  return ranks.map(r => Math.round(r - lowest));
}

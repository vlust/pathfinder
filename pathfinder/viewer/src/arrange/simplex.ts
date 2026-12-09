/* Difference constraints, solved by network simplex.
 *
 * Every placement question the arranger asks is the same linear programme:
 * numbers on a line (a part's layer, a box's height on the sheet) that must
 * keep apart by at least so much (`atLeast`), and that should stand as near
 * as they can to an offset from each other (`near`), some more than others.
 * Gansner, Koutsofios, North and Vo solved exactly this for drawing layered
 * graphs ("A technique for drawing directed graphs", 1993): the dual of the
 * programme is a minimum-cost flow, and network simplex finds the optimum,
 * not an approximation. An optimum of a weighted sum of distances puts lines
 * exactly level wherever the constraints allow, which is what a schematic
 * wants: a wire either runs straight or bends on purpose, never by a pixel.
 *
 * A `near` term, |x_v - x_u - offset|, is not a difference constraint, and
 * the paper's trick makes it one: a new variable z below both, `x_u - z >= 0`
 * and `x_v - z >= offset`, each weighted; at the optimum z is the lower of
 * the two, and the cost is the distance plus a constant.
 */

/** A linear programme of difference constraints over `count` variables. */
export class Programme {
  count = 0;
  readonly from: number[] = [];
  readonly to: number[] = [];
  readonly minlen: number[] = [];
  readonly weight: number[] = [];
  /** A new variable, by its index. */
  variable(): number {
    return this.count++;
  }
  /** `x[v] - x[u] >= gap`; a weight also pulls `v` down onto that bound. */
  atLeast(u: number, v: number, gap: number, weight = 0) {
    this.from.push(u);
    this.to.push(v);
    this.minlen.push(gap);
    this.weight.push(weight);
  }
  /** Ask, with `weight`, that `x[v] - x[u]` be `offset`. */
  near(u: number, v: number, offset: number, weight: number) {
    if (u === v || weight <= 0) return;
    const z = this.variable();
    this.atLeast(z, u, 0, weight);
    this.atLeast(z, v, offset, weight);
  }
  /** The values, lowest 0, of an optimum. The constraints must be acyclic. */
  solve(): number[] {
    return simplex(this);
  }
}

const EPSILON = 1e-7;

function simplex(p: Programme): number[] {
  const n = p.count;
  if (!n) return [];
  // Parallel constraints are one: the tightest gap, the weights summed.
  const pairs = new Map<string, number>();
  const from: number[] = [],
    to: number[] = [],
    minlen: number[] = [],
    weight: number[] = [];
  for (let i = 0; i < p.from.length; i++) {
    const key = `${p.from[i]}>${p.to[i]}`;
    const at = pairs.get(key);
    if (at === undefined) {
      pairs.set(key, from.length);
      from.push(p.from[i]);
      to.push(p.to[i]);
      minlen.push(p.minlen[i]);
      weight.push(p.weight[i]);
    } else {
      minlen[at] = Math.max(minlen[at], p.minlen[i]);
      weight[at] += p.weight[i];
    }
  }
  // One tree must span everything: a component on its own hangs from a
  // root that asks nothing of it.
  const incident: number[][] = Array.from({length: n + 1}, () => []);
  const link = (e: number) => {
    incident[from[e]].push(e);
    incident[to[e]].push(e);
  };
  for (let e = 0; e < from.length; e++) link(e);
  const seen = new Uint8Array(n + 1);
  const root = n;
  const firsts: number[] = [];
  for (let v = 0; v < n; v++) {
    if (seen[v]) continue;
    firsts.push(v);
    const stack = [v];
    seen[v] = 1;
    while (stack.length) {
      const u = stack.pop()!;
      for (const e of incident[u]) {
        const w = from[e] === u ? to[e] : from[e];
        if (!seen[w]) {
          seen[w] = 1;
          stack.push(w);
        }
      }
    }
  }
  if (firsts.length > 1)
    for (const v of firsts) {
      from.push(root);
      to.push(v);
      minlen.push(0);
      weight.push(0);
      link(from.length - 1);
    }
  const nodes = firsts.length > 1 ? n + 1 : n;
  const E = from.length;
  // A first feasible answer: the longest path from the sources.
  const rank = new Float64Array(nodes);
  {
    const indegree = new Int32Array(nodes);
    for (let e = 0; e < E; e++) indegree[to[e]]++;
    const queue: number[] = [];
    for (let v = 0; v < nodes; v++) if (!indegree[v]) queue.push(v);
    const done = new Uint8Array(nodes);
    const level = new Float64Array(nodes).fill(-Infinity);
    for (const v of queue) level[v] = 0;
    for (let head = 0; head < queue.length; head++) {
      const u = queue[head];
      done[u] = 1;
      for (const e of incident[u]) {
        if (from[e] !== u) continue;
        const v = to[e];
        level[v] = Math.max(level[v], level[u] + minlen[e]);
        if (!--indegree[v]) queue.push(v);
      }
    }
    if (queue.length < nodes) throw new Error("difference constraints with a cycle");
    for (let v = 0; v < nodes; v++) rank[v] = level[v];
  }
  const slack = (e: number) => rank[to[e]] - rank[from[e]] - minlen[e];
  // A feasible tree of tight constraints, grown from the first node: where
  // it can grow no further, the tree moves as one onto its nearest edge.
  const inTree = new Uint8Array(E);
  const member = new Uint8Array(nodes);
  const treeEdges: number[][] = Array.from({length: nodes}, () => []);
  let size = 1;
  member[0] = 1;
  const members = [0];
  const grow = () => {
    const stack = [...members];
    while (stack.length) {
      const u = stack.pop()!;
      for (const e of incident[u]) {
        const w = from[e] === u ? to[e] : from[e];
        if (member[w] || Math.abs(slack(e)) > EPSILON) continue;
        member[w] = 1;
        members.push(w);
        inTree[e] = 1;
        treeEdges[u].push(e);
        treeEdges[w].push(e);
        size++;
        stack.push(w);
      }
    }
  };
  grow();
  while (size < nodes) {
    let best = -1,
      bestSlack = Infinity;
    for (let e = 0; e < E; e++)
      if (member[from[e]] !== member[to[e]]) {
        const s = slack(e);
        if (s < bestSlack) {
          bestSlack = s;
          best = e;
        }
      }
    const delta = member[from[best]] ? bestSlack : -bestSlack;
    for (const v of members) rank[v] += delta;
    grow();
  }
  // Each tree edge's cut value says whether loosening it would lower the
  // cost; one that would leaves, and the tightest edge across its cut enters.
  const parentEdge = new Int32Array(nodes).fill(-1);
  const parent = new Int32Array(nodes).fill(-1);
  const low = new Int32Array(nodes),
    lim = new Int32Array(nodes);
  const cut = new Float64Array(E);
  const labelTree = () => {
    // Post-order numbering from node 0, iteratively.
    parentEdge.fill(-1);
    parent.fill(-1);
    let next = 1;
    const stack: [number, number][] = [[0, 0]];
    const visited = new Uint8Array(nodes);
    visited[0] = 1;
    low[0] = 1;
    while (stack.length) {
      const top = stack[stack.length - 1];
      const [v, i] = top;
      if (i < treeEdges[v].length) {
        top[1]++;
        const e = treeEdges[v][i];
        const w = from[e] === v ? to[e] : from[e];
        if (visited[w]) continue;
        visited[w] = 1;
        parent[w] = v;
        parentEdge[w] = e;
        low[w] = next;
        stack.push([w, 0]);
      } else {
        lim[v] = next++;
        stack.pop();
      }
    }
  };
  const order: number[] = [];
  const postorder = () => {
    order.length = 0;
    const byLim = new Int32Array(nodes + 1);
    for (let v = 0; v < nodes; v++) byLim[lim[v]] = v;
    for (let l = 1; l <= nodes; l++) order.push(byLim[l]);
  };
  const cutValues = () => {
    postorder();
    for (const child of order) {
      if (child === 0) continue;
      const p = parent[child],
        te = parentEdge[child];
      const childIsTail = from[te] === child;
      let value = weight[te];
      for (const e of incident[child]) {
        if (e === te) continue;
        const isOut = from[e] === child;
        const other = isOut ? to[e] : from[e];
        if (other === p && inTree[e]) continue;
        const pointsToHead = isOut === childIsTail;
        value += pointsToHead ? weight[e] : -weight[e];
        if (inTree[e]) value += pointsToHead ? -cut[e] : cut[e];
      }
      cut[te] = value;
    }
  };
  const below = (v: number, top: number) => low[top] <= lim[v] && lim[v] <= lim[top];
  labelTree();
  cutValues();
  const limit = 20 * nodes + 200;
  for (let round = 0; round < limit; round++) {
    let leaving = -1;
    for (let v = 1; v < nodes; v++) {
      const e = parentEdge[v];
      if (e >= 0 && cut[e] < -EPSILON) {
        leaving = e;
        break;
      }
    }
    if (leaving < 0) break;
    // The side of the cut the leaving edge's tail is on.
    let v = from[leaving],
      w = to[leaving];
    let tail = v,
      flip = false;
    if (lim[v] > lim[w]) {
      tail = w;
      flip = true;
    }
    let entering = -1,
      least = Infinity;
    for (let e = 0; e < E; e++) {
      if (inTree[e]) continue;
      if (flip === below(from[e], tail) && flip !== below(to[e], tail)) {
        const s = slack(e);
        if (s < least) {
          least = s;
          entering = e;
        }
      }
    }
    if (entering < 0) break;
    inTree[leaving] = 0;
    for (const end of [from[leaving], to[leaving]]) {
      const list = treeEdges[end];
      list.splice(list.indexOf(leaving), 1);
    }
    inTree[entering] = 1;
    treeEdges[from[entering]].push(entering);
    treeEdges[to[entering]].push(entering);
    labelTree();
    cutValues();
    // Ranks follow the tree down from node 0.
    const pre = [0];
    for (let i = 0; i < pre.length; i++) {
      const u = pre[i];
      for (const e of treeEdges[u]) {
        const x = from[e] === u ? to[e] : from[e];
        if (parent[x] !== u) continue;
        rank[x] = from[e] === u ? rank[u] + minlen[e] : rank[u] - minlen[e];
        pre.push(x);
      }
    }
    v = w = 0;
  }
  let lowest = Infinity;
  for (let v = 0; v < n; v++) lowest = Math.min(lowest, rank[v]);
  const out: number[] = new Array(n);
  for (let v = 0; v < n; v++) out[v] = Math.round((rank[v] - lowest) * 1e6) / 1e6;
  return out;
}

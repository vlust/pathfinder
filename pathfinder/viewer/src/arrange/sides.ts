/* Which way each free pin faces, decided with the ranks.
 *
 * A pin faces what it meets, so its wire leaves on one side of its box and
 * arrives on the facing side of the other, instead of doubling back around
 * either. What it meets stands where the ranks put it, and the ranks depend
 * on which way the pins face: so the two are settled together, ranking the
 * boxes with the sides known so far, turning every free pin (and every
 * group of pins that turns as one) towards the mean rank of what it meets,
 * and ranking again, until nothing turns. Ranking is cheap, so this costs
 * a few milliseconds where laying a sheet out twice, as a probe and again
 * with the sides fixed, cost a whole layout.
 *
 * A pin fixed on the north or south of its box (a symbol's anchor) has its
 * side, but its wire still leaves for the west or the east; that way is
 * chosen here like a free pin's.
 */
import {netWeights, rank} from "./rank.ts";

export type Flow = "W" | "E";
export interface SidePin {
  id: string;
  box: number;
  /** The side on the box, where it is fixed. */
  fixed?: "W" | "E" | "N" | "S";
  group?: string;
  prefer?: Flow;
}
export interface SideProblem {
  boxes: number;
  pins: SidePin[];
  /** Pairs of groups on one box that face apart. */
  apart: {box: number; a: string; b: string}[];
  wires: {a: number; b: number; net?: string}[];
  chains: [number, number][];
  stacks: number[][];
}

/** The way every pin's wire leaves its box, and each box's rank along the
 * flow as the sides were settled. */
export function decideSides(problem: SideProblem): {flow: Flow[]; ranks: number[]; against: number} {
  const {pins, wires} = problem;
  // Pins that turn together are one choice.
  const choiceOf = new Map<string, number>();
  const choices: {pins: number[]; side?: Flow; prefer?: Flow; apart?: number}[] = [];
  pins.forEach((pin, i) => {
    if (pin.fixed === "W" || pin.fixed === "E") return;
    const key = pin.fixed || !pin.group ? `#${i}` : `${pin.box}|${pin.group}`;
    let c = choiceOf.get(key);
    if (c === undefined) {
      c = choices.length;
      choiceOf.set(key, c);
      choices.push({pins: [], prefer: pin.prefer});
    }
    choices[c].pins.push(i);
    choiceOf.set(`pin:${i}`, c);
  });
  for (const {box, a, b} of problem.apart) {
    const ca = choiceOf.get(`${box}|${a}`),
      cb = choiceOf.get(`${box}|${b}`);
    if (ca === undefined || cb === undefined) continue;
    choices[ca].apart = cb;
    choices[cb].apart = ca;
  }
  const sideOf = (p: number): Flow | undefined => {
    const fixed = pins[p].fixed;
    if (fixed === "W" || fixed === "E") return fixed;
    const c = choices[choiceOf.get(`pin:${p}`)!];
    return c.side;
  };
  const wiresOf: number[][] = pins.map(() => []);
  wires.forEach((wire, w) => {
    wiresOf[wire.a].push(w);
    wiresOf[wire.b].push(w);
  });
  const weights = netWeights(wires);
  const stackOf = new Map<number, number>();
  problem.stacks.forEach((stack, n) => {
    for (const box of stack) stackOf.set(box, n);
  });
  // Settled from a start: each choice facing the way it prefers, or every
  // free pin open, so that only the fixed pins rank the first round.
  const settle = (seeded: boolean) => {
    for (const choice of choices) choice.side = seeded ? choice.prefer : undefined;
    let ranks: number[] = [];
    for (let round = 0; round < 6; round++) {
      const forward: {from: number; to: number; weight: number}[] = [],
        near: {a: number; b: number; weight: number}[] = [];
      wires.forEach((wire, w) => {
        const weight = weights[w];
        const sa = sideOf(wire.a),
          sb = sideOf(wire.b);
        const ba = pins[wire.a].box,
          bb = pins[wire.b].box;
        if (ba === bb) return;
        if ((sa === "E" && sb !== "E") || (sa === undefined && sb === "W")) forward.push({from: ba, to: bb, weight});
        else if ((sa === "W" && sb !== "W") || (sa === undefined && sb === "E"))
          forward.push({from: bb, to: ba, weight});
        else if (sa === undefined && sb === undefined) forward.push({from: ba, to: bb, weight});
        else near.push({a: ba, b: bb, weight});
      });
      ranks = rank({count: problem.boxes, forward, near, chains: problem.chains, stacks: problem.stacks});
      let changed = false;
      // How strongly a choice's pins are pulled east (positive) or west.
      const pull = (c: number) => {
        let sum = 0;
        for (const p of choices[c].pins)
          for (const w of wiresOf[p]) {
            const other = wires[w].a === p ? wires[w].b : wires[w].a;
            sum += weights[w] * Math.sign(ranks[pins[other].box] - ranks[pins[p].box]);
            // A pin also leans to face the pin it meets: where that one faces
            // east this one wants to stand east of it, facing west. Where the
            // ranks tie, which a wire between two pins on one side asks for,
            // this is what turns them apart. Two boxes of one stack are the
            // exception: a wire between them runs along the channel beside
            // the stack, so they face the same way.
            const there = sideOf(other);
            const along =
              pins[other].box !== pins[p].box &&
              stackOf.has(pins[p].box) &&
              stackOf.get(pins[p].box) === stackOf.get(pins[other].box);
            if (there) sum += weights[w] * (there === "E" ? -0.75 : 0.75) * (along ? -1 : 1);
          }
        return sum;
      };
      choices.forEach((choice, c) => {
        let score = pull(c);
        if (choice.apart !== undefined) score -= pull(choice.apart);
        const side: Flow = score > 0 ? "E" : score < 0 ? "W" : (choice.side ?? choice.prefer ?? "E");
        if (side !== choice.side) {
          choice.side = side;
          changed = true;
        }
      });
      // Groups that face apart are turned as a pair: the first decides.
      choices.forEach(choice => {
        if (choice.apart === undefined) return;
        const other = choices[choice.apart];
        const want: Flow = choice.side === "E" ? "W" : "E";
        if (other.side !== want && choices.indexOf(choice) < choice.apart) {
          other.side = want;
          changed = true;
        }
      });
      if (!changed && round) break;
    }
    // How long the wiring is, in ranks, a wire that runs back against the
    // flow or along one side counting as two more.
    let against = 0;
    wires.forEach((wire, w) => {
      const ba = pins[wire.a].box,
        bb = pins[wire.b].box;
      if (ba === bb) return;
      const sa = sideOf(wire.a),
        sb = sideOf(wire.b);
      const ahead =
        (sa === "E" && sb === "W" && ranks[ba] < ranks[bb]) || (sa === "W" && sb === "E" && ranks[ba] > ranks[bb]);
      against += weights[w] * (Math.abs(ranks[ba] - ranks[bb]) + (ahead ? 0 : 2));
    });
    return {flow: pins.map((_, p) => sideOf(p) ?? "E"), ranks, against};
  };
  // Where pins prefer a side (a cable read from end a, a harness entered
  // where it starts) the arrangement starts from those sides; but a start
  // can hold the sides in a corner, where a chain of free parts all turn
  // back together, so the sides are settled from no start as well, and the
  // one that runs less of the wiring back wins.
  const seeded = settle(true);
  if (!choices.some(choice => choice.prefer)) return seeded;
  const open = settle(false);
  return open.against < seeded.against - 1e-9 ? open : settle(true);
}

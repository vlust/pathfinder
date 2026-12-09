// The arranger alone: graphs in, drawings out, no page.
import test from 'node:test';
import assert from 'node:assert/strict';
import {Programme} from './src/arrange/simplex.ts';
import {greedyOrder, netWeights, rank} from './src/arrange/rank.ts';
import {decideSides} from './src/arrange/sides.ts';
import {arrange} from './src/arrange/index.ts';

// A part with pins that stand evenly down its sides, as the viewer's cards do.
function part(id, pins, {frame = null, width = 60} = {}) {
  return {
    id, frame,
    pins: pins.map(pin => (typeof pin === 'string' ? {id: pin} : pin)),
    shape(sides) {
      const at = {WEST: 0, EAST: 0, NORTH: 0, SOUTH: 0};
      const placed = new Map();
      for (const pin of pins) {
        const name = typeof pin === 'string' ? pin : pin.id;
        const side = sides.get(name);
        placed.set(name, {side, at: 12 + 20 * at[side]++});
      }
      return {width, height: 24 + 20 * Math.max(1, at.WEST, at.EAST), pins: placed};
    },
  };
}
const wire = (id, a, b, net = id) => ({id, a, b, net});
const overlaps = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
const orthogonal = points => points.slice(1).every((p, i) => p.x === points[i].x || p.y === points[i].y);
const centre = box => ({x: box.x + box.width / 2, y: box.y + box.height / 2});

test('network simplex keeps every gap and pulls near terms level', () => {
  const lp = new Programme();
  const [a, b, c] = [lp.variable(), lp.variable(), lp.variable()];
  lp.atLeast(a, b, 2, 1);
  lp.atLeast(a, c, 1, 1);
  lp.near(b, c, 0, 5);
  const x = lp.solve();
  assert.ok(x[b] - x[a] >= 2 && x[c] - x[a] >= 1);
  // c could stand at 1, but being level with b is worth more.
  assert.equal(x[c], x[b]);
  assert.equal(Math.min(...x), 0);
});

test('network simplex solves disconnected programmes', () => {
  const lp = new Programme();
  const v = Array.from({length: 4}, () => lp.variable());
  lp.atLeast(v[0], v[1], 3, 1);
  lp.atLeast(v[2], v[3], 1, 1);
  const x = lp.solve();
  assert.equal(x[v[1]] - x[v[0]], 3);
  assert.equal(x[v[3]] - x[v[2]], 1);
});

test('a cycle is broken at its lightest edge', () => {
  const order = greedyOrder(3, [
    {from: 0, to: 1, weight: 5},
    {from: 1, to: 2, weight: 5},
    {from: 2, to: 0, weight: 1},
  ]);
  assert.deepEqual(order, [0, 1, 2]);
});

test('a chain hint orders boxes and a stack shares a rank', () => {
  const ranks = rank({count: 4, forward: [], near: [], chains: [[0, 1], [1, 2]], stacks: [[2, 3]]});
  assert.ok(ranks[0] < ranks[1] && ranks[1] < ranks[2]);
  assert.equal(ranks[2], ranks[3]);
});

test('a net of many pins weighs as one wire', () => {
  const weights = netWeights([
    {a: 0, b: 1, net: 'gnd'},
    {a: 0, b: 2, net: 'gnd'},
    {a: 0, b: 3, net: 'gnd'},
    {a: 4, b: 5, net: 'sig'},
  ]);
  assert.deepEqual(weights, [1 / 3, 1 / 3, 1 / 3, 1]);
});

test('free pins turn to face what they meet', () => {
  // A source with a fixed east pin, then a part with two free pins, then a
  // sink with a fixed west pin: the free pins face west and east.
  const {flow, ranks} = decideSides({
    boxes: 3,
    pins: [
      {id: 'a.out', box: 0, fixed: 'E'},
      {id: 'b.1', box: 1},
      {id: 'b.2', box: 1},
      {id: 'c.in', box: 2, fixed: 'W'},
    ],
    apart: [],
    wires: [{a: 0, b: 1}, {a: 2, b: 3}],
    chains: [],
    stacks: [],
  });
  assert.deepEqual(flow, ['E', 'W', 'E', 'W']);
  assert.ok(ranks[0] < ranks[1] && ranks[1] < ranks[2]);
});

test('groups that face apart turn as a pair', () => {
  const {flow} = decideSides({
    boxes: 2,
    pins: [
      {id: 'j.face', box: 0, group: 'face'},
      {id: 'j.wire', box: 0, group: 'wires'},
      {id: 'p.in', box: 1, fixed: 'W'},
    ],
    apart: [{box: 0, a: 'face', b: 'wires'}],
    wires: [{a: 1, b: 2}],
    chains: [],
    stacks: [],
  });
  assert.notEqual(flow[0], flow[1]);
  assert.equal(flow[1], 'E');
});

test('a chain of parts flows right with straight wires', () => {
  const drawing = arrange({
    boxes: [
      part('A', [{id: 'A.o', side: 'EAST'}]),
      part('B', ['B.i', 'B.o']),
      part('C', [{id: 'C.i', side: 'WEST'}]),
    ],
    wires: [wire('w1', 'A.o', 'B.i'), wire('w2', 'B.o', 'C.i')],
  });
  const [a, b, c] = ['A', 'B', 'C'].map(id => drawing.boxes.get(id));
  assert.ok(a.x + a.width < b.x && b.x + b.width < c.x);
  assert.equal(drawing.sides.get('B.i'), 'WEST');
  assert.equal(drawing.sides.get('B.o'), 'EAST');
  for (const [id, routed] of drawing.wires) {
    assert.ok(orthogonal(routed.points), id);
    // Pins level across a chain: the wire is one straight run.
    assert.equal(routed.points.length, 2, id);
  }
  assert.ok(drawing.width >= c.x + c.width && drawing.height >= Math.max(a.height, b.height, c.height));
});

test('wires start and end on their pins, and boxes never overlap', () => {
  const boxes = [
    part('S', [{id: 'S.1', side: 'EAST'}, {id: 'S.2', side: 'EAST'}, {id: 'S.3', side: 'EAST'}]),
    part('X', ['X.1', 'X.2']),
    part('Y', ['Y.1', 'Y.2']),
    part('Z', ['Z.1', 'Z.2', 'Z.3']),
  ];
  const wires = [
    wire('a', 'S.1', 'X.1'), wire('b', 'S.2', 'Y.1'), wire('c', 'S.3', 'Z.1'),
    wire('d', 'X.2', 'Z.2'), wire('e', 'Y.2', 'Z.3'),
  ];
  const drawing = arrange({boxes, wires});
  const placed = [...drawing.boxes.values()];
  for (let i = 0; i < placed.length; i++) for (let j = i + 1; j < placed.length; j++) assert.ok(!overlaps(placed[i], placed[j]));
  const pinAt = id => {
    for (const box of drawing.boxes.values()) if (box.pins.has(id)) return box.pins.get(id);
  };
  for (const w of wires) {
    const {points} = drawing.wires.get(w.id);
    const ends = [pinAt(w.a), pinAt(w.b)];
    for (const end of [points[0], points.at(-1)])
      assert.ok(ends.some(pin => Math.abs(pin.x - end.x) < 0.5 && Math.abs(pin.y - end.y) < 0.5), `${w.id} ends on a pin`);
    assert.ok(orthogonal(points));
  }
});

test('a net shares its runs, and where it parts the junction is known', () => {
  const drawing = arrange({
    boxes: [
      part('P', [{id: 'P.o', side: 'EAST'}]),
      part('Q', [{id: 'Q.i', side: 'WEST'}]),
      part('R', [{id: 'R.i', side: 'WEST'}]),
      part('T', [{id: 'T.i', side: 'WEST'}]),
    ],
    wires: [wire('q', 'P.o', 'Q.i', 'n'), wire('r', 'P.o', 'R.i', 'n'), wire('t', 'P.o', 'T.i', 'n')],
  });
  // Three wires from one pin: one trunk, with a dot where each branch leaves.
  assert.ok(drawing.junctions.length >= 1);
  const xs = new Set([...drawing.wires.values()].flatMap(w => w.points.slice(1, -1).map(p => p.x)));
  assert.equal(xs.size, 1, 'one trunk');
});

test('a net parts across a rank where running as one line would cross wires', () => {
  // S feeds T1 at the top and T3 below, past the boxes in the middle rank
  // that feed T1 to T3. As one line through the middle rank, the net would
  // branch beside T and cross the wires into it; parted, each wire passes
  // the middle rank where its end is.
  const east = id => ({id, side: 'EAST'}), west = id => ({id, side: 'WEST'});
  const drawing = arrange({
    boxes: [
      part('S', [east('S.n')]),
      part('M1', [east('M1.o')]), part('M2', [east('M2.o')]), part('M3', [east('M3.o')]),
      part('T1', [west('T1.n'), west('T1.x')]), part('T2', [west('T2.x')]), part('T3', [west('T3.x'), west('T3.n')]),
    ],
    wires: [
      wire('a', 'S.n', 'T1.n', 'n'), wire('b', 'S.n', 'T3.n', 'n'),
      wire('1', 'M1.o', 'T1.x'), wire('2', 'M2.o', 'T2.x'), wire('3', 'M3.o', 'T3.x'),
    ],
    hints: {chains: [['S', 'M1'], ['S', 'M2'], ['S', 'M3']]},
  });
  const middle = drawing.boxes.get('M1').x;
  assert.ok(drawing.junctions.length === 1 && drawing.junctions[0].x < middle, 'the net branches before the middle rank');
  const runs = id => {
    const points = drawing.wires.get(id).points;
    return points.slice(1).map((p, i) => [points[i], p]);
  };
  const cross = ([a, b], [c, d]) =>
    a.y === b.y && c.x === d.x &&
    Math.min(a.x, b.x) < c.x && c.x < Math.max(a.x, b.x) && Math.min(c.y, d.y) < a.y && a.y < Math.max(c.y, d.y);
  for (const n of ['a', 'b'])
    for (const other of ['1', '2', '3'])
      for (const p of runs(n)) for (const q of runs(other)) assert.ok(!cross(p, q) && !cross(q, p), `${n} crosses ${other}`);
});

test('pins drawn on one point leave on one row', () => {
  // A chip's two ground pins on one point of its bottom edge are one place
  // to the wiring: they leave on one row, not on a row each.
  const box = (id, width, height, pins) => ({
    id, frame: null,
    pins: [...pins.keys()].map(pin => ({id: pin, side: pins.get(pin).side})),
    shape: () => ({width, height, pins}),
  });
  const drawing = arrange({
    boxes: [
      box('U', 60, 60, new Map([
        ['U.g1', {side: 'SOUTH', at: 30}], ['U.g2', {side: 'SOUTH', at: 30}], ['U.o', {side: 'EAST', at: 20}],
      ])),
      box('G', 40, 30, new Map([['G.i', {side: 'WEST', at: 15}]])),
      box('L', 40, 30, new Map([['L.i', {side: 'WEST', at: 15}]])),
    ],
    wires: [wire('g1', 'U.g1', 'G.i', 'gnd'), wire('g2', 'U.g2', 'G.i', 'gnd'), wire('o', 'U.o', 'L.i')],
  });
  const [g1, g2] = ['g1', 'g2'].map(id => drawing.wires.get(id).points);
  assert.deepEqual(g1, g2);
  const u = drawing.boxes.get('U');
  assert.ok(u.margin.bottom < 20, `one row below U, not ${u.margin.bottom}px`);
});

test('a frame holds its boxes, and wires cross its edge', () => {
  const drawing = arrange({
    frames: [{id: 'F', padding: {top: 30, right: 12, bottom: 12, left: 12}}],
    boxes: [
      part('in', [{id: 'in.o', side: 'EAST'}]),
      part('a', ['a.i', 'a.o'], {frame: 'F'}),
      part('b', ['b.i', 'b.o'], {frame: 'F'}),
      part('out', [{id: 'out.i', side: 'WEST'}]),
    ],
    wires: [wire('1', 'in.o', 'a.i'), wire('2', 'a.o', 'b.i'), wire('3', 'b.o', 'out.i')],
  });
  const frame = drawing.frames.get('F');
  for (const id of ['a', 'b']) {
    const box = drawing.boxes.get(id);
    assert.ok(box.x >= frame.x + 12 && box.y >= frame.y + 30, `${id} inside`);
    assert.ok(box.x + box.width <= frame.x + frame.width - 12 && box.y + box.height <= frame.y + frame.height - 12);
  }
  for (const id of ['in', 'out']) assert.ok(!overlaps(drawing.boxes.get(id), frame), `${id} outside`);
  assert.ok(drawing.boxes.get('in').x < frame.x && drawing.boxes.get('out').x > frame.x + frame.width);
});

test('hints are constraints: a chain is kept against the wires', () => {
  // The wire runs from B to A; the sheet asks for A before B.
  const drawing = arrange({
    boxes: [part('A', [{id: 'A.i', side: 'EAST'}]), part('B', [{id: 'B.o', side: 'WEST'}])],
    wires: [wire('w', 'B.o', 'A.i')],
    hints: {chains: [['A', 'B']]},
  });
  assert.ok(drawing.boxes.get('A').x < drawing.boxes.get('B').x);
});

test('a stack hint stands boxes in one rank, in its order', () => {
  const drawing = arrange({
    boxes: [
      part('src', [{id: 's.1', side: 'EAST'}, {id: 's.2', side: 'EAST'}]),
      part('top', [{id: 't.i', side: 'WEST'}]),
      part('bottom', [{id: 'b.i', side: 'WEST'}]),
    ],
    // Wired crosswise, the stack still keeps top over bottom.
    wires: [wire('1', 's.1', 'b.i'), wire('2', 's.2', 't.i')],
    hints: {stacks: [['top', 'bottom']]},
  });
  const top = drawing.boxes.get('top'), bottom = drawing.boxes.get('bottom');
  assert.equal(centre(top).x, centre(bottom).x);
  assert.ok(top.y < bottom.y);
});

test('a stack stands together: nothing the wires pull between its boxes stands there', () => {
  const drawing = arrange({
    boxes: [
      part('src', ['s.1', 's.2', 's.3'].map(id => ({id, side: 'EAST'}))),
      part('top', [{id: 't.i', side: 'WEST'}]),
      part('mid', [{id: 'm.i', side: 'WEST'}]),
      part('bottom', [{id: 'b.i', side: 'WEST'}]),
    ],
    // The middle wire pulls mid between top and bottom.
    wires: [wire('1', 's.1', 't.i'), wire('2', 's.2', 'm.i'), wire('3', 's.3', 'b.i')],
    hints: {stacks: [['top', 'bottom']]},
  });
  const [top, mid, bottom] = ['top', 'mid', 'bottom'].map(id => drawing.boxes.get(id));
  assert.equal(centre(top).x, centre(mid).x, 'all three stand in one rank');
  assert.ok(top.y < bottom.y);
  assert.ok(mid.y > bottom.y || mid.y < top.y, 'mid stands outside the stack');
});

test('a wire between two boxes of one stack leaves both on one side, to run along it', () => {
  // A bar and the two terminals it joins, stacked: its wires run in the
  // channel beside them, not around either.
  const {flow} = decideSides({
    boxes: 3,
    pins: [
      {id: 'bar.1', box: 0, group: 'bar'},
      {id: 'bar.2', box: 0, group: 'bar'},
      {id: 'x1.slot', box: 1, fixed: 'S'},
      {id: 'x2.slot', box: 2, fixed: 'S'},
    ],
    apart: [],
    wires: [{a: 0, b: 2, net: 'bar'}, {a: 1, b: 3, net: 'bar'}],
    chains: [],
    stacks: [[0, 1, 2]],
  });
  assert.equal(new Set(flow).size, 1, flow.join(' '));
});

test('a flow down puts each rank below the one before', () => {
  const drawing = arrange({
    direction: 'down',
    boxes: [part('A', [{id: 'A.o', side: 'SOUTH'}]), part('B', [{id: 'B.i', side: 'NORTH'}])],
    wires: [wire('w', 'A.o', 'B.i')],
  });
  const a = drawing.boxes.get('A'), b = drawing.boxes.get('B');
  assert.ok(a.y + a.height < b.y);
  assert.equal(drawing.wires.get('w').points.length, 2);
});

test('parts that meet nothing are packed in rows, not one long line', () => {
  const boxes = Array.from({length: 12}, (_, i) => part(`p${i}`, []));
  const drawing = arrange({boxes, wires: []});
  assert.ok(drawing.width / drawing.height < 4, `${drawing.width}x${drawing.height}`);
  const placed = [...drawing.boxes.values()];
  for (let i = 0; i < placed.length; i++) for (let j = i + 1; j < placed.length; j++) assert.ok(!overlaps(placed[i], placed[j]));
});

test('an arrangement stays put when a part is added', () => {
  const boxes = ['A', 'B', 'C', 'D'].map(id => part(id, [`${id}.i`, `${id}.o`]));
  const src = part('S', ['S.1', 'S.2', 'S.3', 'S.4'].map(id => ({id, side: 'EAST'})));
  const wires = ['A', 'B', 'C', 'D'].map((id, i) => wire(id, `S.${i + 1}`, `${id}.i`));
  const first = arrange({boxes: [src, ...boxes], wires});
  const added = part('E', ['E.i']);
  const second = arrange({
    boxes: [src, added, ...boxes],
    wires: [...wires, wire('e', 'A.o', 'E.i')],
    previous: first.memory,
  });
  const order = drawing => ['A', 'B', 'C', 'D'].sort((p, q) => drawing.boxes.get(p).y - drawing.boxes.get(q).y);
  assert.deepEqual(order(second), order(first));
});

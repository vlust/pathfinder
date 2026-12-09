/* The loom sheet: where the harness physically runs.
 *
 * A run of harness is neither a wire nor a net, so it is drawn as neither: an
 * envelope, hollow and heavy, is the bundle itself. A conductor appears inside
 * one only when it is being followed, in its own physical colour, through the
 * sections it actually runs through — the drawing exposes a wire rather than
 * filling the loom with every wire at once.
 *
 * A single component's face uses the same sheet with no sections. Every
 * dimension shown is the authored length of a section, and no length is ever
 * read back out of the drawing.
 */
import type {Context} from "./context.ts";
import type {Offered} from "./layout.ts";
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import * as PFInspector from "./inspector.ts";
const {svg, activate, short, localName, quantity, CHANGES, said} = PFUI;

const {drawPhysical} = PFInspector;

// A point or a direction on the sheet.
type Pt = [number, number];
// A node of the formboard where an instance is placed.
type Placement = PF.LoomPoint & {kind: "placement"; instance: string};
const isPlacement = (point: PF.LoomPoint): point is Placement => point.kind === "placement";
// A placed body: its point, the face it shows and whose it is, and the
// size it would like, the size it is drawn at, and the room it takes.
interface Body {
  point: Placement;
  facePath: string;
  representation: PF.ViewDef | undefined;
  natural: Pt;
  size: Pt;
  extent: Pt;
}
// What a part's side view is drawn as.
export type GlyphKind = "connector" | "ring" | "leads" | "splice" | "cable" | "sleeve" | "end" | "part";
// A side view: the box around its art, how far it reaches, whether it is
// centred on its point, and its art.
interface Glyph {
  box: [number, number, number, number];
  tip: number;
  centred?: boolean;
  draw(sides?: Sides): SVGElement[];
}
// How many ends enter a splice on each side.
interface Sides {
  a: number;
  b: number;
}
const MARGIN = 120,
  BAND = 8;
// How much sheet a placed body would like: room for its name, and for its
// face where the component has one. None of these is a dimension of a part,
// and nothing reads one back out of the drawing.
const BODY = {width: 124, face: 146, inner: 110, plain: 44, clear: 8, minWidth: 34, minHeight: 22, spread: 8};
const TITLE = 7.8,
  SUBTITLE = 6.1;

// The face a placement shows: its own, or the one component inside a wrapper
// that has one. A wrapper keeps that component's real port IDs, so selection
// and tracing reach the same ports they always did.
function faceOf(merged: PF.Index, instance: string): {facePath: string; representation: PF.ViewDef | undefined} {
  let facePath = instance;
  let representation = PF.views(merged, facePath).find((one): one is PF.ViewDef => !one.missing);
  if (!representation) {
    const faces = merged.design.instances
      .filter(one => one.path !== instance && PF.within(one.path, instance))
      .flatMap(one => {
        const face = PF.views(merged, one.path).find((view): view is PF.ViewDef => !view.missing);
        return face ? [{path: one.path, face}] : [];
      });
    if (faces.length === 1) {
      facePath = faces[0].path;
      representation = faces[0].face;
    }
  }
  return {facePath, representation};
}

// A placement says where a body stands, never how large it is, so the sheet
// has to answer that itself. Drawn at the size its name and face want, a
// body covers its neighbour wherever the arrangement is authored at rail
// pitch — and a drawing that hides what it places is worse than one that
// draws it small. So every body is measured against the room its neighbours
// leave it, and gives up the axis where relief is cheapest. Nothing moves:
// the coordinates are the authored arrangement, and that is what is drawn.
function fit(bodies: Body[], spread: number) {
  const room = bodies.map(body => ({body, sx: 1, sy: 1}));
  type Room = (typeof room)[number];
  const span = (a: Room, b: Room, axis: number) => (a.body.extent[axis] + b.body.extent[axis]) / 2;
  for (let i = 0; i < room.length; i++)
    for (let j = i + 1; j < room.length; j++) {
      const a = room[i],
        b = room[j];
      const apart = [0, 1].map(axis => Math.abs(a.body.point.at[axis] - b.body.point.at[axis]) * spread);
      // Clearing on either axis is enough; two bodies side by side on a rail
      // are not overlapping because they share a row.
      if (apart.some((distance, axis) => distance >= span(a, b, axis) + BODY.clear)) continue;
      const relief = apart.map((distance, axis) => Math.max(0, distance - BODY.clear) / span(a, b, axis));
      const axis = relief[0] >= relief[1] ? 0 : 1,
        key: "sx" | "sy" = axis ? "sy" : "sx";
      a[key] = Math.min(a[key], relief[axis]);
      b[key] = Math.min(b[key], relief[axis]);
    }
  return room;
}

// Bodies at the size this arrangement leaves them. Where the authored pitch
// is tighter than the smallest body a reader could still name, the whole
// coordinate space is spread until it fits — one factor for every placement,
// which moves none of them relative to any other.
function sized(merged: PF.Index, points: PF.LoomPoint[]) {
  const bodies = points.filter(isPlacement).map((point): Body => {
    const {facePath, representation} = faceOf(merged, point.instance);
    const natural: Pt = [
      BODY.width,
      representation ? (facePath === point.instance ? BODY.face : BODY.inner) : BODY.plain,
    ];
    const turn = ((point.rotation || 0) * Math.PI) / 180;
    const [across, along] = [Math.abs(Math.cos(turn)), Math.abs(Math.sin(turn))];
    return {
      point,
      facePath,
      representation,
      natural,
      size: natural,
      extent: [natural[0] * across + natural[1] * along, natural[0] * along + natural[1] * across],
    };
  });
  let spread = 1,
    room = fit(bodies, spread);
  const shortfall = Math.max(
    1,
    ...room.map(({body, sx, sy}) =>
      Math.max(BODY.minWidth / (body.natural[0] * sx), BODY.minHeight / (body.natural[1] * sy)),
    ),
  );
  // Two bodies authored at one point cannot be spread apart; they are drawn
  // at the smallest readable size and the layout says what it says.
  if (shortfall > 1) {
    spread = Math.min(shortfall, BODY.spread);
    room = fit(bodies, spread);
  }
  for (const {body, sx, sy} of room)
    body.size = [Math.max(BODY.minWidth, body.natural[0] * sx), Math.max(BODY.minHeight, body.natural[1] * sy)];
  return {bodies: new Map(bodies.map(body => [body.point, body])), spread};
}

// On a routed loom a part is drawn as it looks from the side, lying on the
// board where the bundle reaches it: what it is, and which way it faces,
// is all a formboard needs. Its face — the pinout seen from the front —
// belongs to the component's own drawing and the panel, not to the run.
//
// Each glyph is drawn facing +x: the bundle arrives from -x and the part
// points away from it. `box` bounds the art, and `tip` is how far it
// reaches, so the caption can sit just beyond it. The shape is chosen from
// the part's recorded kind, which says what it is; nothing about it is
// measured, and a part of no recognised kind is drawn as a plain body.
const GLYPHS: Record<GlyphKind, Glyph> = {
  connector: {
    box: [-6, -17, 26, 17],
    tip: 26,
    draw: () => [
      svg("path", {d: "M18,-17 H6 A11,11 0 0 0 -5,-6 V6 A11,11 0 0 0 6,17 H18 Z", class: "loom-shell"}),
      svg("rect", {x: 18, y: -13, width: 8, height: 26, rx: 1.5, class: "loom-boot"}),
    ],
  },
  ring: {
    box: [-3, -8, 31, 8],
    tip: 31,
    draw: () => [
      svg("rect", {x: -3, y: -5, width: 13, height: 10, rx: 2.5, class: "loom-shell"}),
      svg("rect", {x: 10, y: -2.5, width: 9, height: 5, class: "loom-boot"}),
      svg("circle", {cx: 24.5, cy: 0, r: 5, class: "loom-lug"}),
    ],
  },
  leads: {
    box: [-2, -11, 26, 11],
    tip: 26,
    draw: () =>
      [-8, 0, 8].flatMap(dy => [
        svg("path", {d: `M0,0 C8,0 9,${dy} 16,${dy}`, class: "loom-lead"}),
        svg("rect", {x: 16, y: dy - 2, width: 9, height: 4, rx: 1, class: "loom-boot"}),
      ]),
  },
  // A splice as it is: its cover, the barrel inside, and each end that
  // enters it on its side, side A from the left and side B from the
  // right, as many as there are.
  splice: {
    box: [-14, -12, 14, 12],
    tip: 14,
    centred: true,
    draw: (info = {a: 1, b: 1}) => {
      const leads = (count: number, from: number, to: number) =>
        Array.from({length: count}, (_, i) => {
          const dy = count === 1 ? 0 : -6 + (12 * i) / (count - 1);
          return svg("path", {
            d: `M${from},${dy} L${to},${dy * 0.3}`,
            class: "loom-lead",
            "data-side": from < 0 ? "A" : "B",
          });
        });
      return [
        svg("rect", {x: -12, y: -9, width: 24, height: 18, rx: 6, class: "loom-boot splice-cover"}),
        svg("rect", {x: -5, y: -3.5, width: 10, height: 7, rx: 1, class: "loom-lug splice-barrel"}),
        ...leads(info.a, -14, -5),
        ...leads(info.b, 14, 5),
      ];
    },
  },
  cable: {
    box: [-2, -8, 31, 8],
    tip: 31,
    draw: () => [
      svg("rect", {x: -2, y: -4.5, width: 28, height: 9, rx: 1, class: "loom-shell"}),
      svg("path", {d: "M25,-8 L31,8", class: "loom-break"}),
    ],
  },
  sleeve: {
    box: [-16, -10, 16, 10],
    tip: 16,
    centred: true,
    draw: () => [
      svg("rect", {x: -16, y: -9, width: 32, height: 18, rx: 4, class: "loom-boot"}),
      ...[-8, 0, 8].map(x => svg("path", {d: `M${x},-9 V9`, class: "loom-rib"})),
    ],
  },
  // A conductor's own end leaving the run, landed elsewhere: the lead and
  // its stripped tip, nothing a reader could take for a housing.
  end: {
    box: [-2, -4, 24, 4],
    tip: 24,
    draw: () => [svg("path", {d: "M0,0 H15", class: "loom-lead"}), svg("path", {d: "M15,0 H23", class: "loom-bare"})],
  },
  part: {
    box: [-14, -11, 14, 11],
    tip: 14,
    centred: true,
    draw: () => [svg("rect", {x: -14, y: -11, width: 28, height: 22, rx: 4, class: "loom-shell"})],
  },
};
// A part's side view, facing `dir`: the art, and the frame around it that
// carries selection and the click. The system's Layout draws its plugs
// with it, so a plug looks the same on the system as on its harness.
function glyphArt(
  kind: GlyphKind,
  dir: Pt,
  {
    shift = 0,
    sides,
    followed = false,
    frameClass = "",
  }: {
    shift?: number;
    sides?: Sides;
    followed?: boolean;
    frameClass?: string;
  } = {},
) {
  const glyph = GLYPHS[kind] || GLYPHS.part;
  const art = svg("g", {transform: `rotate(${(Math.atan2(dir[1], dir[0]) * 180) / Math.PI}) translate(${shift},0)`});
  const [x0, y0, x1, y1] = glyph.box,
    pad = 5;
  const frame = svg("rect", {
    x: x0 - pad,
    y: y0 - pad,
    width: x1 - x0 + 2 * pad,
    height: y1 - y0 + 2 * pad,
    rx: 5,
    class: `box route-placement glyph ${frameClass} ${followed ? "highlight" : ""}`,
  });
  const picture = svg("g", {class: `loom-glyph ${followed ? "highlight" : ""}`});
  picture.append(...glyph.draw(sides));
  art.append(frame, picture);
  return {art, frame, glyph};
}
// A polyline moved sideways by `offset`, its corners mitred, so a
// conductor keeps its place across the bundle round every bend.
function offsetLine(points: Pt[], offset: number): Pt[] {
  const unit = ([ax, ay]: Pt, [bx, by]: Pt): Pt => {
    const l = Math.hypot(bx - ax, by - ay) || 1;
    return [(bx - ax) / l, (by - ay) / l];
  };
  return points.map((point, i) => {
    const before = i > 0 ? unit(points[i - 1], point) : null,
      after = i < points.length - 1 ? unit(point, points[i + 1]) : null;
    const normals = [before, after].filter((one): one is Pt => !!one).map(([dx, dy]): Pt => [-dy, dx]);
    const [nx, ny] = normals.reduce(([a, b], [c, d]) => [a + c, b + d], [0, 0]);
    const length = Math.hypot(nx, ny) || 1,
      [mx, my] = [nx / length, ny / length];
    const cos = normals.length > 1 ? Math.max(0.3, mx * normals[0][0] + my * normals[0][1]) : 1;
    return [point[0] + (mx * offset) / cos, point[1] + (my * offset) / cos];
  });
}
// The followed conductors along a stretch of bundle, spread across its
// width. They keep their own colour: a route does not recolour a
// conductor, it only says where the conductor goes. The system's Layout
// draws its harnesses with it, `band` narrower for its narrower bundles.
function conductorsAlong(
  merged: PF.Index,
  points: Pt[],
  conductors: PF.IndexedConductor[],
  {band = BAND, round = 0} = {},
): SVGElement[] {
  const draw = (line: Pt[]) =>
    round
      ? PFUI.roundedPath(
          line.map(([x, y]) => ({x, y})),
          round,
        )
      : `M ${line.map(([x, y]) => `${x} ${y}`).join(" L ")}`;
  return conductors.flatMap((conductor, i) => {
    const colour = PF.wireColour(conductor.attributes?.colour);
    const path = draw(offsetLine(points, (i - (conductors.length - 1) / 2) * (band / Math.max(conductors.length, 1))));
    // Inside the envelope conductors lie side by side on its fill, so each
    // keeps a casing: a black conductor has to stay visible against its
    // neighbours, and the casing is what carries contrast there.
    const line = svg("path", {
      d: path,
      class: "route-conductor",
      style: `stroke:${colour.inks?.[0] || "var(--wire-unknown)"}`,
      "data-conductor": conductor.id,
    });
    line.appendChild(svg("title", {}, `${PF.connectionName(merged, conductor.id)} · ${colour.label}`));
    return [
      svg("path", {d: path, class: "route-conductor-casing"}),
      line,
      ...(colour.inks || []).slice(1).map((stripe, n) =>
        svg("path", {
          d: path,
          class: "route-conductor route-stripe",
          style: `stroke:${stripe}`,
          "stroke-dasharray": "6 12",
          "stroke-dashoffset": -n * 9,
        }),
      ),
    ];
  });
}
function glyphOf(merged: PF.Index, point: Placement, body: Body): GlyphKind {
  const placed = merged.instances.get(point.instance);
  if (merged.conductors.has(point.instance)) return "end";
  const kind = [PF.identity(placed).type, PF.aspects(placed).part?.kind].filter(Boolean).join(" ").toLowerCase();
  if (/splice/.test(kind)) return "splice";
  // A part with a mating face is a connector, whatever its kind's words
  // happen to contain ("pluggable" holds "lug").
  if (body.representation || /connector|plug|receptacle|header|housing/.test(kind)) return "connector";
  if (/\bring|\blug|eyelet|spade|fork|stud|earth|ground/.test(kind)) return "ring";
  if (/ferrule|lead/.test(kind)) return "leads";
  if (/sleeve|shrink|boot|grommet|conduit|clip|tie/.test(kind)) return "sleeve";
  if (/cable|cord/.test(kind)) return "cable";
  return "part";
}
// Which way a part faces: away from the run that reaches it. A part with no
// run takes its authored rotation, and one between two runs lies along them.
function facing(
  sections: PF.LoomSection[],
  point: PF.LoomPoint,
  at: (point: PF.LoomPoint) => Pt,
): {dir: Pt; inline: boolean} {
  const [x, y] = at(point);
  const toward = sections
    .filter(one => one.from && one.to && (one.from === point || one.to === point))
    .map((one): Pt => {
      const [ox, oy] = at(one.from === point ? one.to! : one.from!);
      const length = Math.hypot(x - ox, y - oy) || 1;
      return [(x - ox) / length, (y - oy) / length];
    });
  if (!toward.length) {
    const turn = ((point.rotation || 0) * Math.PI) / 180;
    return {dir: [Math.cos(turn), Math.sin(turn)], inline: false};
  }
  return {dir: toward[0], inline: toward.length > 1};
}
// A breakout is the moulded boot where the bundle divides: a sleeve along
// the run that goes straight through it, and a stub out along each leg that
// leaves. Where no two runs line up, every leg gets a stub off a square hub.
function boot(directions: Pt[]) {
  let trunk: [number, number] | null = null,
    best = -0.6;
  for (const [i, a] of directions.entries())
    for (const [j, b] of directions.slice(i + 1).entries()) {
      const dot = a[0] * b[0] + a[1] * b[1];
      if (dot < best) {
        best = dot;
        trunk = [i, i + 1 + j];
      }
    }
  const degrees = ([dx, dy]: Pt) => (Math.atan2(dy, dx) * 180) / Math.PI;
  const parts = [];
  if (trunk) {
    const [a, b] = trunk.map(i => directions[i]);
    parts.push({from: -17, to: 17, thick: 21, angle: degrees([a[0] - b[0], a[1] - b[1]])});
  } else parts.push({from: -10.5, to: 10.5, thick: 21, angle: directions.length ? degrees(directions[0]) : 0});
  directions.forEach((dir, i) => {
    if (!trunk?.includes(i)) parts.push({from: 0, to: 20, thick: 17, angle: degrees(dir)});
  });
  return parts;
}

// Where a breakout's name goes: beside the run that passes through it, on
// the side fewer legs leave from, and along it away from those legs, so
// the name lies on bare sheet rather than across a bundle.
function branchCaption(directions: Pt[], x: number, y: number) {
  const parts = boot(directions),
    trunk = parts[0];
  if (!directions.length) return {x, y: y + 30, "text-anchor": "middle"};
  const turn = (trunk.angle * Math.PI) / 180,
    u = [Math.cos(turn), Math.sin(turn)];
  let n: Pt = [-u[1], u[0]];
  if (n[1] < 0 || (n[1] === 0 && n[0] < 0)) n = [-n[0], -n[1]];
  const legs = directions.filter(d => Math.abs(d[0] * u[0] + d[1] * u[1]) < 0.95);
  const side = legs.filter(d => d[0] * n[0] + d[1] * n[1] > 0).length;
  if (side > legs.length - side) n = [-n[0], -n[1]];
  const pull = legs.reduce((sum, d) => sum + d[0] * u[0] + d[1] * u[1], 0);
  const along: Pt = Math.abs(pull) < 0.1 ? [0, 0] : [-Math.sign(pull) * u[0], -Math.sign(pull) * u[1]];
  const [px, py] = [x + n[0] * 22 + along[0] * 12, y + n[1] * 22 + along[1] * 12];
  const anchor = along[0] > 0.3 ? "start" : along[0] < -0.3 ? "end" : "middle";
  return {x: px, y: py + (n[1] > 0.3 ? 8 : n[1] < -0.3 ? 0 : 4), "text-anchor": anchor};
}

// Called by the Layout dispatch with the capability it already resolved, so
// the sheet never has to decide whether it is the right drawing for a scope.
function render(ctx: Context, ticket: number, capability: Offered<"loom" | "component">) {
  const canvas = PFUI.$("canvas"),
    merged = capability.idx,
    scope = ctx.scope;
  const provider = capability.provider;
  const loom: Pick<PF.Loom, "points" | "bounds" | "sections" | "routed" | "unrouted"> = capability.loom || {
    points: [{id: scope, kind: "placement", instance: scope, at: [0, 0], label: null, labels: []}],
    bounds: {minX: 0, maxX: 0, minY: 0, maxY: 0},
    sections: [],
    routed: [],
    unrouted: [],
  };
  const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
  const sameSnapshot = traced === merged;
  // The domains drawn, asked of anything a domain is read off.
  const shown: ReadonlySet<string | undefined> = ctx.domains;
  const focusedPort = canvas.contains(document.activeElement)
    ? document.activeElement!.getAttribute("data-port-id")
    : null;
  canvas.replaceChildren();
  canvas.setAttribute("aria-label", `${capability.label} of ${scope}`);
  const {bounds} = loom;
  // A routed loom draws its parts as small side views, so the authored
  // arrangement is drawn as it is. Cards with faces need the room `sized` finds.
  const routed = provider === "loom";
  const {bodies, spread: roomy} = sized(merged, loom.points);
  const spread = routed ? 1 : roomy;
  // A side view is captioned beside the part rather than inside it, so a
  // routed loom keeps more sheet around its outermost parts.
  const margin = routed ? MARGIN + 60 : MARGIN;
  const width = (bounds.maxX - bounds.minX) * spread + 2 * margin;
  const height = (bounds.maxY - bounds.minY) * spread + 2 * margin;
  const at = (point: PF.LoomPoint): Pt => [
    (point.at[0] - bounds.minX) * spread + margin,
    (point.at[1] - bounds.minY) * spread + margin,
  ];
  ctx.setLayout({width: Math.max(width, 400), height: Math.max(height, 250)});

  // Sections first, so the hardware they run between sits on top of them.
  const captions: SVGGElement[] = [];
  for (const section of loom.sections) {
    if (!section.from || !section.to) continue;
    const [x1, y1] = at(section.from),
      [x2, y2] = at(section.to);
    const d = `M ${x1} ${y1} L ${x2} ${y2}`;
    const length = Math.hypot(x2 - x1, y2 - y1) || 1;
    const normal: Pt = [-(y2 - y1) / length, (x2 - x1) / length];
    const chosen = ctx.selected.kind === "section" && ctx.selected.id === section.id;
    // A disabled domain quietens its overlay; the bundle it runs inside is
    // physical and stays exactly where it is drawn.
    const carried = section.conductors.filter(one => sameSnapshot && ctx.highlight.connections.has(one.id));
    const followed = carried.filter(one => {
      const net = PF.netOf(merged, one);
      return shown.has(net === undefined ? undefined : merged.nets.get(net)?.domain);
    });
    const group = svg("g", {
      "data-section": section.id,
      "data-carries": (section.carries || []).join(" "),
      class: followed.length || chosen ? "on-trace" : "",
    });
    group.append(
      svg("path", {d, class: `route-casing ${chosen ? "selected" : ""} ${followed.length ? "carrying" : ""}`}),
      svg("path", {d, class: "route-fill"}),
    );
    group.append(
      ...conductorsAlong(
        merged,
        [
          [x1, y1],
          [x2, y2],
        ],
        followed,
      ),
    );
    // The clickable area is the band itself rather than its centre line: a
    // run of harness has width on the sheet, and a line has none to aim at.
    const [nx, ny] = [normal[0] * 14, normal[1] * 14];
    const band = `M ${x1 + nx} ${y1 + ny} L ${x2 + nx} ${y2 + ny} L ${x2 - nx} ${y2 - ny} L ${x1 - nx} ${y1 - ny} Z`;
    // A section carries cables and loose conductors; each is counted by its word.
    const members = section.carries || [],
      loose = members.filter(path => merged.conductors.has(path)).length;
    const hit = svg("path", {
      d: band,
      class: "route-hit",
      "aria-label": `Route ${section.id} · ${members.length - loose} cables · ${loose} ${PF.words("electrical").built}s · ${section.length ? quantity(section.length) : "length not authored"}`,
    });
    activate(hit, () => ctx.selectSection(scope, section.id));
    group.appendChild(hit);
    // The length is what a formboard is read for, so it leads, set along
    // the run and turned to stay upright; the run's name follows it, quieter.
    const angle = (Math.atan2(y2 - y1, x2 - x1) * 180) / Math.PI;
    const upright = angle >= 90 ? angle - 180 : angle < -90 ? angle + 180 : angle;
    const lift = (upright * Math.PI) / 180;
    const [lx, ly] = [(x1 + x2) / 2 + Math.sin(lift) * 15, (y1 + y2) / 2 - Math.cos(lift) * 15];
    const caption = svg("text", {
      x: lx,
      y: ly + 4,
      "text-anchor": "middle",
      class: "route-label",
      transform: `rotate(${upright} ${lx} ${ly})`,
    });
    const measure = section.length ? quantity(section.length) : "length not authored";
    // A pigtail's run is named by the leads it carries, not the sections
    // it stands for.
    const pigtail = section.id.includes("+");
    const name = pigtail
      ? `${section.carries.length} leads`
      : short([section.id, section.label].filter(Boolean).join(" · "), 34);
    caption.appendChild(svg("tspan", {class: section.length ? "route-length" : "route-length unset"}, measure));
    // A short run keeps its length and gives up its name, rather than
    // letting the caption reach under the boot or part at either end.
    if (measure.length * 6.6 + 7 + name.length * 6 <= length - 44)
      caption.appendChild(svg("tspan", {class: "route-name", dx: 7}, name));
    caption.addEventListener("click", () => ctx.selectSection(scope, section.id));
    // Captions are laid over everything else, so a boot or a part at the
    // end of a short run never covers the length it is read for.
    const captionGroup = svg("g", {
      "data-section-caption": section.id,
      class: followed.length || chosen ? "on-trace" : "",
    });
    captionGroup.appendChild(caption);
    captions.push(captionGroup);
    group.appendChild(
      svg(
        "title",
        {},
        said(
          `${section.id} · Harness bundle`,
          (section.carries || [])
            .map(id => (merged.conductors.has(id) ? PF.connectionName(merged, id) : localName(id)))
            .join(", ") || "carries nothing",
        ),
      ),
    );
    canvas.appendChild(group);
  }

  for (const point of loom.points) {
    const [x, y] = at(point);
    // Where open leads end, as one: the bundle frays into free ends, with
    // how many and that they are open. Choosing it chooses the run, whose
    // panel lists every lead.
    if (point.kind === "pigtail") {
      const run = loom.sections.find(one => one.to === point || one.from === point);
      const from = run && (run.from === point ? run.to : run.from);
      const [fx, fy] = from ? at(from) : [x - 1, y];
      const length = Math.hypot(x - fx, y - fy) || 1;
      const dir: Pt = [(x - fx) / length, (y - fy) / length];
      const angle = (Math.atan2(dir[1], dir[0]) * 180) / Math.PI;
      const chosen = !!run && ctx.selected.kind === "section" && ctx.selected.id === run.id;
      const group = svg("g", {"data-pigtail": point.id, class: `loom-pigtail ${chosen ? "selected" : ""}`});
      const fray = svg("g", {transform: `translate(${x},${y}) rotate(${angle})`});
      // Seven free ends spread from the bundle's end, the middle one longest.
      for (let k = -3; k <= 3; k++) {
        const spread = (k * 9 * Math.PI) / 180,
          reach = 30 - Math.abs(k) * 3;
        fray.appendChild(
          svg("path", {
            d: `M 0 ${k * 1.6} L ${reach * Math.cos(spread)} ${k * 1.6 + reach * Math.sin(spread)}`,
            class: "loom-pigtail-lead",
          }),
        );
      }
      fray.appendChild(svg("rect", {x: -6, y: -14, width: 44, height: 28, class: "loom-pigtail-hit"}));
      group.appendChild(fray);
      // The caption beyond the free ends, along the bundle's way.
      const [tx, ty] = [x + dir[0] * 44, y + dir[1] * 44];
      const anchor = dir[0] > 0.3 ? "start" : dir[0] < -0.3 ? "end" : "middle";
      // What the leads are made of, where they are all one type.
      const types = new Set((point.leads || []).map(id => merged.connections.get(id)?.type || ""));
      const [only] = types;
      const type = types.size === 1 && only ? only.slice(only.lastIndexOf(".") + 1) : "";
      group.append(
        svg(
          "text",
          {x: tx, y: ty + (dir[1] > 0.3 ? 12 : 0), "text-anchor": anchor, class: "route-point-label"},
          point.label || "",
        ),
        svg(
          "text",
          {
            x: tx,
            y: ty + (dir[1] > 0.3 ? 26 : 14),
            "text-anchor": anchor,
            class: "route-point-label loom-pigtail-detail",
          },
          [run?.length ? `${quantity(run.length)} each` : "", type].filter(Boolean).join(" · "),
        ),
        svg("title", {}, `${point.label}\n${(point.leads || []).map(id => PF.connectionName(merged, id)).join(", ")}`),
      );
      group.setAttribute("aria-label", `Pigtail · ${point.label}`);
      if (run) activate(group, () => ctx.selectSection(scope, run.id));
      canvas.appendChild(group);
      continue;
    }
    if (!isPlacement(point)) {
      const chosen = false;
      const group = svg("g", {"data-branch": point.id});
      const directions = loom.sections
        .filter(one => one.from && one.to && (one.from === point || one.to === point))
        .map((one): Pt => {
          const [ox, oy] = at(one.from === point ? one.to! : one.from!),
            length = Math.hypot(ox - x, oy - y) || 1;
          return [(ox - x) / length, (oy - y) / length];
        });
      // The boot is a place in the harness, not a joint: the bundle divides
      // here and the conductors run on through it untouched.
      const shape = svg("g", {class: `route-branch ${chosen ? "selected" : ""}`});
      const parts = boot(directions);
      for (const layer of ["loom-boot-casing", "loom-boot"])
        for (const part of parts)
          shape.appendChild(
            svg("rect", {
              x: part.from,
              y: -part.thick / 2,
              width: part.to - part.from,
              height: part.thick,
              rx: 3,
              class: layer,
              transform: `translate(${x},${y}) rotate(${part.angle})`,
            }),
          );
      shape.appendChild(
        svg(
          "title",
          {},
          `${point.label || point.id}\nThe bundle divides here; the ${PF.words("electrical").built}s do not.`,
        ),
      );
      shape.setAttribute("aria-label", `Breakout ${point.label || point.id}`);
      group.append(
        shape,
        svg(
          "text",
          {...branchCaption(directions, x, y), class: "route-point-label"},
          short(point.label || point.id, 24),
        ),
      );
      canvas.appendChild(group);
      continue;
    }
    const placed = merged.instances.get(point.instance);
    // A conductor's own end placed on the board is that connection.
    const end = merged.connections.has(point.instance);
    // A conductor's own end is named as it is marked: its designator, and
    // the type it is made of, never the id the build keeps it under.
    const record = merged.connections.get(point.instance);
    const identity = placed
      ? PF.identity(placed)
      : end
        ? {type: record?.type ? record.type.slice(record.type.lastIndexOf(".") + 1) : PF.connectionKind(record, merged)}
        : {type: "Missing"};
    const named = end ? PF.connectionName(merged, point.instance) : localName(point.instance);
    const pickPoint = (id: string) => (end ? ctx.pick("connections", point.instance) : ctx.pick("instances", id));
    const followed = [...ctx.highlight.ports].filter(id => {
      const port = (ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current)?.ports.get(id);
      return sameSnapshot && port && shown.has(port.domain) && PF.within(port.instance, point.instance);
    }).length;
    const selected = ctx.selected.kind === (end ? "connections" : "instances") && ctx.selected.id === point.instance;
    const body = bodies.get(point)!;
    const {facePath, representation} = body;
    const [w, h] = body.size;
    if (routed) {
      const kind = glyphOf(merged, point, body),
        glyph = GLYPHS[kind];
      // A wrapper says only that it is a module; the part it wraps says
      // what is actually on the end of the run.
      const kindOf =
        body.facePath !== point.instance && placed?.kind === "module"
          ? PF.identity(merged.instances.get(body.facePath)).type
          : identity.type;
      // Choosing the part chooses what the side view shows: the component
      // whose face it is, so the panel opens on that face and its pins.
      const subject = body.representation ? body.facePath : point.instance;
      const chosen = selected || (ctx.selected.kind === "instances" && ctx.selected.id === subject);
      const {dir, inline} = facing(loom.sections, point, at);
      const centred = glyph.centred || inline;
      const shift = centred && !glyph.centred ? -(glyph.box[0] + glyph.box[2]) / 2 : 0;
      // A module at the end of a run (a cable's flying-lead end) is
      // entered by a double click.
      const group = svg("g", {
        "data-placed": point.instance,
        "data-glyph": kind,
        ...(placed?.kind === "module" ? {"data-open": point.instance} : {}),
        transform: `translate(${x},${y})`,
        class: followed || chosen ? "on-trace" : "",
      });
      // A splice says how many ends enter each side: its ports' markings,
      // A on one side, B on the other; a splice that marks no side takes
      // them all on side A.
      const sides =
        kind === "splice"
          ? (() => {
              const ports = merged.design.ports.filter(one => one.instance === point.instance).map(one => one.name);
              const b = ports.filter(name => /^B/.test(name)).length;
              return {a: ports.length - b, b};
            })()
          : undefined;
      const {art, frame} = glyphArt(kind, dir, {
        shift,
        sides,
        followed: !!followed,
        frameClass: `${ctx.mark("instances", point.instance)} ${chosen ? "selected" : ""}`,
      });
      const [x0, , x1] = glyph.box;
      activate(frame, () => pickPoint(subject));
      frame.setAttribute("aria-label", `${end ? named : subject} · ${kindOf}`);
      // The caption stands just past the part, on the side it points to.
      const reach = (centred ? Math.max(Math.abs(x0), Math.abs(x1)) : glyph.tip + shift) + 9;
      const [cx, cy] = [dir[0] * reach, dir[1] * reach];
      const across = Math.abs(dir[0]) >= 0.45;
      const anchor = across ? (dir[0] > 0 ? "start" : "end") : "middle";
      const lines = across ? [cy - 1, cy + 13] : dir[1] > 0 ? [cy + 11, cy + 25] : [cy - 17, cy - 3];
      const name = svg("text", {x: cx, y: lines[0], "text-anchor": anchor, class: "route-part-name"}, short(named, 22));
      name.addEventListener("click", () => pickPoint(subject));
      // The labels fitted here, by count; their texts are the title's and
      // the label list's.
      const marked = point.labels?.length
        ? svg(
            "text",
            {
              x: cx,
              y: lines[1] + 13,
              "text-anchor": anchor,
              class: "route-part-labels",
              "data-labels": String(point.labels.length),
            },
            `${point.labels.length} label${point.labels.length === 1 ? "" : "s"}`,
          )
        : null;
      if (marked) marked.appendChild(svg("title", {}, point.labels.join("\n")));
      group.append(
        art,
        name,
        ...(marked ? [marked] : []),
        svg(
          "text",
          {x: cx, y: lines[1], "text-anchor": anchor, class: "route-part-type"},
          short(point.label || kindOf, 30),
        ),
        svg(
          "title",
          {},
          said(end ? named : point.instance, identity.type, CHANGES[ctx.mark("instances", point.instance)]),
        ),
      );
      canvas.appendChild(group);
      continue;
    }
    // A card, its face included, selects the part; a module's card enters
    // it on a double click.
    const group = svg("g", {
      "data-placed": point.instance,
      ...(placed?.kind === "module" ? {"data-open": point.instance} : {}),
      transform: `translate(${x},${y}) rotate(${point.rotation || 0})`,
      class: followed || selected ? "on-trace" : "",
    });
    const rect = svg("rect", {
      x: -w / 2,
      y: -h / 2,
      width: w,
      height: h,
      rx: 0,
      class: `box route-placement ${ctx.mark("instances", point.instance)} ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`,
    });
    activate(rect, () => pickPoint(point.instance));
    rect.setAttribute("aria-label", `${end ? named : point.instance} · ${identity.type}`);
    // A body squeezed by its neighbours gives up what it can spare, in the
    // order a reader can spare it: the face goes before the type, and the
    // type before the name. Whatever is kept is cut to the width it has, so
    // the lettering stays inside the body it names.
    const fits = (text: string, room: number, advance: number) => short(text, Math.max(3, Math.floor(room / advance)));
    group.append(
      rect,
      svg("text", {x: 0, y: -h / 2 + 16, "text-anchor": "middle", class: "node-title"}, fits(named, w - 16, TITLE)),
    );
    if (h >= BODY.plain - 4)
      group.appendChild(
        svg(
          "text",
          {x: 0, y: -h / 2 + 31, "text-anchor": "middle", class: "node-subtitle"},
          fits(point.label || identity.type, w - 14, SUBTITLE),
        ),
      );
    group.appendChild(
      svg(
        "title",
        {},
        said(
          end ? named : point.instance,
          identity.type,
          point.rotation ? `Rotated ${point.rotation}°` : "",
          CHANGES[ctx.mark("instances", point.instance)],
        ),
      ),
    );
    if (representation && h >= 86 && w >= 56) {
      const face = svg("svg", {
        x: -w / 2 + 12,
        y: -h / 2 + 42,
        width: w - 24,
        height: h - 52,
        viewBox: `0 0 ${representation.width} ${representation.height}`,
        "aria-label": `${representation.label} of ${facePath}`,
        "data-representation": representation.id,
      });
      drawPhysical(ctx, face, representation, facePath, {idx: merged, filterDomains: true});
      face.addEventListener("click", () => ctx.pick("instances", point.instance));
      face.appendChild(svg("title", {}, representation.source || "Authored component representation"));
      group.appendChild(face);
    }
    canvas.appendChild(group);
  }

  canvas.append(...captions);

  ctx.finish(ticket, {
    view: "layout",
    provider,
    availability: capability.availability,
    sections: String(loom.sections.length),
  });
  if (focusedPort)
    canvas
      .querySelector<SVGElement>(`.pin-region[data-port-id="${CSS.escape(focusedPort)}"]`)
      ?.focus({preventScroll: true});
}

export {render, glyphArt, conductorsAlong, GLYPHS};

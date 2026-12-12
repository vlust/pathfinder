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
import {positions} from "./loom-positions.ts";
import type {PhysicalContext} from "./context.ts";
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
// A side view, its bounds, and how far it reaches on a system drawing.
interface Glyph {
  box: [number, number, number, number];
  tip: number;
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
// A wire placed at its own end may already have a termination on the
// parent assembly. Show the hardware on that end only.
function externalRings(idx: PF.Index, scope: string) {
  const rings = new Map<string, string>();
  for (const finish of idx.design.derived.terminations || []) {
    if (finish.form !== "lug" || !finish.at) continue;
    const port = idx.ports.get(finish.at);
    if (!port || PF.within(port.instance, scope)) continue;
    for (const part of finish.parts || []) {
      if (!part || typeof part !== "object" || Array.isArray(part) || part.shape !== "ring") continue;
      const label = [part.stud, "ring", "·", localName(port.instance)].filter(Boolean).join(" ");
      for (const end of finish.ends) rings.set(end.slice(0, end.lastIndexOf("#")), label);
    }
  }
  return rings;
}

// Called by the Layout dispatch with the capability it already resolved, so
// the sheet never has to decide whether it is the right drawing for a scope.
function render(ctx: PhysicalContext, ticket: number, capability: Offered<"loom" | "component">) {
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
  const harness = merged.harnesses.get(scope);
  const rings = harness ? externalRings(merged, scope) : undefined;
  const arrangement =
    provider === "loom" && harness && loom.points.length && ctx.redraw
      ? positions({redraw: ctx.redraw}, merged, harness, loom.points)
      : null;
  const bounds = arrangement?.bounds ?? loom.bounds;
  // A routed loom draws its parts as small side views, so the authored
  // arrangement is drawn as it is. Cards with faces need the room `sized` finds.
  const routed = provider === "loom";
  const {bodies, spread: roomy} = sized(merged, loom.points);
  const spread = routed ? 1 : roomy;
  const margin = routed ? 94 : MARGIN;
  const width = (bounds.maxX - bounds.minX) * spread + 2 * margin;
  const height = (bounds.maxY - bounds.minY) * spread + 2 * margin;
  const at = (point: PF.LoomPoint): Pt => {
    const [x, y] = arrangement?.location(point) ?? point.at;
    return [(x - bounds.minX) * spread + margin, (y - bounds.minY) * spread + margin];
  };
  ctx.setLayout({width: Math.max(width, 400), height: Math.max(height, 250)});

  // Sections first, so the hardware they run between sits on top of them.
  const captions: SVGGElement[] = [];
  // Keep the text upright and on bare paper, even if a pinned node
  // changes the direction of a leg. Test the separating axes of each
  // label and run, including the normal to the run.
  const occupied = loom.points.map(point => {
    const [x, y] = at(point);
    const r = point.kind === "branch" ? 9 : 19;
    return {x, y, w: r, h: r};
  });
  const lines = loom.sections.flatMap(s => (s.from && s.to ? [[at(s.from), at(s.to)]] : []));
  function place(options: Pt[], w: number, h: number): Pt {
    const free = ([x, y]: Pt) =>
      x > w &&
      x < width - w &&
      y > h &&
      y < height - h &&
      !occupied.some(b => Math.abs(x - b.x) < b.w + w + 3 && Math.abs(y - b.y) < b.h + h + 3);
    const clear = ([x, y]: Pt) =>
      !lines.some(([[ax, ay], [bx, by]]) => {
        const dx = bx - ax,
          dy = by - ay;
        return (
          Math.abs(x - (ax + bx) / 2) <= w + Math.abs(dx) / 2 + 7 &&
          Math.abs(y - (ay + by) / 2) <= h + Math.abs(dy) / 2 + 7 &&
          Math.abs((x - ax) * dy - (y - ay) * dx) <= Math.abs(dx) * h + Math.abs(dy) * w + 7 * Math.hypot(dx, dy)
        );
      });
    const [x, y] = options.find(p => free(p) && clear(p)) || options.find(free) || options[0];
    occupied.push({x, y, w, h});
    return [x, y];
  }
  const adjacent = new Map<PF.LoomPoint, Pt[]>();
  for (const {from, to} of loom.sections) {
    if (!from || !to) continue;
    for (const [a, b] of [
      [from, to],
      [to, from],
    ]) {
      const [x, y] = at(a),
        [u, v] = at(b);
      if (!adjacent.has(a)) adjacent.set(a, []);
      adjacent.get(a)!.push([x - u, y - v]);
    }
  }
  function beside(point: PF.LoomPoint, w: number, h: number): Pt {
    const [x, y] = at(point);
    const [dx, dy] = adjacent.get(point)?.[0] || [1, 0];
    const pad = point.kind === "branch" ? 14 : 23;
    const sx = dx < 0 ? -1 : 1,
      sy = dy > 0 ? 1 : -1;
    const horiz: Pt[] = [
      [sx * (w + pad), 0],
      [-sx * (w + pad), 0],
    ];
    const vert: Pt[] = [
      [0, sy * (h + pad)],
      [0, -sy * (h + pad)],
    ];
    const options = Math.abs(dx) > Math.abs(dy) ? [...horiz, ...vert] : [...vert, ...horiz];
    for (const a of [-1, 1]) for (const b of [-1, 1]) options.push([a * (w + pad * 0.8), b * (h + pad * 0.8)]);
    if (point.kind === "branch") {
      for (const extent of [18, 30, 44])
        for (const u of [1, -1]) for (const v of [-1, 1]) options.push([u * (w + extent), v * (h + 11)]);
    }
    const [tx, ty] = place(
      options.map(([u, v]) => [x + u, y + v]),
      w,
      h,
    );
    return [tx - x, ty - y];
  }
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
    const covered = !!harness?.covers?.[section.id.split("+")[0]];
    const thickness = Math.min(13, 4 + Math.sqrt(section.carries.length) * 2);
    const group = svg("g", {
      style: `--bundle:${thickness}px`,
      "data-covered": String(covered),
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
    const measure = section.length ? quantity(section.length) : "Unmeasured";
    const only = section.conductors.length === 1 ? section.conductors[0] : null;
    const screen = only?.cable && Array.isArray(only.attributes?.encloses) ? localName(only.cable) : null;
    const name = section.id.includes("+")
      ? `${section.carries.length} leads`
      : [short(section.id, 12), screen && `${short(screen, 10)} screen`].filter(Boolean).join(" · ");
    const across = Math.abs(x2 - x1) > Math.abs(y2 - y1);
    const w = across ? (name.length * 7 + measure.length * 7 + 10) / 2 : Math.max(name.length, measure.length) * 3.65;
    const h = across ? 9 : 16;
    const options: Pt[] = [];
    const gap = 11 + Math.abs(normal[0]) * w + Math.abs(normal[1]) * h;
    const side = across ? (normal[1] > 0 ? -1 : 1) : normal[0] > 0 ? 1 : -1;
    for (const t of [0.5, 0.63, 0.37, 0.73, 0.27])
      for (const sign of [side, -side]) {
        const offset = sign * gap;
        options.push([x1 + (x2 - x1) * t + normal[0] * offset, y1 + (y2 - y1) * t + normal[1] * offset]);
      }
    const [lx, ly] = place(options, w, h);
    const captionGroup = svg("g", {
      "data-section-caption": section.id,
      transform: `translate(${lx},${ly})`,
      class: `route-caption ${followed.length || chosen ? "on-trace" : ""} ${chosen ? "selected" : ""}`,
    });
    const text = svg("text", {"text-anchor": "middle", class: "route-label"});
    text.append(
      svg("tspan", {x: 0, y: across ? 4 : -2, class: section.length ? "route-length" : "route-length unset"}, measure),
      svg("tspan", {class: "route-name", ...(across ? {dx: 8} : {x: 0, y: 12})}, name),
    );
    captionGroup.append(svg("rect", {x: -w, y: -h, width: 2 * w, height: 2 * h, fill: "transparent"}), text);
    if (section.label) captionGroup.append(svg("title", {}, section.label));
    captionGroup.addEventListener("click", () => ctx.selectSection(scope, section.id));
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
      arrangement?.bind(group, point, [x, y], adjacent.get(point) || []);
      canvas.appendChild(group);
      continue;
    }
    if (!isPlacement(point)) {
      const label = short(point.label || point.id, 15);
      const [tx, ty] = beside(point, label.length * 4, 8);
      const group = svg("g", {"data-branch": point.id, transform: `translate(${x},${y})`});
      group.append(
        svg("circle", {r: 7, class: "route-branch"}),
        svg("text", {x: tx, y: ty + 4, "text-anchor": "middle", class: "branch-name"}, label),
        svg("title", {}, `Breakout ${point.label || point.id} · ${adjacent.get(point)?.length} sections`),
      );
      arrangement?.bind(group, point, [x, y], adjacent.get(point) || []);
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
    const selected = end
      ? ctx.selected.kind === "connections" && ctx.selected.id === point.instance
      : ctx.selects(point.instance);
    const body = bodies.get(point)!;
    const {facePath, representation} = body;
    const [w, h] = body.size;
    if (routed) {
      const ring = end && rings?.get(point.instance);
      const kind = ring ? "ring" : glyphOf(merged, point, body),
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
      const chosen = selected || ctx.selects(subject);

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
      const neighbours = adjacent.get(point) || [];
      const [dx, dy] = neighbours[0] || [1, 0];
      const angle = (Math.atan2(dy, dx) * 180) / Math.PI;
      const frame = svg("rect", {
        x: -21,
        y: -21,
        width: 42,
        height: 42,
        class: `box route-placement loom-target ${ctx.mark("instances", point.instance)} ${chosen ? "selected" : ""} ${followed ? "highlight" : ""}`,
        "aria-label": [end ? named : subject, kindOf, ring].filter(Boolean).join(" · "),
      });
      activate(frame, () => pickPoint(subject));
      const art = svg("g", {
        class: `loom-glyph ${followed ? "highlight" : ""}`,
        transform: `rotate(${angle}) scale(.9) translate(${-(glyph.box[0] + glyph.box[2]) / 2},0)`,
      });
      art.append(...glyph.draw(sides));
      const title = short(named, 16);
      const detail = short(point.label || ring || (/^(connector|splice)$/i.test(kindOf) ? "" : kindOf), 20);
      const [tx, ty] = beside(point, Math.max(title.length * 4.8, detail.length * 3.4), detail ? 19 : 9);
      const name = svg(
        "text",
        {x: tx, y: ty + (detail ? -4 : 5), "text-anchor": "middle", class: "route-part-name"},
        title,
      );
      name.addEventListener("click", () => pickPoint(subject));
      group.append(frame, art, name);
      if (detail)
        group.append(svg("text", {x: tx, y: ty + 15, "text-anchor": "middle", class: "route-part-type"}, detail));
      const tip = svg(
        "title",
        {},
        said(
          end ? named : point.instance,
          identity.type,
          ring,
          CHANGES[ctx.mark("instances", point.instance)],
          ...point.labels,
        ),
      );
      if (point.labels.length) tip.dataset.labels = String(point.labels.length);
      group.append(tip);
      arrangement?.bind(group, point, [x, y], adjacent.get(point) || []);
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
        style: `--face-scale:${Math.min((w - 24) / representation.width, (h - 52) / representation.height)}`,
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

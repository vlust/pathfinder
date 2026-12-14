/* The panel sheet: a cabinet's mounting plate as it is built, to scale.
 *
 * A measured layout is a drawing in millimetres. The plate, its rails and its
 * ducts are drawn at the size they are cut to, and every part at the size its
 * datasheet states, where the layout and the parts before it on its rail put
 * it. Nothing here is arranged for legibility: a 5.2 mm terminal block is
 * drawn 5.2 mm wide, and zooming in is how its name is read.
 *
 * A rack is drawn on the same sheet (`PF.rackSheet`): its front and rear
 * elevations, the posts numbered by unit, each unit's outline across its
 * ears, each plate at its unit with its rails, ducts and parts as a
 * cabinet's plate is drawn, what stands on each shelf, and its sides and
 * door beside them. What the elevation does not place is listed under it.
 *
 * Something whose part states a solid is drawn as its maker's model seen
 * from the front, the edges and the silhouette the build projected: the
 * silhouette hides what is behind it, and the body over it, unpainted, is
 * still what is picked. A rail or a duct is its model cut to its length.
 * Where the part also has an authored face, only the face's terminal
 * points are drawn over the model, each where the face puts it.
 *
 * What a part does not state is drawn as not stated. A part with a width and
 * no height stands at a nominal height in a dashed outline, and the sheet says
 * which; a part with no position is listed, never put somewhere.
 *
 * Mounting hardware with no connectivity of its own, a rail, a duct, an end
 * bracket, is no instance. It is drawn, and selecting it opens its part.
 *
 * Wires are not drawn at rest: a plate is read as its parts. A followed
 * wire, or every wire on the followed node, is drawn where the build routed
 * it, from the terminal it lands on through the ducts to its other end, so
 * following a net on the plate shows the real wires that build it and the
 * way each one runs, and picking one of them follows that wire alone.
 */
import type {PhysicalContext} from "./context.ts";
import type {Estimate, FrontView, JsonValue} from "./design.gen.ts";
import type {Offered} from "./layout.ts";
import type {MountingRecord, Selection} from "./state.ts";
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import * as PFInspector from "./inspector.ts";
import * as PFSchematic from "./schematic.ts";
const {svg, activate, short, localName, CHANGES} = PFUI;
const {drawPhysical} = PFInspector;

/** Mounting hardware as a selection: what it is called, and the record of
 * the layout it is drawn from. */
/** The selection a piece of mounting hardware makes. */
export type Mounting = Extract<Selection, {kind: "mounting"}>;
// A box on the sheet, in drawing units.
interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
// Drawing units per millimetre, and the sheet's margin around the plate.
const SCALE = 3,
  MARGIN = 70;
// The height a part that states none is drawn at, in mm.
const NOMINAL = 40;

const mmText = (value: number) => `${Math.round(value * 10) / 10} mm`;
// A field of a part record, as the words it is written in.
const text = (value: JsonValue | undefined) => (value ? String(value) : "");
// The fields of a part record; anything else a layout names a part by has none.
const fieldsOf = (part: JsonValue): {[key: string]: JsonValue | undefined} =>
  typeof part === "object" && part !== null && !Array.isArray(part) ? part : {};
const partName = (part: JsonValue | undefined) => {
  if (!part) return "no part stated";
  const {manufacturer, designation, mpn, kind} = fieldsOf(part);
  return [text(manufacturer), text(designation) || text(mpn)].filter(Boolean).join(" ") || text(kind) || "part";
};
// The entries of a layout's table, by name.
const entries = <V>(table: {[key: string]: V | undefined} | undefined) =>
  Object.entries(table || {}).filter((entry): entry is [string, V] => entry[1] !== undefined);
// The colour a part is moulded in, from its part record. It says what the
// part looks like and nothing about what it carries.
const TINTS: Record<string, string> = {
  gray: "gray",
  grey: "gray",
  "light gray": "gray",
  blue: "blue",
  "green-yellow": "earth",
  black: "black",
  red: "red",
  green: "green",
};
const tint = (part: JsonValue | undefined) => TINTS[text(part && fieldsOf(part).colour).toLowerCase()] || "";
function render(ctx: PhysicalContext, ticket: number, capability: Offered<"panel">) {
  const canvas = PFUI.$("canvas"),
    merged = capability.idx,
    scope = ctx.scope;
  const arranged = capability.arranged;
  const updates: (() => void)[] = [];
  let tracedParts: Set<string>;
  const focusedPort = canvas.contains(document.activeElement)
    ? document.activeElement!.getAttribute("data-port-id")
    : null;
  // The domains drawn, asked of a port's.
  const shown: ReadonlySet<string> = ctx.domains;
  canvas.replaceChildren();
  canvas.setAttribute("aria-label", `${capability.label} of ${scope}`);
  // What a part is called on the plate, as the tables name it: its path
  // below the assembly, each module it is in named before it, M1-K1, and
  // a block of a strip as a terminal of it, X3:1. Two modules of one type
  // hold parts of the same names.
  const named = (path: string): string => {
    if (!String(path).startsWith(`${scope}/`)) return localName(path);
    let name = "",
      at = scope;
    for (const [level, part] of String(path)
      .slice(scope.length + 1)
      .split("/")
      .entries()) {
      if (level) name += PF.aspects(merged.instances.get(at)).assembly?.kind === "strip" ? ":" : "-";
      name += part;
      at += `/${part}`;
    }
    return name;
  };

  // The sheet is the plate, or where there is none, everything on it.
  const placed = entries(arranged.placed);
  const rails = entries(arranged.rails);
  const ducts = entries(arranged.ducts);
  const items = arranged.items || [];
  const extent = {minX: 0, minY: 0, maxX: arranged.panel?.width || 0, maxY: arranged.panel?.height || 0};
  const sheets = arranged.sheets || [],
    units = arranged.units || [],
    unplaced = arranged.rack ? arranged.unplaced || [] : [];
  // A line of the list of what is not placed, in mm of the sheet.
  const LINE = 6;
  if (!arranged.panel) {
    const grow = (x: number, y: number) => {
      extent.minX = Math.min(extent.minX, x);
      extent.maxX = Math.max(extent.maxX, x);
      extent.minY = Math.min(extent.minY, y);
      extent.maxY = Math.max(extent.maxY, y);
    };
    // A rack's views, with its posts and their numbers beside them.
    for (const sheet of sheets) {
      const beside = sheet.units ? (sheet.post ?? 0) + (sheet.postWidth ?? 0) + 14 : 0;
      grow(sheet.x - beside, sheet.y);
      grow(sheet.x + sheet.width + beside, sheet.y + sheet.height);
    }
    for (const unit of units) {
      grow(unit.at[0] - unit.width / 2, unit.at[1] - unit.height / 2);
      grow(unit.at[0] + unit.width / 2, unit.at[1] + unit.height / 2);
    }
    if (unplaced.length) grow(extent.minX, extent.maxY + 12 + LINE * (unplaced.length + 1));
    for (const [, rail] of rails) {
      grow(rail.at[0], rail.at[1] - rail.profile / 2);
      grow(rail.at[0] + rail.length, rail.at[1] + rail.profile / 2);
    }
    for (const [, duct] of ducts) {
      grow(...duct.from);
      grow(...duct.to);
    }
    for (const [, one] of placed) grow(...one.at);
  }
  // The enclosure's faces stand to the right of the plate, one under the
  // other, each as seen from outside, at the same scale.
  const FACE_GAP = 80;
  const faces = entries(arranged.enclosure?.faces);
  const faceAt = new Map<string, [number, number]>();
  {
    let y = extent.minY;
    for (const [name, face] of faces) {
      faceAt.set(name, [extent.maxX + FACE_GAP, y]);
      y += face.size[1] + FACE_GAP;
    }
    if (faces.length) {
      extent.maxX += FACE_GAP + Math.max(...faces.map(([, face]) => face.size[0]));
      extent.maxY = Math.max(extent.maxY, y - FACE_GAP);
    }
  }
  const X = (x: number) => (x - extent.minX) * SCALE + MARGIN,
    Y = (y: number) => (y - extent.minY) * SCALE + MARGIN;
  ctx.setLayout({
    width: (extent.maxX - extent.minX) * SCALE + 2 * MARGIN,
    height: (extent.maxY - extent.minY) * SCALE + 2 * MARGIN,
  });

  const chosen = (kind: Selection["kind"], id: string) => {
    const selected = ctx.selected;
    return selected.kind === kind && "id" in selected && selected.id === id;
  };
  const mounting = (id: string, what: string, record: MountingRecord) => () => {
    const selection: Mounting = {kind: "mounting", id, what, record, scope};
    ctx.selectAspect(selection);
  };
  // The wires on the followed node, each the way the build routed it on
  // the plate, and the ducts they run in, which stand forward with them.
  const ductsOnTrace = new Set<string>();
  // A solid's front view as the build projected it, in its part's frame
  // with y up, drawn with the frame's origin at `origin` on the sheet: its
  // silhouette filled, so what is behind it is hidden, faintly in the
  // colour it is moulded in, and its edges over it. Something bought by
  // length is cut to `length` along its x, or stretched to it where its
  // model is shorter; `up` turns it a quarter, its x up the sheet, and
  // `rotation` turns it clockwise about `about`.
  let clips = 0;
  const drawSolid = (
    group: Element,
    seen: FrontView,
    origin: [number, number],
    {
      length = null,
      up = false,
      rotation = 0,
      about = [0, 0],
      part,
    }: {length?: number | null; up?: boolean; rotation?: number; about?: [number, number]; part?: JsonValue} = {},
  ) => {
    const right = seen.bounds[2];
    const stretch = length && right > 0 && length > right ? length / right : 1;
    const transform =
      `${rotation ? `rotate(${rotation} ${about[0]} ${about[1]}) ` : ""}` +
      `translate(${X(origin[0])} ${Y(origin[1])})${up ? " rotate(-90)" : ""} scale(${SCALE * stretch} ${-SCALE})`;
    const drawn = svg("g", {transform, class: "panel-solid", "data-solid": ""});
    if (length && stretch === 1) {
      const id = `panel-cut-${++clips}`;
      const clip = svg("clipPath", {id});
      clip.appendChild(svg("rect", {x: -1000, y: -1000, width: length + 1000, height: 3000}));
      drawn.appendChild(clip);
      drawn.setAttribute("clip-path", `url(#${id})`);
    }
    drawn.append(
      svg("path", {d: seen.fill, class: "panel-silhouette", "fill-rule": "evenodd"}),
      svg("path", {d: seen.fill, class: `panel-silhouette-tint ${tint(part)}`, "fill-rule": "evenodd"}),
      svg("path", {d: seen.path, class: "panel-outline", "vector-effect": "non-scaling-stroke"}),
    );
    group.appendChild(drawn);
    return drawn;
  };
  const seenOf = (solid: JsonValue | undefined) => PF.solidView(merged.design, solid);
  // The parts fitted to an instance that state a model, each drawn over it
  // where its placing puts it in the instance's frame: `origin` on the
  // sheet, turned `rotation` about `about` as the instance is. One turned
  // out of the sheet's plane is seen from another side than its view, and
  // is left to the 3D view.
  const drawFitted = (
    group: Element,
    path: string,
    origin: [number, number],
    rotation = 0,
    about: [number, number] = [0, 0],
  ) => {
    const fitted = merged.instances.get(path)?.aspects?.["pf.parts"];
    if (!Array.isArray(fitted)) return;
    for (const one of fitted) {
      const record = fieldsOf(one);
      const place = fieldsOf(record.place ?? null);
      const seen = seenOf(fieldsOf(record.part ?? null).solid);
      const numbers = (value: JsonValue | undefined) =>
        Array.isArray(value) && value.length === 3 ? value.map(v => PF.mmValue(v) ?? Number.NaN) : null;
      const offset = numbers(place.offset),
        right = numbers(place.right),
        up = numbers(place.up);
      if (!seen || !offset || !right || !up || [...offset, ...right, ...up].some(Number.isNaN)) continue;
      if (Math.abs(right[2]) > 1e-9 || Math.abs(right[0] * up[1] - right[1] * up[0] - 1) > 1e-9) continue;
      const host = svg("g", {transform: rotation ? `rotate(${rotation} ${about[0]} ${about[1]})` : ""});
      const at: [number, number] = [origin[0] + offset[0], origin[1] - offset[1]];
      const turned = (-Math.atan2(right[1], right[0]) * 180) / Math.PI;
      const drawn = drawSolid(host, seen, at, {
        rotation: turned,
        about: [X(at[0]), Y(at[1])],
        part: record.part,
      });
      drawn.setAttribute("data-fitted", typeof record.role === "string" ? record.role : "part");
      group.appendChild(host);
    }
  };

  // The plate, with its size written along its top edge.
  if (arranged.panel) {
    const {width, height} = arranged.panel;
    canvas.append(
      svg("rect", {x: X(0), y: Y(0), width: width * SCALE, height: height * SCALE, class: "panel-plate"}),
      svg(
        "text",
        {x: X(width / 2), y: Y(0) - 14, "text-anchor": "middle", class: "panel-dimension"},
        `Mounting plate ${mmText(width)} × ${mmText(height)}`,
      ),
    );
  }

  // A rack's views: each outline, its title, and on an elevation its posts
  // with every unit numbered beside the left one, U1 at the bottom.
  for (const sheet of sheets) {
    const group = svg("g", {"data-sheet": sheet.id, class: "rack-sheet"});
    group.append(
      svg("rect", {
        x: X(sheet.x),
        y: Y(sheet.y),
        width: sheet.width * SCALE,
        height: sheet.height * SCALE,
        class: sheet.units ? "rack-opening" : "panel-plate face-plate",
      }),
      svg(
        "text",
        {x: X(sheet.x + sheet.width / 2), y: Y(sheet.y) - 14, "text-anchor": "middle", class: "panel-dimension"},
        sheet.units
          ? `${sheet.title} · ${sheet.units} U`
          : `${sheet.title} ${mmText(sheet.width)} × ${mmText(sheet.height)}`,
      ),
    );
    if (sheet.units && sheet.unit && sheet.post !== undefined && sheet.postWidth !== undefined) {
      for (const centre of [sheet.x - sheet.post, sheet.x + sheet.width + sheet.post])
        group.appendChild(
          svg("rect", {
            x: X(centre - sheet.postWidth / 2),
            y: Y(sheet.y),
            width: sheet.postWidth * SCALE,
            height: sheet.height * SCALE,
            class: "rack-post",
          }),
        );
      for (let u = 1; u <= sheet.units; u++)
        group.appendChild(
          svg(
            "text",
            {
              x: X(sheet.x - sheet.post - sheet.postWidth / 2) - 6,
              y: Y(sheet.y + sheet.height - (u - 0.5) * sheet.unit) + 3,
              "text-anchor": "end",
              class: "panel-label quiet",
              "data-u": String(u),
            },
            `${u}`,
          ),
        );
    }
    canvas.appendChild(group);
  }
  // Each unit on the posts, across its ears, and each panel's plate in it.
  for (const unit of units) {
    const box = {
      x: X(unit.at[0] - unit.width / 2),
      y: Y(unit.at[1] - unit.height / 2),
      width: unit.width * SCALE,
      height: unit.height * SCALE,
    };
    if (unit.kind === "plate") {
      canvas.appendChild(svg("rect", {...box, class: "panel-plate", "data-plate": unit.plate || ""}));
      continue;
    }
    const group = svg("g", {
      "data-unit": unit.id,
      class: "rack-unit-group",
    });
    updates.push(() => group.classList.toggle("selected", chosen("mounting", `unit:${unit.id}`)));
    const rect = svg("rect", {...box, class: "rack-unit"});
    const label = unit.label || unit.id;
    group.append(
      rect,
      svg(
        "text",
        {x: box.x + 4, y: box.y - 4, class: "panel-label quiet"},
        `${label} · ${unit.instance ? named(unit.instance) : partName(unit.part)}`,
      ),
      svg("title", {}, `${label}\n${partName(unit.part)}`),
    );
    if (!unit.instance) {
      activate(rect, mounting(`unit:${unit.id}`, label, {kind: "unit", id: unit.id, part: unit.part, label}));
      rect.setAttribute("aria-label", `${label} · ${partName(unit.part)}`);
    }
    canvas.appendChild(group);
  }

  // Ducts under everything, each with its fingers across its run.
  for (const [id, duct] of ducts) {
    const horizontal = Math.abs(duct.to[1] - duct.from[1]) < Math.abs(duct.to[0] - duct.from[0]);
    const half = duct.width / 2;
    const [x0, x1] = [Math.min(duct.from[0], duct.to[0]), Math.max(duct.from[0], duct.to[0])];
    const [y0, y1] = [Math.min(duct.from[1], duct.to[1]), Math.max(duct.from[1], duct.to[1])];
    const box = horizontal ? [x0, y0 - half, x1 - x0, duct.width] : [x0 - half, y0, duct.width, y1 - y0];
    const group = svg("g", {
      "data-duct": id,
      class: "panel-duct-group",
    });
    updates.push(() => group.classList.toggle("selected", chosen("mounting", `duct:${id}`)));
    updates.push(() => group.classList.toggle("on-trace", ductsOnTrace.has(id)));
    const seen = seenOf(fieldsOf(duct.part || null).solid);
    const rect = svg("rect", {
      x: X(box[0]),
      y: Y(box[1]),
      width: box[2] * SCALE,
      height: box[3] * SCALE,
      class: `panel-duct ${seen ? "modelled" : ""}`,
    });
    group.appendChild(rect);
    // Its model, where its part has one, along the duct from its start; its
    // body stays over it, unpainted, to be picked and to show it picked.
    if (seen) {
      drawSolid(group, seen, horizontal ? [x0, duct.from[1] + half] : [duct.from[0] + half, y1], {
        length: duct.length,
        up: !horizontal,
        part: duct.part,
      });
      group.appendChild(rect);
    }
    // Else a slot every 12.5 mm along each wall, as a slotted duct is cut.
    const along = horizontal ? box[2] : box[3];
    const fingers = [];
    for (let at = 6.25; at < along; at += 12.5) {
      const [ax, ay] = horizontal ? [box[0] + at, box[1]] : [box[0], box[1] + at];
      const depth = Math.min(8, duct.width / 4);
      fingers.push(
        horizontal
          ? `M ${X(ax)} ${Y(ay)} v ${depth * SCALE} M ${X(ax)} ${Y(ay + duct.width)} v ${-depth * SCALE}`
          : `M ${X(ax)} ${Y(ay)} h ${depth * SCALE} M ${X(ax + duct.width)} ${Y(ay)} h ${-depth * SCALE}`,
      );
    }
    if (!seen) group.appendChild(svg("path", {d: fingers.join(" "), class: "panel-duct-slot"}));
    group.appendChild(
      svg(
        "text",
        {x: X(box[0]) + 6, y: Y(box[1] + box[3] / 2) + 4, class: "panel-label quiet"},
        `${id} · ${partName(duct.part)} · ${mmText(duct.length)}`,
      ),
    );
    group.appendChild(
      svg("title", {}, `Duct ${id}\n${partName(duct.part)}\n${mmText(duct.width)} wide, ${mmText(duct.length)} cut`),
    );
    activate(rect, mounting(`duct:${id}`, `Duct ${id}`, {kind: "duct", id, ...duct}));
    rect.setAttribute("aria-label", `Duct ${id}`);
    canvas.appendChild(group);
  }

  // A rail whose rail-fill finding failed holds more than its length.
  const overfull = new Set(
    merged.findings.filter(finding => finding.check === "rail-fill" && finding.outcome === "fail").map(f => f.id),
  );
  // Where what a rail holds ends along it: its last part's or item's end.
  const railEnd = (id: string) =>
    Math.max(
      0,
      ...placed.filter(([, one]) => one.rail === id).map(([, one]) => (one.offset || 0) + (one.width || 0)),
      ...items.filter(item => item.rail === id).map(item => item.offset + (item.width || 0)),
    );

  // Rails, with the slots of a perforated profile along their centre.
  for (const [id, rail] of rails) {
    const half = rail.profile / 2;
    const fails = overfull.has(`rail-fill:${arranged.assembly}#${id}`);
    const group = svg("g", {
      "data-rail": id,
      class: "panel-rail-group",
    });
    updates.push(() => group.classList.toggle("selected", chosen("mounting", `rail:${id}`)));
    if (fails) group.setAttribute("data-outcome", "fail");
    const seen = seenOf(fieldsOf(rail.part || null).solid);
    const rect = svg("rect", {
      x: X(rail.at[0]),
      y: Y(rail.at[1] - half),
      width: rail.length * SCALE,
      height: rail.profile * SCALE,
      class: `panel-rail ${seen ? "modelled" : ""}`,
    });
    group.appendChild(rect);
    // Its model cut to its length, where its part has one; else the slots
    // of a perforated profile.
    if (seen) {
      drawSolid(group, seen, [rail.at[0], rail.at[1] + half], {length: rail.length, part: rail.part});
      group.appendChild(rect);
    } else {
      const slots = [];
      for (let at = 5; at + 15 <= rail.length; at += 25)
        slots.push(`M ${X(rail.at[0] + at)} ${Y(rail.at[1])} h ${15 * SCALE}`);
      group.appendChild(svg("path", {d: slots.join(" "), class: "panel-rail-slot"}));
    }
    group.appendChild(
      svg(
        "text",
        {x: X(rail.at[0] + rail.length) + 6, y: Y(rail.at[1]) + 4, class: "panel-label quiet"},
        `${id} · ${mmText(rail.length)}${rail.used != null ? ` · ${mmText(rail.used)} used` : ""}`,
      ),
    );
    // What it holds beyond its end, where the rail would have to go on.
    const over = fails ? railEnd(id) - rail.length : 0;
    if (over > 0)
      group.appendChild(
        svg("rect", {
          x: X(rail.at[0] + rail.length),
          y: Y(rail.at[1] - half),
          width: over * SCALE,
          height: rail.profile * SCALE,
          class: "panel-rail-overflow",
        }),
      );
    group.appendChild(
      svg(
        "title",
        {},
        `Rail ${id}\n${partName(rail.part)}\n${mmText(rail.length)} cut` +
          (over > 0 ? `\nholds ${mmText(over)} more than its length` : ""),
      ),
    );
    activate(rect, mounting(`rail:${id}`, `Rail ${id}`, {kind: "rail", id, ...rail}));
    rect.setAttribute("aria-label", `Rail ${id}`);
    canvas.appendChild(group);
  }

  // A body at its size, or at a nominal size in a dashed outline. A part
  // that states no size at all has no shape to turn, so it is the nominal
  // square whatever its rotation.
  const bodyRect = (at: [number, number], width?: number, height?: number, rotation = 0): Rect => {
    if (!width && !height) {
      const half = NOMINAL / 2;
      return {x: X(at[0] - half), y: Y(at[1] - half), width: NOMINAL * SCALE, height: NOMINAL * SCALE};
    }
    const turn = ((rotation || 0) * Math.PI) / 180,
      c = Math.abs(Math.cos(turn)),
      s = Math.abs(Math.sin(turn));
    const w = (width || NOMINAL) * c + (height || NOMINAL) * s,
      h = (width || NOMINAL) * s + (height || NOMINAL) * c;
    return {x: X(at[0] - w / 2), y: Y(at[1] - h / 2), width: w * SCALE, height: h * SCALE};
  };
  // Lettering a body has room for: across it when it is wide enough, up it
  // when it is a slice on a rail.
  const caption = (group: Element, box: Rect, name: string, type: string) => {
    const upright = box.width < 46;
    if (upright) {
      const cx = box.x + box.width / 2,
        cy = box.y + box.height / 2;
      const room = Math.floor((box.height - 8) / 6.4);
      group.appendChild(
        svg(
          "text",
          {
            x: cx,
            y: cy,
            "text-anchor": "middle",
            "dominant-baseline": "central",
            transform: `rotate(-90 ${cx} ${cy})`,
            class: "panel-label",
            style: `font-size:${Math.min(10, box.width * 0.62)}px`,
          },
          short(name, Math.max(3, room)),
        ),
      );
      return;
    }
    group.appendChild(
      svg(
        "text",
        {x: box.x + box.width / 2, y: box.y + 14, "text-anchor": "middle", class: "panel-label strong"},
        short(name, Math.floor(box.width / 7)),
      ),
    );
    if (type && box.height > 34)
      group.appendChild(
        svg(
          "text",
          {x: box.x + box.width / 2, y: box.y + 27, "text-anchor": "middle", class: "panel-label quiet"},
          short(type, Math.floor(box.width / 5.6)),
        ),
      );
  };

  // Mounting hardware on the rails: brackets and covers.
  for (const item of items) {
    const box = bodyRect(item.at, item.width, item.height);
    const id = `item:${item.id}`;
    const group = svg("g", {
      "data-item": item.id,
      class: "panel-item-group",
    });
    updates.push(() => group.classList.toggle("selected", chosen("mounting", id)));
    const seen = item.width && item.height ? seenOf(fieldsOf(item.part).solid) : null;
    const rect = svg("rect", {...box, class: `panel-item ${tint(item.part)} ${seen ? "modelled" : ""}`});
    activate(rect, mounting(id, item.id, {kind: "item", ...item}));
    rect.setAttribute("aria-label", `${item.id} · ${partName(item.part)}`);
    group.append(
      rect,
      svg("title", {}, `${item.id} · ${partName(item.part)}\non rail ${item.rail} at ${mmText(item.offset)}`),
    );
    if (seen && item.width && item.height) {
      drawSolid(group, seen, [item.at[0] - item.width / 2, item.at[1] + item.height / 2], {part: item.part});
      group.appendChild(rect);
    }
    canvas.appendChild(group);
  }

  // Parts, then the bridges fitted into them on top.
  const order = [...placed].sort(([, a], [, b]) => (a.on?.length ? 1 : 0) - (b.on?.length ? 1 : 0));
  const unsized: string[] = [];
  for (const [path, one] of order) {
    const instance = merged.instances.get(path);
    const identity = instance ? PF.identity(instance) : {type: "Missing"};
    const part = PF.aspects(instance).part;
    const fitted = (one.on?.length ?? 0) > 0;
    const box = fitted
      ? {x: X(one.at[0] - one.width! / 2), y: Y(one.at[1]) - 6, width: one.width! * SCALE, height: 12}
      : bodyRect(one.at, one.width, one.height, one.rotation);
    if (!fitted && one.width && !one.height) unsized.push(named(path));
    // A part whose type has a solid is drawn as its maker's model seen
    // from the front, in the part's frame: its origin the body's bottom
    // left corner, y up.
    const outline = !fitted && one.width && one.height && instance ? seenOf(PF.aspects(instance).solid) : null;
    // A module placed on the plate is entered by a double click.
    const group = svg("g", {
      "data-placed": path,
      ...(instance?.kind === "module" ? {"data-open": path} : {}),
      class: `panel-body ${fitted ? "fitted" : ""}`,
    });
    const rect = svg("rect", {
      ...box,
      rx: 0,
      class:
        `box panel-part ${tint(part)} ${fitted ? "bridge" : ""} ${(one.width && one.height) || fitted ? "" : "unsized"} ` +
        `${outline ? "modelled" : ""} ` +
        `${ctx.mark("instances", path)}`,
    });
    updates.push(() => {
      const selected = ctx.selects(path),
        followed = tracedParts.has(path);
      group.classList.toggle("on-trace", followed || selected);
      rect.classList.toggle("highlight", followed);
      rect.classList.toggle("selected", selected);
    });
    activate(rect, () => ctx.pick("instances", path));
    rect.setAttribute("aria-label", `${path} · ${identity.type}`);
    group.appendChild(rect);
    if (outline && one.width && one.height) {
      drawSolid(group, outline, [one.at[0] - one.width / 2, one.at[1] + one.height / 2], {
        rotation: one.rotation,
        about: [X(one.at[0]), Y(one.at[1])],
        part: part as JsonValue,
      });
    }
    if (!fitted && one.width && one.height) {
      drawFitted(group, path, [one.at[0] - one.width / 2, one.at[1] + one.height / 2], one.rotation, [
        X(one.at[0]),
        Y(one.at[1]),
      ]);
      if (group.lastChild !== rect) group.appendChild(rect);
    }
    // A face drawn to the same size as the body is the body seen from the
    // front, ports where they are: only then is it drawn in place. Over a
    // model, only its terminal points, each point's region: the model
    // already draws what the face's art would, and where it differs the
    // model is the part.
    const face = !fitted && PF.views(merged, path).find((view): view is PF.ViewDef => !view.missing);
    const fits = face && one.width && one.height && Math.abs(face.width / face.height - one.width / one.height) < 0.02;
    if (fits) {
      const drawn = svg("svg", {
        x: box.x,
        y: box.y,
        width: box.width,
        height: box.height,
        viewBox: `0 0 ${face.width} ${face.height}`,
        "aria-label": `${face.label} of ${path}`,
        "data-representation": face.id,
        style: `--face-scale:${Math.min(box.width / face.width, box.height / face.height)}`,
      });
      // The face is the part seen from the front: a click on it selects the
      // part, and a click on one of its ports selects the part with
      // that port's node highlighted, so its row is marked.
      const view = outline ? {...face, draw: []} : face;
      if (outline) drawn.setAttribute("class", "panel-points");
      drawPhysical(ctx, drawn, view, path, {
        idx: merged,
        filterDomains: true,
        onPort: port => (ctx.pickPort ? ctx.pickPort(port.id) : ctx.select("instances", path, port.net)),
      });
      drawn.addEventListener("click", () => ctx.pick("instances", path));
      drawn.appendChild(svg("title", {}, face.source || "Authored component representation"));
      group.appendChild(drawn);
      group.appendChild(
        svg(
          "text",
          {x: box.x + box.width / 2, y: box.y - 4, "text-anchor": "middle", class: "panel-label"},
          short(named(path), Math.max(3, Math.floor(box.width / 5))),
        ),
      );
    } else if (!fitted) caption(group, box, named(path), text(part?.designation) || text(part?.mpn) || identity.type);
    const size =
      one.width && one.height
        ? `${mmText(one.width)} × ${mmText(one.height)}`
        : one.width
          ? `${mmText(one.width)} wide; no height stated, drawn ${NOMINAL} mm`
          : `no size stated, drawn ${NOMINAL} mm square`;
    group.appendChild(
      svg(
        "title",
        {},
        `${path}\n${identity.type}\n${size}` +
          (one.rail ? `\non rail ${one.rail}${one.offset != null ? ` at ${mmText(one.offset)}` : ""}` : "") +
          (fitted ? `\nfitted into ${one.on!.map(named).join(", ")}` : "") +
          (CHANGES[ctx.mark("instances", path)] ? `\n${CHANGES[ctx.mark("instances", path)]}` : ""),
      ),
    );
    canvas.appendChild(group);
  }

  // A followed wire over the parts it joins: in its insulation colour,
  // from the terminal it lands on, into the duct, along it and out to the
  // other end, bending on the radius a wire takes. Its designator and the
  // length it covers sit on its longest run.
  const drawnWires: SVGGElement[] = [];
  let drawnConnections: ReadonlySet<string> | undefined;
  const wireStart = document.createComment("panel wires");
  canvas.appendChild(wireStart);
  function drawWires(connections: ReadonlySet<string>) {
    if (connections === drawnConnections) {
      for (const wire of drawnWires)
        for (const stroke of wire.querySelectorAll(".panel-wire"))
          stroke.classList.toggle("selected", chosen("connections", wire.dataset.wire!));
      return;
    }
    drawnConnections = connections;
    for (const wire of drawnWires) wire.remove();
    drawnWires.length = 0;
    ductsOnTrace.clear();
    const wires = (arranged.estimates || []).filter(
      (one): one is Estimate & {route: [number, number][]} =>
        (one.route?.length ?? 0) > 1 && connections.has(one.conductor),
    );
    for (const one of wires) for (const id of one.ducts || []) ductsOnTrace.add(id);
    const labelled: {x: number; y: number}[] = [];
    for (const one of wires) {
      const id = one.conductor,
        points = one.route.map(([x, y]) => ({x: X(x), y: Y(y)}));
      const d = PFUI.roundedPath(points, 3 * SCALE);
      const group = svg("g", {"data-wire": id, class: "panel-wire-group on-trace"});
      group.appendChild(svg("path", {d, class: "panel-wire-casing"}));
      PFSchematic.paintWire(
        group,
        d,
        `edge panel-wire highlight ${chosen("connections", id) ? "selected" : ""}`,
        PF.edgeColour(merged, {connections: [id]}),
      );
      for (const end of [points[0], points.at(-1)!])
        group.appendChild(svg("circle", {cx: end.x, cy: end.y, r: 1.4 * SCALE, class: "panel-wire-end"}));
      const longest = points
        .slice(1)
        .map((p, n) => [points[n], p])
        .sort(([a, b], [c, e]) => Math.hypot(e.x - c.x, e.y - c.y) - Math.hypot(b.x - a.x, b.y - a.y))[0];
      // Wires running together share their longest run, so each label takes
      // the first place along it that no other label has taken.
      const along = (t: number) => ({
        x: longest[0].x + (longest[1].x - longest[0].x) * t,
        y: longest[0].y + (longest[1].y - longest[0].y) * t,
      });
      const mid =
        [0.5, 0.3, 0.7, 0.2, 0.8, 0.4, 0.6]
          .map(along)
          .find(at => labelled.every(other => Math.hypot(other.x - at.x, other.y - at.y) > 80)) || along(0.5);
      labelled.push(mid);
      const name = PF.connectionName(merged, id);
      const upright = Math.abs(longest[1].y - longest[0].y) > Math.abs(longest[1].x - longest[0].x);
      group.appendChild(
        svg(
          "text",
          {
            x: mid.x,
            y: mid.y - 8,
            "text-anchor": "middle",
            class: "panel-wire-label",
            ...(upright ? {transform: `rotate(-90 ${mid.x} ${mid.y})`} : {}),
          },
          `${name} · ${mmText(one.length)}`,
        ),
      );
      const hit = svg("path", {d, class: "edge-hit", "aria-label": `${name}, ${mmText(one.length)}`});
      activate(hit, () => ctx.pick("connections", id));
      group.appendChild(hit);
      group.appendChild(
        svg(
          "title",
          {},
          `${name}\n${named(one.from)} to ${named(one.to)}, ${mmText(one.length)}` +
            (one.ducts?.length ? `\nin duct ${one.ducts.join(", ")}` : "\nalong the rail"),
        ),
      );
      drawnWires.push(group);
    }

    wireStart.after(...drawnWires);
  }

  // Each face: its outline and size, and what is on it, a part selectable
  // as on the plate, a gland opening its part. A part on a face that is on
  // the followed node or wire stands forward with the face it is on, and
  // the rest of the face stands back: a wire to the door is not drawn on
  // the plate, but where it goes is still shown.
  const FACE_NAMES: Record<string, string> = {
    door: "Door",
    back: "Back wall",
    left: "Left wall",
    right: "Right wall",
    top: "Top",
    bottom: "Bottom",
  };
  for (const [name, face] of faces) {
    const [ox, oy] = faceAt.get(name)!;
    const group = svg("g", {"data-face": name, class: "panel-face"});
    const lit = new Set<string>();
    updates.push(() => {
      lit.clear();
      for (const item of face.items)
        if (!item.part && merged.instances.has(item.id) && tracedParts.has(item.id)) lit.add(item.id);
      group.classList.toggle("on-trace", lit.size > 0);
    });
    group.append(
      svg("rect", {
        x: X(ox),
        y: Y(oy),
        width: face.size[0] * SCALE,
        height: face.size[1] * SCALE,
        class: "panel-plate face-plate",
      }),
      svg(
        "text",
        {x: X(ox + face.size[0] / 2), y: Y(oy) - 14, "text-anchor": "middle", class: "panel-dimension"},
        `${FACE_NAMES[name] || name} ${mmText(face.size[0])} × ${mmText(face.size[1])}`,
      ),
    );
    for (const item of face.items) {
      const box = {
        x: X(ox + item.at[0] - item.width / 2),
        y: Y(oy + item.at[1] - item.height / 2),
        width: item.width * SCALE,
        height: item.height * SCALE,
      };
      const instance = !item.part && merged.instances.get(item.id);
      const label = instance ? named(item.id) : partName(item.part);
      // A round front, a push button's ring, is drawn round.
      const rect = svg("rect", {
        ...box,
        rx: item.round ? box.width / 2 : 0,
        "data-on-face": item.id,
        class:
          `box panel-part ${tint(item.part || (instance ? PF.aspects(instance).part : undefined))} ${item.nominal ? "unsized" : ""} ` +
          (instance ? ctx.mark("instances", item.id) : ""),
      });
      if (instance) activate(rect, () => ctx.pick("instances", item.id));
      else activate(rect, mounting(item.id, label, {kind: "item", id: item.id, part: item.part}));
      rect.setAttribute("aria-label", `${label} on the ${name}`);
      const held = svg("g");
      updates.push(() => {
        rect.classList.toggle("selected", !!instance && ctx.selects(item.id));
        rect.classList.toggle("highlight", lit.has(item.id));
        held.classList.toggle("off-trace", lit.size > 0 && !lit.has(item.id));
      });
      group.appendChild(held);
      held.append(
        rect,
        svg(
          "title",
          {},
          `${label}\non the ${name} at ${mmText(item.at[0])}, ${mmText(item.at[1])}` +
            `\n${mmText(item.width)} × ${mmText(item.height)}${item.nominal ? ", no outline stated" : ""}`,
        ),
      );
      caption(
        held,
        box,
        label,
        instance ? text(PF.aspects(instance).part?.designation) || text(PF.aspects(instance).part?.mpn) || "" : "",
      );
    }
    canvas.appendChild(group);
  }

  // What the rack's elevation does not place, each selectable.
  if (unplaced.length) {
    const top =
      Math.max(...sheets.map(sheet => sheet.y + sheet.height), ...units.map(unit => unit.at[1] + unit.height / 2)) + 12;
    const group = svg("g", {"data-unplaced": "", class: "rack-unplaced"});
    group.appendChild(svg("text", {x: X(extent.minX), y: Y(top), class: "panel-dimension"}, "Not in the elevation"));
    unplaced.forEach((path, n) => {
      const line = svg(
        "text",
        {
          x: X(extent.minX),
          y: Y(top + LINE * (n + 1)),
          class: "panel-label",
          "data-unplaced-part": path,
          style: "pointer-events:auto;cursor:pointer",
        },
        named(path),
      );
      activate(line, () => ctx.pick("instances", path));
      group.appendChild(line);
    });
    canvas.appendChild(group);
  }

  const pins = [...canvas.querySelectorAll<SVGElement>(".pin-region[data-port-id]")];
  const refresh = () => {
    const trace = ctx.highlight;
    const sameSnapshot = (trace.snapshot === "previous" ? ctx.old : ctx.current) === merged;
    tracedParts = PF.tracedParts(sameSnapshot ? merged : null, trace.ports, shown);
    for (const pin of pins) pin.classList.toggle("highlight", sameSnapshot && trace.ports.has(pin.dataset.portId!));
    drawWires(sameSnapshot ? trace.connections : new Set());
    canvas.dataset.wires = String(drawnWires.length);
    for (const update of updates) update();
  };
  refresh();
  ctx.finish(
    ticket,
    {
      view: "layout",
      provider: "panel",
      availability: capability.availability,
      placed: String(placed.length),
      rails: String(rails.length),
      ducts: String(ducts.length),
      faces: faces.map(([name]) => name).join(" "),
      sheets: sheets.map(sheet => sheet.id).join(" "),
      units: String(units.filter(unit => unit.kind === "unit").length),
      unplaced: String(unplaced.length),
    },
    refresh,
  );
  if (focusedPort)
    canvas
      .querySelector<SVGElement>(`.pin-region[data-port-id="${CSS.escape(focusedPort)}"]`)
      ?.focus({preventScroll: true});
}

export {render, partName};

/* The panel sheet: a cabinet's mounting plate as it is built, to scale.
 *
 * A measured layout is a drawing in millimetres. The plate, its rails and its
 * ducts are drawn at the size they are cut to, and every part at the size its
 * datasheet states, where the layout and the parts before it on its rail put
 * it. Nothing here is arranged for legibility: a 5.2 mm terminal block is
 * drawn 5.2 mm wide, and zooming in is how its name is read.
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
import type {Context} from "./context.ts";
import type {Estimate, JsonValue} from "./design.gen.ts";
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

function render(ctx: Context, ticket: number, capability: Offered<"panel">) {
  const canvas = PFUI.$("canvas"),
    merged = capability.idx,
    scope = ctx.scope;
  const arranged = capability.arranged;
  const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
  const sameSnapshot = traced === merged;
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
  if (!arranged.panel) {
    const grow = (x: number, y: number) => {
      extent.minX = Math.min(extent.minX, x);
      extent.maxX = Math.max(extent.maxX, x);
      extent.minY = Math.min(extent.minY, y);
      extent.maxY = Math.max(extent.maxY, y);
    };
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
  const wires = sameSnapshot
    ? (arranged.estimates || []).filter(
        (one): one is Estimate & {route: [number, number][]} =>
          (one.route?.length ?? 0) > 1 && ctx.highlight.connections.has(one.conductor),
      )
    : [];
  const ductsOnTrace = new Set(wires.flatMap(one => one.ducts || []));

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

  // Ducts under everything, each with its fingers across its run.
  for (const [id, duct] of ducts) {
    const horizontal = Math.abs(duct.to[1] - duct.from[1]) < Math.abs(duct.to[0] - duct.from[0]);
    const half = duct.width / 2;
    const [x0, x1] = [Math.min(duct.from[0], duct.to[0]), Math.max(duct.from[0], duct.to[0])];
    const [y0, y1] = [Math.min(duct.from[1], duct.to[1]), Math.max(duct.from[1], duct.to[1])];
    const box = horizontal ? [x0, y0 - half, x1 - x0, duct.width] : [x0 - half, y0, duct.width, y1 - y0];
    const group = svg("g", {
      "data-duct": id,
      class:
        `panel-duct-group ${chosen("mounting", `duct:${id}`) ? "selected" : ""} ` +
        `${ductsOnTrace.has(id) ? "on-trace" : ""}`,
    });
    const rect = svg("rect", {
      x: X(box[0]),
      y: Y(box[1]),
      width: box[2] * SCALE,
      height: box[3] * SCALE,
      class: "panel-duct",
    });
    group.appendChild(rect);
    // A slot every 12.5 mm along each wall, as a slotted duct is cut.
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
    group.appendChild(svg("path", {d: fingers.join(" "), class: "panel-duct-slot"}));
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

  // Rails, with the slots of a perforated profile along their centre.
  for (const [id, rail] of rails) {
    const half = rail.profile / 2;
    const group = svg("g", {
      "data-rail": id,
      class: `panel-rail-group ${chosen("mounting", `rail:${id}`) ? "selected" : ""}`,
    });
    const rect = svg("rect", {
      x: X(rail.at[0]),
      y: Y(rail.at[1] - half),
      width: rail.length * SCALE,
      height: rail.profile * SCALE,
      class: "panel-rail",
    });
    group.appendChild(rect);
    const slots = [];
    for (let at = 5; at + 15 <= rail.length; at += 25)
      slots.push(`M ${X(rail.at[0] + at)} ${Y(rail.at[1])} h ${15 * SCALE}`);
    group.appendChild(svg("path", {d: slots.join(" "), class: "panel-rail-slot"}));
    group.appendChild(
      svg(
        "text",
        {x: X(rail.at[0] + rail.length) + 6, y: Y(rail.at[1]) + 4, class: "panel-label quiet"},
        `${id} · ${mmText(rail.length)}${rail.used != null ? ` · ${mmText(rail.used)} used` : ""}`,
      ),
    );
    group.appendChild(svg("title", {}, `Rail ${id}\n${partName(rail.part)}\n${mmText(rail.length)} cut`));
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
      class: `panel-item-group ${chosen("mounting", id) ? "selected" : ""}`,
    });
    const rect = svg("rect", {...box, class: `panel-item ${tint(item.part)}`});
    activate(rect, mounting(id, item.id, {kind: "item", ...item}));
    rect.setAttribute("aria-label", `${item.id} · ${partName(item.part)}`);
    group.append(
      rect,
      svg("title", {}, `${item.id} · ${partName(item.part)}\non rail ${item.rail} at ${mmText(item.offset)}`),
    );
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
    const followed =
      sameSnapshot &&
      [...ctx.highlight.ports].some(id => {
        const port = traced?.ports.get(id);
        return port && shown.has(port.domain) && PF.within(port.instance, path);
      });
    const selected = chosen("instances", path);
    // A module placed on the plate is entered by a double click.
    const group = svg("g", {
      "data-placed": path,
      ...(instance?.kind === "module" ? {"data-open": path} : {}),
      class: `panel-body ${fitted ? "fitted" : ""} ${followed || selected ? "on-trace" : ""}`,
    });
    const rect = svg("rect", {
      ...box,
      rx: 0,
      class:
        `box panel-part ${tint(part)} ${fitted ? "bridge" : ""} ${(one.width && one.height) || fitted ? "" : "unsized"} ` +
        `${ctx.mark("instances", path)} ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`,
    });
    activate(rect, () => ctx.pick("instances", path));
    rect.setAttribute("aria-label", `${path} · ${identity.type}`);
    group.appendChild(rect);
    // A face drawn to the same size as the body is the body seen from the
    // front, ports where they are: only then is it drawn in place.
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
      });
      // The face is the part seen from the front: a click on it selects the
      // part, and a click on one of its ports selects the part with
      // that port's node highlighted, so its row is marked.
      drawPhysical(ctx, drawn, face, path, {
        idx: merged,
        filterDomains: true,
        onPort: port => ctx.select("instances", path, port.net),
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
    canvas.appendChild(group);
  }

  // Each face: its outline and size, and what is on it, a part selectable
  // as on the plate, a gland opening its part. A part on a face that is on
  // the followed node or wire stands forward with the face it is on, and
  // the rest of the face stands back: a wire to the door is not drawn on
  // the plate, but where it goes is still shown.
  const onTrace = (path: string) =>
    sameSnapshot &&
    [...ctx.highlight.ports].some(id => {
      const port = traced?.ports.get(id);
      return port && shown.has(port.domain) && PF.within(port.instance, path);
    });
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
    const lit = new Set(
      face.items.filter(item => !item.part && merged.instances.has(item.id) && onTrace(item.id)).map(item => item.id),
    );
    const group = svg("g", {"data-face": name, class: `panel-face ${lit.size ? "on-trace" : ""}`});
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
          (instance ? `${ctx.mark("instances", item.id)} ${chosen("instances", item.id) ? "selected" : ""}` : "") +
          (lit.has(item.id) ? " highlight" : ""),
      });
      if (instance) activate(rect, () => ctx.pick("instances", item.id));
      else activate(rect, mounting(item.id, label, {kind: "item", id: item.id, part: item.part}));
      rect.setAttribute("aria-label", `${label} on the ${name}`);
      const held = svg("g", {class: lit.size && !lit.has(item.id) ? "off-trace" : ""});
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

  ctx.finish(ticket, {
    view: "layout",
    provider: "panel",
    availability: capability.availability,
    placed: String(placed.length),
    rails: String(rails.length),
    ducts: String(ducts.length),
    wires: String(wires.length),
    faces: faces.map(([name]) => name).join(" "),
  });
  if (focusedPort)
    canvas
      .querySelector<SVGElement>(`.pin-region[data-port-id="${CSS.escape(focusedPort)}"]`)
      ?.focus({preventScroll: true});
}

export {render, partName};

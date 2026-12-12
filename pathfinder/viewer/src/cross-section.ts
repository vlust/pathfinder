/** Illustrative section through the bundle. Jacket sizes use relative
 * outside diameters where known. Packing and the positions inside a cable
 * are for identification only. The build supplies the diameter estimate. */
import type {Member} from "./design.gen.ts";
import * as PF from "./model.ts";
import {activate, localName, quantity, short, svg, type ViewBox} from "./ui.ts";

export interface CrossSection {
  name: string;
  members: Member[];
  diameter?: number;
  cover?: string;
  cable?: boolean;
}

interface Disc<T> {
  item: T;
  x: number;
  y: number;
  r: number;
}

// Slide each member in from the outside along a set of rays. The first
// contact on a ray is the farthest intersection with any inflated disc.
// Largest first gives the small members a chance to fill the gaps.
export function pack<T>(items: T[], radius: (item: T) => number) {
  const discs: Disc<T>[] = [];
  const sorted = items.map(item => ({item, r: radius(item)})).sort((a, b) => b.r - a.r);
  for (const {item, r} of sorted) {
    let best = Infinity,
      x = 0,
      y = 0;
    for (let i = 0; i < 48; i++) {
      const angle = (i * Math.PI) / 24,
        dx = Math.cos(angle),
        dy = Math.sin(angle);
      let distance = 0;
      for (const p of discs) {
        const d2 = (p.r + r) ** 2 - (p.x * dy - p.y * dx) ** 2;
        if (d2 >= 0) distance = Math.max(distance, p.x * dx + p.y * dy + Math.sqrt(d2));
      }
      if (distance < best - 1e-8) {
        best = distance;
        x = dx * distance;
        y = dy * distance;
      }
    }
    discs.push({item, x, y, r});
  }
  // Centre on the extents, so even a pair fills the frame.
  for (const axis of ["x", "y"] as const) {
    const shift = (Math.min(...discs.map(d => d[axis] - d.r)) + Math.max(...discs.map(d => d[axis] + d.r))) / 2;
    for (const d of discs) d[axis] -= shift;
  }
  const extent = Math.max(1e-6, ...discs.map(d => Math.hypot(d.x, d.y) + d.r));
  return discs.map(({item, x, y, r}) => ({item, x: x / extent, y: y / extent, r: r / extent}));
}

// Insulation keeps its own colour on either theme. Pick the more
// legible of black and white from the relative luminance of the fill.
function lettering(hex: string) {
  const [red, green, blue] = [1, 3, 5].map(start => {
    const v = Number.parseInt(hex.slice(start, start + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue > 0.179 ? "#000" : "#fff";
}

export function drawCrossSection(
  canvas: SVGSVGElement,
  idx: PF.Index,
  cut: CrossSection,
  pick: (kind: "connections" | "instances", id: string) => void,
): ViewBox {
  const part = (kind: "connections" | "instances", id: string, description: string) => {
    const g = svg("g", {"data-cross-member": id, class: "cross-member", "aria-label": description});
    g.append(svg("title", {}, description));
    activate(g, () => pick(kind, id));
    canvas.append(g);
    return g;
  };
  const label = (x: number, y: number, text: string, size: number, fill = "var(--ink)") =>
    svg("text", {x, y, fill, "font-size": size, class: "cross-label"}, text);
  const conductor = (id: string, x: number, y: number, r: number, inside: boolean) => {
    const attrs = idx.conductors.get(id)?.attributes;
    const name = PF.connectionName(idx, id);
    const colour = PF.wireColour(attrs?.colour);
    const g = part(
      "connections",
      id,
      [name, colour.label, quantity(attrs?.gauge), attrs?.pair].filter(Boolean).join(" · "),
    );
    const [base = "#858585", ...stripes] = colour.colours;
    g.append(svg("circle", {cx: x, cy: y, r, fill: base, class: "cross-outline"}));
    // Keep the centre clear for the core number. Stripes occupy opposite
    // arcs of the insulation, bounded by the same circle.
    for (const [i, fill] of stripes.entries()) {
      const edge = y + (i === 0 ? -0.55 : 0.55) * r;
      const half = r * Math.sqrt(1 - 0.55 ** 2);
      g.append(
        svg("path", {
          d: `M${x - half},${edge} A${r},${r} 0 0 ${i === 0 ? 1 : 0} ${x + half},${edge}Z`,
          fill,
          "pointer-events": "none",
        }),
      );
    }
    const text = short(inside ? localName(name) : name, 7);
    g.append(label(x, y, text, Math.min(11, r * 1.08, (r * 2.7) / (text.length + 1)), lettering(base)));
  };
  const cable = (m: Member, x: number, y: number, r: number) => {
    const ids = m.conductors || [];
    const screens = ids.filter(id => Array.isArray(idx.conductors.get(id)?.attributes?.encloses));
    const cores = ids.filter(id => !screens.includes(id));
    const name = localName(m.path);
    const jacket = part(
      "instances",
      m.path,
      [name, m.diameter ? `Ø ${m.diameter} mm` : ""].filter(Boolean).join(" · "),
    );
    jacket.append(svg("circle", {cx: x, cy: y, r, fill: "var(--surface)", class: "cross-outline"}));
    const rim = (r * 0.18) / Math.max(1, screens.length);
    for (const [i, id] of screens.entries()) {
      const screen = part("connections", id, `${PF.connectionName(idx, id)} · Screen`);
      const ring = svg("circle", {
        cx: x,
        cy: y,
        r: r - (i + 0.65) * rim,
        fill: "none",
        stroke: "var(--frame)",
        "stroke-width": rim * 0.82,
        class: "cross-screen",
      });
      screen.append(ring);
    }
    const radius = r * (screens.length ? 0.76 : 0.94);
    const text = short(name, 9);
    jacket.append(label(x, y - radius * 0.65, text, Math.min(13, radius * 0.32, (radius * 1.7) / text.length)));
    for (const d of pack(cores, () => 1)) {
      const size = radius * 0.68;
      conductor(d.item, x + d.x * size, y + radius * 0.24 + d.y * size, d.r * size * 0.93, true);
    }
  };

  if (!cut.cable)
    canvas.append(
      svg("circle", {
        r: 78,
        fill: "var(--surface)",
        stroke: cut.cover ? "var(--electrical)" : "var(--frame)",
        "stroke-width": cut.cover ? 4 : 1,
        "stroke-dasharray": cut.cover ? "none" : "3 3",
      }),
    );
  const known = cut.members.every(m => m.diameter && m.diameter > 0);
  for (const {item, x, y, r} of pack(cut.members, m => (known ? m.diameter! : m.kind === "cable" ? 2 : 1))) {
    if (item.kind === "cable") cable(item, 74 * x, 74 * y, r * 71);
    else conductor(item.path, 74 * x, 74 * y, r * 71, false);
  }
  const caption = (y: number, text: string, emphasis = false) =>
    svg("text", {x: 98, y, class: emphasis ? "cross-title" : "cross-note"}, text);
  canvas.append(
    caption(-32, short(cut.name, 17), true),
    caption(-12, "Cross-section"),
    caption(10, cut.diameter ? `${cut.cable ? "" : "Est. "}Ø ${cut.diameter} mm` : "Ø unknown", true),
    caption(30, cut.cover ? short(cut.cover, 18) : cut.cable ? "Jacket" : "Bundle"),
    caption(50, "Illustrative"),
  );
  return [-82, -82, 300, 164];
}

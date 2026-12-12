/* A part's physical view, drawn wherever it is read: the sidebar's
 * picture of a part, a face on a cabinet's plate, a part on a loom.
 *
 * The drawings and the sidebar draw a view the same way, so a port is
 * the same mark in each: its region, outlined in the colours of its conductors and
 * marked while its node is followed. Nothing here touches the page until
 * a view is drawn.
 */
import type {Port} from "./design.gen.ts";
import * as PF from "./model.ts";
import {activate, paintView, svg} from "./ui.ts";

/** What drawing a view reads of the page: what is followed and in which
 * build, the domains shown, and the build a part is read from. */
export interface Reader {
  readonly highlight: {readonly snapshot: string; readonly ports: ReadonlySet<string>};
  readonly current: PF.Index;
  readonly old: PF.Index | null;
  readonly domains: ReadonlySet<string>;
  snapshotFor(kind: string, id: string): PF.Index;
}

/** How a view is drawn where it stands: from which build, only the
 * ports of the domains shown or of one domain, and what a port pressed
 * does. */
export interface Drawing {
  idx?: PF.Index;
  filterDomains?: boolean;
  domain?: string | null;
  onPort?: ((port: Port) => void) | null;
}

const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

// Paint a wired pin's rim with its conductors in landing order.
// Hard stops keep tracers distinct on both sides of the outline.
let gradients = 0;
type Band = [from: number, to: number, ink: string];
function pinStroke(canvas: Element, conductors: Extract<PF.OnPin, {kind: "wired"}>["conductors"]): string {
  const bands: Band[] = [];
  // Adjacent bands of the same colour share a stop.
  const band = (from: number, to: number, ink: string) => {
    const last = bands.at(-1);
    if (last && last[2] === ink) last[1] = to;
    else bands.push([from, to, ink]);
  };
  conductors.forEach(({colour}, n) => {
    const share = 1 / conductors.length,
      from = n * share,
      to = from + share;
    const [base = "var(--wire-unknown)", ...tracers] = colour.inks || [];
    if (!tracers.length) return band(from, to, base);
    const third = share / 3,
      each = third / tracers.length;
    band(from, from + third, base);
    tracers.forEach((ink, k) => band(from + third + k * each, from + third + (k + 1) * each, ink));
    band(to - third, to, base);
  });
  if (bands.length === 1) return bands[0][2];
  const id = `pin-stroke-${++gradients}`;
  const gradient = svg("linearGradient", {id, class: "pin-stroke"});
  for (const [from, to, ink] of bands)
    for (const offset of [from, to]) gradient.appendChild(svg("stop", {offset, style: `stop-color:${ink}`}));
  canvas.appendChild(gradient);
  return `url(#${id})`;
}
// What a pin says under the pointer: each conductor on it and its
// colour, or that the sheet left it free.
function pinTitle(idx: PF.Index, on: PF.OnPin): string {
  if (on.kind === "not-connected") return "NotConnected()";
  if (on.kind !== "wired") return "";
  return on.conductors
    .map(({id, colour}) =>
      [PF.connectionName(idx, id), colour.colours.length ? colour.label : ""].filter(Boolean).join(" "),
    )
    .join("\n");
}

/** A physical view: its art, its landmarks, and a region per port. A
 * port is marked while its node is highlighted. Where the view is drawn
 * to be read (the sidebar's picture, a face on a cabinet's plate) a port
 * is also a control, and `onPort` says what clicking it does. */
export function drawPhysical(
  ctx: Reader,
  canvas: Element,
  chosen: PF.ViewDef,
  path: string,
  {idx = ctx.snapshotFor("instances", path), filterDomains = false, domain = null, onPort = null}: Drawing = {},
): void {
  paintView(chosen, canvas, region => {
    const port = idx.ports.get(`${path}:${region.port}`);
    if (filterDomains && port && !ctx.domains.has(port.domain)) return null;
    if (domain && port && port.domain !== domain) return null;
    const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
    const followed = port && traced === idx && ctx.highlight.ports.has(port.id);
    const on = port ? PF.onPin(idx, port) : null;
    const state = on?.kind === "wired" ? "wired" : on?.kind === "not-connected" ? "spare" : "";
    return shape => {
      shape.setAttribute("class", `pin-region ${port?.domain || ""} ${state} ${followed ? "highlight" : ""}`);
      if (on) shape.dataset.pin = on.kind;
      if (on?.kind === "wired") {
        shape.style.setProperty("--pin", pinStroke(canvas, on.conductors));
        shape.dataset.colours = on.conductors
          .map(({colour}) => (colour.colours.length ? colour.label : "unspecified"))
          .join(" ");
      }
      if (on && on.kind !== "neutral") shape.appendChild(svg("title", {}, pinTitle(idx, on)));
      if (port) shape.dataset.portId = port.id;
      if (port && onPort && port.net) {
        activate(shape, (event?: Event) => {
          event?.stopPropagation();
          onPort(port);
        });
        shape.setAttribute("aria-label", `${capital(PF.words(port.domain).port)} ${region.port}`);
      }
    };
  });
}

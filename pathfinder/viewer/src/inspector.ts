/* A part's physical view, drawn wherever it is read: the sidebar's
 * picture of a part, a face on a cabinet's plate, a part on a loom.
 *
 * The drawings and the sidebar draw a view the same way, so a port is
 * the same mark in each: its region, marked while its node is followed.
 * Nothing here touches the page until a view is drawn.
 */
import type {Port} from "./design.gen.ts";
import * as PF from "./model.ts";
import {activate, paintView} from "./ui.ts";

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
    return shape => {
      shape.setAttribute("class", `pin-region ${port?.domain || ""} ${followed ? "highlight" : ""}`);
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

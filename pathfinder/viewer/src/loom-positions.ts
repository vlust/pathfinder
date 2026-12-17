import type {Context} from "./context.ts";
import type {Harness, Formboard} from "./design.gen.ts";
import {aspects, type Index, type LoomPoint} from "./model.ts";
import {$, button, el, localName, svg} from "./ui.ts";

type Pt = [number, number];
type Pins = Map<string, Pt>;
interface Arrangement {
  editing: boolean;
  pins: Pins;
  undo: Pins[];
}
// Keep edits private to this build, independent of selection and tracing.
// Saving writes the same sidecar the solver reads, including any existing
// authored spans. Never bake automatic coordinates into the design.
const arrangements = new WeakMap<Harness, Arrangement>();

function download(idx: Index, harness: Harness, sheet: string, pins: Pins) {
  const board: Formboard = idx.design.layouts?.formboards?.[sheet] ?? {units: "mm", nodes: {}};
  const moved = Object.entries(harness.nodes).flatMap(([id, node]) => {
    const at = pins.get(node?.instance || id);
    return at ? [[id, {...board.nodes[id], at}]] : [];
  });
  const result = {...board, nodes: {...board.nodes, ...Object.fromEntries(moved)}};
  const link = el("a");
  link.download = `${localName(sheet).replace(/\.star$/, "")}.formboard.json`;
  link.href = URL.createObjectURL(new Blob([`${JSON.stringify(result, null, 2)}\n`], {type: "application/json"}));
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

export function positions(ctx: Pick<Context, "redraw">, idx: Index, harness: Harness, points: LoomPoint[]) {
  const state: Arrangement = arrangements.get(harness) ?? {editing: false, pins: new Map(), undo: []};
  arrangements.set(harness, state);
  const owner = idx.instances.get(harness.assembly);
  const local = aspects(owner)["pf.location"];
  const sheet = local ? owner?.type?.replace(/\.star$/, () => `.${local}.star`) : owner?.type;
  const host = $("view-controls");
  const controls = el("div", undefined, "loom-tools");
  const toggle = button(state.editing ? "Done" : "Arrange", () => {
    state.editing = !state.editing;
    ctx.redraw();
  });
  toggle.title = "Drag connectors and breakouts to rearrange this diagram. Section lengths stay fixed.";
  toggle.setAttribute("aria-pressed", String(state.editing));
  controls.append(toggle);
  if (state.editing && state.undo.length)
    controls.append(
      button("Undo", () => {
        state.pins = state.undo.pop()!;
        ctx.redraw();
      }),
    );
  if (state.pins.size) {
    if (state.editing)
      controls.append(
        button("Reset", () => {
          state.undo.push(state.pins);
          state.pins = new Map();
          ctx.redraw();
        }),
      );
    if (sheet) {
      const save = button("Download positions", () => download(idx, harness, sheet, state.pins));
      save.title = `Save the downloaded file beside ${sheet} to keep these positions on rebuild.`;
      controls.append(save);
    }
  }
  host.title = "";
  host.replaceChildren(controls);
  host.hidden = false;
  const location = (point: LoomPoint): Pt => state.pins.get(point.leads?.[0] || point.id) ?? point.at;
  // Keep the original frame stable when a boundary point moves inward.
  const coordinates = points.flatMap(point => [point.at, location(point)]);
  const bounds = {
    minX: Math.min(...coordinates.map(p => p[0])),
    maxX: Math.max(...coordinates.map(p => p[0])),
    minY: Math.min(...coordinates.map(p => p[1])),
    maxY: Math.max(...coordinates.map(p => p[1])),
  };
  function bind(group: SVGGElement, point: LoomPoint, origin: Pt, neighbours: Pt[]) {
    if (!state.editing) return;
    group.classList.add("loom-movable");
    group.removeAttribute("data-open");
    group.addEventListener("pointerdown", event => {
      if (event.button !== 0 || !event.isPrimary) return;
      const matrix = group.getScreenCTM()?.inverse();
      if (!matrix) return;
      event.stopPropagation();
      const start = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix);
      const original = group.getAttribute("transform") || "";
      const guides = svg("g", {class: "loom-guides"});
      group.before(guides);
      const delta = (e: PointerEvent): Pt => {
        const cursor = new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix);
        return [Math.round(cursor.x - start.x), Math.round(cursor.y - start.y)];
      };
      const move = (e: PointerEvent) => {
        if (e.pointerId !== event.pointerId) return;
        const [dx, dy] = delta(e);
        group.setAttribute("transform", `translate(${dx},${dy}) ${original}`);
        guides.replaceChildren(
          ...neighbours.map(([u, v]) =>
            svg("line", {x1: origin[0] - u, y1: origin[1] - v, x2: origin[0] + dx, y2: origin[1] + dy}),
          ),
        );
      };
      const finish = (e: PointerEvent) => {
        if (e.pointerId !== event.pointerId) return;
        group.removeEventListener("pointermove", move);
        group.removeEventListener("pointerup", finish);
        group.removeEventListener("lostpointercapture", finish);
        guides.remove();
        if (original) group.setAttribute("transform", original);
        else group.removeAttribute("transform");
        if (e.type !== "pointerup" || Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < 3) return;
        const [x, y] = location(point),
          [dx, dy] = delta(e);
        state.undo.push(state.pins);
        state.pins = new Map(state.pins);
        for (const id of point.leads || [point.id]) state.pins.set(id, [x + dx, y + dy]);
        ctx.redraw();
      };
      group.addEventListener("pointermove", move);
      group.addEventListener("pointerup", finish);
      group.addEventListener("lostpointercapture", finish);
      group.setPointerCapture(event.pointerId);
    });
  }
  return {location, bounds, bind};
}

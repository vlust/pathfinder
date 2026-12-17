/* What every panel and drawing reads: the state as one object.
 *
 * Nothing here is a copy. Each getter reads its signal, so a drawing run
 * inside an effect redraws when what it read changes, and a drawing and
 * the sidebar can never disagree about what is selected. The verbs are
 * the actions. The few hooks a drawing calls back into the page through
 * (`finish`, `setLayout`, `stale`, `redraw`) are installed by the shell.
 */
import * as Actions from "./actions.ts";
import * as PFLayout from "./layout.ts";
import * as PF from "./model.ts";
import * as PFScene from "./scene.ts";
import * as PFSource from "./source.tsx";
import {
  build,
  followed,
  freshness,
  indexes,
  lastDrawing,
  marked,
  scope,
  selected,
  shownDomain,
  shownDomains,
  opened,
  openInterfaces,
  owner,
  type View,
  view,
} from "./state.ts";

type Index = PF.Index;
export type ChangeState = "" | "added" | "removed" | "changed";

const mark = (kind: string, id: string): ChangeState => indexes.value.changes[kind as PF.Kind]?.get(id) || "";
function stateOf(kind: string, ids: string[]): ChangeState {
  const states = ids.map(id => mark(kind, id));
  return states.includes("added")
    ? "added"
    : states.includes("removed")
      ? "removed"
      : states.includes("changed")
        ? "changed"
        : "";
}
const edgeState = (edge: {connections: string[]; nets: string[]}) => {
  const {current, old} = indexes.value;
  return (
    stateOf("connections", edge.connections) ||
    stateOf("nets", edge.nets) ||
    stateOf(
      "nodes",
      edge.nets.map(n => current.netNode.get(n)?.id || old?.netNode.get(n)?.id || ""),
    )
  );
};
/** The nearest assembly around some hardware that has authored a layout. */
function assemblyWithLayout(path: string) {
  const {merged} = indexes.value;
  let at = merged.instances.get(path)?.parent;
  while (at) {
    if (PF.laidOut(merged, at)) return at;
    at = merged.instances.get(at)?.parent;
  }
  return null;
}
/** One schematic projection per build, scope and domain. */
let projected: {key: unknown[]; value: PF.Schematic} | null = null;
function projection() {
  const key = [indexes.value, scope.value, shownDomain.value, opened.value, openInterfaces.value];
  if (!projected || key.some((one, n) => one !== projected?.key[n]))
    projected = {
      key,
      value: PF.projectSchematic(
        indexes.value.merged,
        scope.value,
        shownDomain.value,
        opened.value,
        openInterfaces.value,
      ),
    };
  return projected.value;
}
/** The path the selection stands at: the instance, or what owns it. */
function selectionPath() {
  const one = selected.value,
    {merged} = indexes.value;
  if (one.kind === "none") return null;
  if (one.kind === "boundary") return merged.boundaries.get(one.id)?.scope || scope.value;
  if (one.kind === "section" || one.kind === "mounting") return one.scope;
  if (one.kind === "instances") return one.id;
  return owner(merged, one.kind, one.id);
}
/** Whether a part a drawing shows is the selection: the part selected,
 * or a part, however deep, of the module selected. A module picked on the
 * schematic so lights every part of it a layout places. The open module,
 * or one above it, is no part of what is drawn and lights nothing. */
function selects(path: string) {
  const one = selected.value;
  if (one.kind !== "instances") return false;
  return one.id === path || (PF.within(path, one.id) && !PF.within(scope.value, one.id));
}
const QUIET = {
  nets: new Set<string>(),
  ports: new Set<string>(),
  connections: new Set<string>(),
  instances: new Set<string>(),
  followed: null,
  kind: "nets",
  snapshot: "current",
} as const;
/** What is followed, as the drawings light it. */
function highlight() {
  const trace = followed.value;
  if (!trace) return QUIET;
  return {...trace, followed: trace.id};
}

export const ctx = {
  get design() {
    return build.value.design;
  },
  get sources() {
    return build.value.sources;
  },
  get current(): Index {
    return indexes.value.current;
  },
  get old(): Index | null {
    return indexes.value.old;
  },
  get merged(): Index {
    return indexes.value.merged;
  },
  get changes() {
    return indexes.value.changes;
  },
  get affected() {
    return indexes.value.affected;
  },
  get scope() {
    return scope.value;
  },
  get selected() {
    return selected.value;
  },
  get domains() {
    return shownDomains.value;
  },
  get domain() {
    return shownDomain.value;
  },
  get view() {
    return view.value;
  },
  get lastDrawing() {
    return lastDrawing.value;
  },
  get freshness() {
    return freshness.value;
  },
  get highlight() {
    return highlight();
  },
  get marked() {
    return marked.value;
  },
  mark,
  stateOf,
  edgeState,
  assemblyWithLayout,
  projection,
  selectionPath,
  selects,
  netLabel: (id: string) => PF.netName(indexes.value.merged, id, scope.value),
  snapshotFor: Actions.snapshotFor,
  drawnOpen: (path: string) => PF.drawnOpen(indexes.value.merged, path, opened.value),
  select: Actions.select,
  pick: Actions.pick,
  selectAspect: Actions.selectAspect,
  selectSection: Actions.selectSection,
  selectAccess: Actions.selectAccess,
  clearSelection: Actions.clearSelection,
  followNet: Actions.followNet,
  followPort: Actions.followPort,
  pickPort(id: string) {
    const port = indexes.value.merged.ports.get(id);
    if (!port) return;
    ctx.select("instances", port.instance);
    Actions.followPort(port.net, [id]);
  },
  followSignal: Actions.followSignal,
  enter: Actions.enter,
  locateOnSheet: Actions.locateOnSheet,
  setView: Actions.setView,
  toggleFrame: Actions.toggleFrame,
  toggleInterface: Actions.toggleInterface,
  reportState: Actions.reportState,
  updateReport: Actions.updateReport,
  selectFinding: Actions.selectFinding,
  // The shell's hooks, installed when the page starts.
  // A drawing whose geometry survives a selection or trace change can
  // supply the small update to run in place of another render.
  finish(_ticket: number, _data?: Record<string, string>, _refresh?: () => void) {},
  setLayout(_size: {width: number; height: number}) {},
  stale: (_ticket: number) => false,
  redraw() {},
  redetail() {},
  locate() {},
};
export type Context = typeof ctx;

/** A view is offered where choosing it shows something: Layout only
 * where the scope has a layout to draw, 3D where the build made a scene,
 * Source where its sheet was kept. */
export function offered(name: View, path = scope.value, entering = false) {
  if (name === "schematic") return !PF.aspects(indexes.value.merged.instances.get(path))["pf.location"];
  if (name === "source") return PFSource.available(ctx, path);
  if (name === "scene") return PFScene.available(indexes.value.merged, path);
  if (name !== "layout") return true;
  const layout = PFLayout.seenIn(ctx, path);
  // Entering a module must take the reader inside it, even when its only
  // physical representation is a highlighted part of the parent drawing.
  return (
    layout.chosen.provider !== "none" &&
    (!entering || (layout.at === path && layout.chosen.availability !== "unavailable"))
  );
}

// Layout sheets are also used independently by the manufacturing document.
// Only the engineering viewer supplies redraw for editing a loom's positions.
export type PhysicalContext = Pick<
  Context,
  | "scope"
  | "current"
  | "old"
  | "snapshotFor"
  | "mark"
  | "selects"
  | "pick"
  | "select"
  | "selectSection"
  | "selectAspect"
  | "setLayout"
  | "finish"
> & {
  domains: ReadonlySet<string>;
  selected: {kind: string; id?: string};
  highlight: {snapshot: string; ports: ReadonlySet<string>; connections: ReadonlySet<string>};
  pickPort?: (id: string) => void;
  redraw?: () => void;
};

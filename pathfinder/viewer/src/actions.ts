/* What the reader (or an agent) can do, each as the state it sets.
 *
 * An action changes signals in state.ts and nothing else: it never draws,
 * never touches the page. Whatever reads the signals it sets redraws on
 * its own. Several signals set together are set in one batch, so nothing
 * draws a state halfway between two.
 */
import {batch} from "@preact/signals";
import * as PF from "./model.ts";
import {
  build,
  domain,
  expanded,
  followed,
  freshReport,
  freshness,
  indexes,
  isView,
  lastDrawing,
  marked,
  NOTHING,
  opened,
  openInterfaces,
  REPORTS,
  type ReportState,
  reportKey,
  reports,
  reportsChanged,
  type Selection,
  type SelectionKind,
  type Sources,
  scope,
  selected,
  type Trace,
  traceOpen,
  traceShows,
  type View,
  view,
  type Freshness,
  type Domain,
} from "./state.ts";
import type {Built} from "./design.gen.ts";
import {offered} from "./context.ts";

type Index = ReturnType<typeof PF.index>;

// --- What a pick follows ----------------------------------------------------
const snapshotOf = (idx: Index): Trace["snapshot"] => (idx === indexes.value.old ? "previous" : "current");
function reachUp(idx: Index, paths: Iterable<string | null | undefined>) {
  const reached = new Set<string>();
  for (let path of paths)
    while (path) {
      reached.add(path);
      path = idx.instances.get(path)?.parent;
    }
  return reached;
}
/** The build a thing is read from: the one before where it was removed. */
export function snapshotFor(kind: string, id: string): Index {
  const {current, old, changes} = indexes.value;
  return changes[kind as PF.Kind]?.get(id) === "removed" && old ? old : current;
}
/** Following a node: everything it reaches, wherever it goes, and every
 * connection that builds one of its nets. */
function nodeTrace(trace: Trace): Trace {
  const nets = trace.rootNets;
  if (trace.direct || !nets?.length) return trace;
  const idx = trace.snapshot === "previous" ? indexes.value.old : indexes.value.current;
  if (!idx) return trace;
  const lit = new Set<string>(),
    ports = new Set<string>(),
    connections = new Set<string>();
  for (const net of nets) {
    const node = idx.netNode.get(net);
    for (const n of node?.nets || [net]) lit.add(n);
    if (node) for (const p of node.ports) ports.add(p);
    else for (const port of PF.portsByNet(idx).get(net) || []) ports.add(port.id);
  }
  for (const net of lit) for (const id of idx.netConnections.get(net) || []) connections.add(id);
  if (!lit.size || !nets[0]) return trace;
  const instances = reachUp(idx, [
    ...[...ports].map(id => idx.ports.get(id)?.instance),
    ...[...connections].map(id => idx.conductors.get(id)?.cable),
  ]);
  return {
    kind: "nets",
    id: nets[0],
    rootNets: nets,
    direct: trace,
    snapshot: trace.snapshot,
    nets: lit,
    ports,
    connections,
    instances,
  };
}
// A local selection lights only its own connections and their two ends.
// Keep the starting nets separately for an explicit Trace, since lighting
// those nets now would include other wires on the same circuit.
function localTrace(
  idx: Index,
  rootNets: string[],
  connections: Set<string>,
  ports = new Set<string>(),
  nets = new Set<string>(),
): Trace {
  const cables: string[] = [];
  for (const id of connections) {
    const one = idx.conductors.get(id);
    if (!one) continue;
    if (one.cable) cables.push(one.cable);
    for (const end of [one.a, one.b]) for (const port of end.lands) ports.add(port);
  }
  for (const net of nets) for (const port of PF.portsByNet(idx).get(net) || []) ports.add(port.id);
  const instances = reachUp(idx, [...cables, ...[...ports].map(port => idx.ports.get(port)?.instance)]);
  return {kind: "nets", id: rootNets[0], rootNets, snapshot: snapshotOf(idx), nets, ports, connections, instances};
}
/** A connection alone, including its landings. */
export function conductorTrace(idx: Index, id: string): Trace {
  const one = idx.conductors.get(id);
  const net = idx.connections.get(id)?.net || one?.a.net || one?.b.net;
  return {...localTrace(idx, net ? [net] : [], new Set([id])), kind: "connections", id};
}
function netTrace(idx: Index, net: string): Trace {
  return localTrace(idx, [net], new Set(idx.netConnections.get(net)), new Set(), new Set([net]));
}
/** One step from a port. A pin can have several conductors. A module
 * boundary can instead name the visible connections on this sheet. */
export function portTrace(net: string, pins: readonly string[], visible?: readonly string[]) {
  const idx = pins.length ? snapshotFor("ports", pins[0]) : snapshotFor("nets", net);
  const connections = new Set(visible ?? pins.flatMap(port => (idx.atPort.get(port) || []).map(at => at.id)));
  return localTrace(idx, [net], connections, new Set(pins), new Set(connections.size ? [] : [net]));
}
export function followPort(net: string, pins: readonly string[], visible?: readonly string[]) {
  followed.value = portTrace(net, pins, visible);
}
/** Following a signal: every pin and connection that carries any field of
 * it, and the nets wholly on it. */
export function signalTrace(idx: Index, id: string): Trace {
  const members = PF.signalMembers(idx, id);
  const instances = reachUp(idx, [
    ...[...members.ports].map((port: string) => idx.ports.get(port)?.instance),
    ...[...members.connections].map((one: string) => idx.conductors.get(one)?.cable),
  ]);
  return {kind: "signals", id, snapshot: snapshotOf(idx), ...members, instances};
}
// A terminal can span several independent levels. Collect the wires at
// its clamps, without stepping through a jumper or an internal join.
export function traceOfPick(kind: string, id: string): Trace | null | undefined {
  const idx = snapshotFor(kind, id);
  if (kind === "connections") return conductorTrace(idx, id);
  if (kind === "nets") return netTrace(idx, id);
  const instance = idx.instances.get(id);
  if (kind !== "instances" || instance?.kind !== "component") return;
  const ports = idx.instancePorts.get(id) || [];
  const part = PF.aspects(instance).part;
  const terminal =
    part?.kind === "terminal-block" || (Array.isArray(part?.kinds) && part.kinds.includes("terminal-block"));
  const nodeOf = (net: string) => idx.netNode.get(net)?.id ?? net;
  // A device on several nodes still needs a pin selection.
  if (!terminal && new Set(ports.map(port => nodeOf(port.net))).size !== 1) return;
  const landed = new Set<string>();
  const starts = new Map<string, string>();
  for (const port of ports) {
    for (const {id} of idx.atPort.get(port.id) || []) {
      if (terminal && idx.conductors.get(id)?.by !== "conductor") continue;
      landed.add(id);
      starts.set(nodeOf(port.net), port.net);
    }
  }
  if (landed.size) return localTrace(idx, [...starts.values()], landed);
  if (!ports.length) return null;
  // A block connected only by a jumper has no local wires to light.
  // Its circuits are still available to Trace.
  if (terminal) {
    for (const port of ports) starts.set(nodeOf(port.net), port.net);
    return localTrace(idx, [...starts.values()], landed);
  }
  return localTrace(idx, [ports[0].net], landed, new Set(ports.map(p => p.id)));
}

// --- Selecting ---------------------------------------------------------------
/** A selection names one thing and keeps any linked net local. */
export function select(kind: SelectionKind, id: string, net: string | null = null) {
  batch(() => {
    if (kind === "connections") followed.value = conductorTrace(snapshotFor(kind, id), id);
    else if (net) followed.value = netTrace(snapshotFor("nets", net), net);
    selected.value = {kind, id} as Selection;
  });
}
/** A click on a drawing or in the tree selects the item and lights its immediate connections. */
export function pick(kind: SelectionKind, id: string) {
  batch(() => {
    const trace = traceOfPick(kind, id);
    if (trace !== undefined) followed.value = trace;
    selected.value = {kind, id} as Selection;
  });
}
/** Mounting hardware: part of a layout with no instance of its own. */
export function selectAspect(selection: Selection) {
  selected.value = selection;
}
/** A section of a harness's formboard. */
export function selectSection(harness: string, id: string, net: string | null = null) {
  batch(() => {
    if (net) followed.value = netTrace(snapshotFor("nets", net), net);
    selected.value = {kind: "section", id, scope: harness};
  });
}
/** A place a module is reached from outside: the one part that provides
 * it, or else the module whose boundary it is. */
export function selectAccess(id: string) {
  const {merged} = indexes.value;
  const access = merged.boundaries.get(id);
  if (!access) return;
  pick(
    "instances",
    access.owners.length === 1 && merged.instances.has(access.owners[0]) ? access.owners[0] : access.scope,
  );
}
export function clearSelection() {
  if (selected.value.kind !== "none") selected.value = NOTHING;
}

// --- Following ----------------------------------------------------------------
export function followNet(id: string) {
  followed.value = netTrace(snapshotFor("nets", id), id);
}
export function followConnection(id: string) {
  followed.value = conductorTrace(snapshotFor("connections", id), id);
}
/** A signal pressed: followed, its part selected and its trace opened. */
export function followSignal(id: string) {
  const {current, old} = indexes.value;
  const idx = current.signals.has(id) ? current : old?.signals.has(id) ? old : null;
  if (!idx) return;
  batch(() => {
    followed.value = signalTrace(idx, id);
    selected.value = {kind: "instances", id: idx.signals.get(id)!.instance};
    traceOpen.value = true;
  });
}
/** Stopping following changes nothing else. */
export function stopFollowing() {
  batch(() => {
    followed.value = null;
    traceOpen.value = false;
  });
}
// A second T on the same target must restore its direct connections.
// Different pins can share both the same net and the same part.
function sameDirect(a: Trace, b: Trace) {
  const same = (left: ReadonlySet<string>, right: ReadonlySet<string>) =>
    left.size === right.size && [...left].every(id => right.has(id));
  return (
    a.kind === b.kind &&
    a.id === b.id &&
    a.snapshot === b.snapshot &&
    same(a.connections, b.connections) &&
    same(a.ports, b.ports)
  );
}
/** Trace under the pointer without changing the inspector selection. */
export function traceShortcut(hovered: Trace | null | undefined, showWindow: boolean) {
  batch(() => {
    const direct = followed.value?.direct;
    if (hovered?.rootNets?.length && (!direct || !sameDirect(direct, hovered))) followed.value = hovered;
    if (showWindow) openTrace();
    else toggleNode();
  });
}
/** T switches the highlight in place. A fresh pick replaces both scopes. */
export function toggleNode() {
  const trace = followed.value;
  if (trace) followed.value = trace.direct ?? nodeTrace(trace);
}
export const openTrace = () => {
  const trace = followed.value;
  if (!trace) return;
  batch(() => {
    followed.value = nodeTrace(trace);
    traceOpen.value = true;
  });
};
export const closeTrace = () => {
  traceOpen.value = false;
};
export function showTraceAs(shows: "drawing" | "table") {
  traceShows.value = shows;
}

// --- Where the reader is ---------------------------------------------------
/** Open a module's sheet. */
export function enter(path: string) {
  const instance = indexes.value.merged.instances.get(path);
  if (!instance) return;
  batch(() => {
    scope.value = path;
    selected.value = NOTHING;
    if (!offered(view.value, path, true)) {
      if (offered("schematic", path)) view.value = lastDrawing.value = "schematic";
      else if (offered("layout", path, true)) view.value = lastDrawing.value = "layout";
      else view.value = "bom";
    }
  });
}
/** Locate a component outside the current drawing on its own sheet.
 * Keep the selection and any followed node as the sheet changes. */
export function locateOnSheet() {
  const part = selected.value;
  if (part.kind !== "instances") return;
  const idx = indexes.value.merged;
  const parent = PF.sheetOf(idx.instances.get(part.id));
  if (!parent) return;
  const domains = PF.instanceDomains(idx, part.id);
  batch(() => {
    scope.value = parent;
    view.value = lastDrawing.value = "schematic";
    if (domains.length && !domains.includes(domain.value)) domain.value = domains[0];
  });
}
/** Change the question, never the answer found: the selection and the
 * followed node stay. */
export function setView(name: View) {
  if (!isView(name) || !offered(name) || name === view.value) return;
  batch(() => {
    view.value = name;
    if (!REPORTS.has(name)) lastDrawing.value = name;
  });
}
export function setDomain(next: Domain) {
  if ((PF.DOMAINS as readonly string[]).includes(next)) domain.value = next;
}
export function toggleExpanded(path: string, open = !expanded.value.has(path)) {
  const next = new Set(expanded.value);
  if (open) next.add(path);
  else next.delete(path);
  expanded.value = next;
}
/** Expand every branch above a path, so its row shows. */
export function expandTo(path: string) {
  const {merged} = indexes.value;
  const next = new Set(expanded.value);
  for (let at = merged.instances.get(path)?.parent; at; at = merged.instances.get(at)?.parent) next.add(at);
  expanded.value = next;
}
export function toggleInterface(id: string) {
  const next = new Set(openInterfaces.value);
  if (!next.delete(id)) next.add(id);
  openInterfaces.value = next;
}
/** Draw a module open or closed in place. */
export function toggleFrame(path: string) {
  opened.value = new Map(opened.value).set(path, !PF.drawnOpen(indexes.value.merged, path, opened.value));
}
/** The modules standing on this sheet that can be drawn open in place. */
export const sheetModules = () =>
  indexes.value.merged.design.instances.filter(
    one => PF.onSheet(indexes.value.merged, scope.value, one) && one.kind === "module",
  );
/** The modules drawn closed on this sheet, by how deep they stand. */
export function closedLevels() {
  const {merged} = indexes.value;
  const levels: {path: string}[][] = [];
  const walk = (parent: string, depth: number) => {
    for (const one of merged.design.instances) {
      if (one.kind !== "module" || !PF.onSheet(merged, parent, one)) continue;
      if (PF.drawnOpen(merged, one.path, opened.value)) walk(one.path, depth + 1);
      else (levels[depth] ||= []).push(one);
    }
  };
  walk(scope.value, 0);
  return levels.filter(Boolean);
}
/** Collapse all closes every module on the sheet; Expand opens the
 * shallowest still closed, one level per press. */
export function drawAll(open: boolean) {
  const modules = open ? closedLevels()[0] || [] : sheetModules();
  const next = new Map(opened.value);
  for (const one of modules)
    if (PF.drawnOpen(indexes.value.merged, one.path, opened.value) !== open) next.set(one.path, open);
  opened.value = next;
}

// --- Reports -------------------------------------------------------------------
export function reportState<T extends ReportState = ReportState>(path = scope.value, name = view.value): T {
  const key = reportKey(path, name);
  if (!reports.has(key)) reports.set(key, freshReport(name));
  return reports.get(key) as T;
}
/** Change a report's own state, its sort or its filter, and draw it again. */
export function updateReport(next: Partial<ReportState>, path = scope.value, name = view.value) {
  Object.assign(reportState(path, name), next);
  reportsChanged.value++;
}
export function selectFinding(row: {id: string; current?: unknown; previous?: unknown}) {
  const {current, old} = indexes.value;
  const state = reportState(scope.value, "validation") as {expanded: string | null};
  updateReport(
    state.expanded === row.id
      ? {expanded: null, retained: null}
      : {expanded: row.id, retained: {finding: row.current || row.previous, index: row.current ? current : old}},
    scope.value,
    "validation",
  );
}

// --- Marks -------------------------------------------------------------------------
/** Mark a set of items, by build id, to be seen together. */
export function markItems(ids: Iterable<string>) {
  marked.value = new Set(ids);
}
export function clearMarks() {
  if (marked.value.size) marked.value = new Set();
}

// --- The build -------------------------------------------------------------------
/** A build read: the one shown, the one before it, and their sheets. What
 * the reader had open stays open where the new build still has it. */
export function loadBuild(design: Built, sources: Sources | null, previous: Built | null = build.value.previous) {
  batch(() => {
    build.value = {design, previous, sources: sources ?? build.value.sources};
    const {merged} = indexes.value;
    if (!merged.instances.has(scope.value)) scope.value = design.root;
    const kept = selectionKept(selected.value);
    if (!kept) selected.value = NOTHING;
    followed.value = null;
    expanded.value = new Set([...expanded.value].filter(path => merged.instances.has(path)));
  });
}
/** Whether the build still has what a selection names. */
export function selectionKept(one: Selection): boolean {
  const {merged} = indexes.value;
  if (one.kind === "none") return true;
  if (one.kind === "mounting") {
    // A rail, a duct or a bracket survives when the layout still has it.
    const arranged = merged.arrangements.get(one.scope);
    const [what, id] = one.id.split(/:(.*)/s);
    return !!(what === "rail"
      ? arranged?.rails?.[id]
      : what === "duct"
        ? arranged?.ducts?.[id]
        : what === "unit"
          ? arranged?.units?.find(unit => unit.id === id)
          : arranged?.items?.find((item: {id: string}) => item.id === id));
  }
  // A pigtail's run is named by the sections it stands for, `S1+S2`.
  if (one.kind === "section") return one.id.split("+").every(id => !!merged.harnesses.get(one.scope)?.segments?.[id]);
  // A boundary is never kept: the index has no "boundary" kind to look in.
  return one.kind !== "boundary" && merged[one.kind].has(one.id);
}
export function setFreshness(next: Freshness) {
  if (PF.stable(next) !== PF.stable(freshness.value)) freshness.value = next;
}

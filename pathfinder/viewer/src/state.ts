/* The viewer's state: every piece of it a signal, here and nowhere else.
 *
 * What the reader is looking at (the scope, the view, the domain), what
 * they picked (the selection), what they follow (a node, a wire or a
 * signal), what is marked for them (by an agent), and the build itself.
 * An action (actions.ts) sets these and does nothing else; the panels and
 * the drawings read them, and redraw when one they read changes. Nothing
 * here touches the page.
 */
import {computed, signal} from "@preact/signals";
import type {Built, Comment, Sheet} from "./design.gen.ts";
import * as PF from "./model.ts";

/** The question being asked of a scope. */
export type View = "schematic" | "layout" | "scene" | "bom" | "source" | "validation";
/** Each view by the word its tab says. */
export const VIEWS: Record<View, string> = {
  schematic: "Schematic",
  layout: "Layout",
  scene: "3D",
  bom: "BOM",
  source: "Source",
  validation: "Validation",
};
/** The views that answer with a table or a text rather than a drawing. */
export const REPORTS: ReadonlySet<View> = new Set(["bom", "source", "validation"]);
export const isView = (name: unknown): name is View => typeof name === "string" && Object.hasOwn(VIEWS, name);

export type Domain = PF.Domain;

/** One thing the sidebar describes and the drawing marks. */
export type Selection =
  | {kind: "none"}
  | {kind: "instances" | "ports" | "nets" | "connections" | "nodes" | "boundary"; id: string}
  | {kind: "section" | "mounting"; id: string; scope: string};
export type SelectionKind = Selection["kind"];
export const NOTHING: Selection = {kind: "none"};

/** What is followed, and everything it lights: one node named by one of
 * its nets, one conductor alone, or one signal. */
export interface Trace {
  kind: "nets" | "connections" | "signals";
  id: string;
  snapshot: "current" | "previous";
  nets: ReadonlySet<string>;
  ports: ReadonlySet<string>;
  connections: ReadonlySet<string>;
  instances: ReadonlySet<string>;
}

/** Whether what is shown is the latest build of the sheets. */
export interface Freshness {
  state: "offline" | "checking" | "ready" | "unknown" | "building" | "failed" | "unavailable";
  error?: string;
  revision?: string;
}

/** The sheets the design was written in, by module type. */
export type Sources = Record<string, Sheet>;

/** The build shown, the one it is compared with, and its sheets. */
export interface Build {
  design: Built;
  previous: Built | null;
  sources: Sources;
}

export const build = signal<Build>({
  design: {version: PF.IR_VERSION, root: "", instances: [], ports: [], nets: [], connections: []} as unknown as Built,
  previous: null,
  sources: {},
});

/** The build indexed, alone and merged with the one before, and what
 * changed between them. */
export const indexes = computed(() => {
  const {design, previous} = build.value;
  const current = PF.index(design);
  const old = previous ? PF.index(previous) : null;
  const merged = PF.index(PF.union(previous, design));
  const changes = PF.compare(previous, design);
  const affected = new Set<string>();
  for (const kind of PF.kinds)
    for (const id of changes[kind].keys()) {
      const owners =
        kind === "nodes"
          ? (merged.nodes.get(id)?.ports || []).map(port => merged.ports.get(port)?.instance)
          : [owner(merged, kind, id)];
      for (let path of owners)
        while (path) {
          affected.add(path);
          path = merged.instances.get(path)?.parent;
        }
    }
  return {current, old, merged, changes, affected};
});

/** The instance a record stands at: an instance itself, a port's part,
 * the owner of a net or a connection, the part on a node's first port. */
export function owner(merged: PF.Index, kind: PF.Kind, id: string): string | null | undefined {
  switch (kind) {
    case "instances":
      return id;
    case "ports":
      return merged.ports.get(id)?.instance;
    case "nets":
      return merged.nets.get(id)?.owner;
    case "connections":
      return merged.connections.get(id)?.owner;
    case "nodes":
      return merged.ports.get(merged.nodes.get(id)?.ports[0] ?? "")?.instance;
  }
}

export const scope = signal("");
export const selected = signal<Selection>(NOTHING);
export const view = signal<View>("schematic");
/** The last drawing (not a report) shown: what a link from a report draws in. */
export const lastDrawing = signal<View>("schematic");
/** The schematic's domain, where the scope has both. */
export const domain = signal<Domain>("electrical");
export const followed = signal<Trace | null>(null);
/** The browser of modules: whether it is open, and what its search asks. */
export const browsing = signal(false);
export const searchText = signal("");
/** The modules the browser shows opened. */
export const expanded = signal<ReadonlySet<string>>(new Set());
/** Which modules the reader drew open or closed in place, against what
 * their sheets state. Kept nowhere: a reload shows the authored default. */
export const opened = signal<ReadonlyMap<string, boolean>>(new Map());
export const freshness = signal<Freshness>({state: "checking"});
/** The page's theme. Dark is the default; light is the reader's choice. */
export const theme = signal<"dark" | "light">("dark");

/** What `pf watch` keeps of the comments: every one, and which sessions
 * it can start. Null where nothing keeps them (a file, the site). */
export interface Served {
  version: number;
  file?: string | null;
  comments: Comment[];
  sessions?: {t3?: boolean; agent?: boolean};
}
export const served = signal<Served | null>(null);
/** The trace dialog: whether it is open, and whether it draws or lists. */
export const traceOpen = signal(false);
export const traceShows = signal<"drawing" | "table">("drawing");
/** Items an agent (or the reader) marked to be seen together, by build id:
 * instance paths, net, port and connection ids. */
export const marked = signal<ReadonlySet<string>>(new Set());
/** A report's own state (sort, filter, scroll), per scope and view. A
 * report keeps what it reads there as it goes (its scroll, the file it
 * shows); a change it wants drawn goes through `updateReport`, which
 * counts it here. */
export const reports = new Map<string, ReportState>();
export const reportsChanged = signal(0);

export interface ValidationState {
  sort: string;
  outcome: string;
  descending: boolean;
  expanded: string | null;
  retained: unknown;
  top: number;
  left: number;
}
export interface SourceState {
  top: number;
  left: number;
  lines: [number, number] | null;
  reveal: boolean;
  file: string | null;
  back: unknown[];
  composing: unknown;
}
export interface BomState {
  sort: string;
  descending: boolean;
  collapsed: ReadonlySet<string>;
  top: number;
  left: number;
}
export type ReportState = ValidationState | SourceState | BomState;

export const reportKey = (path: string, name: View) => JSON.stringify([path, name]);
export function freshReport(name: View): ReportState {
  return name === "validation"
    ? {sort: "outcome", outcome: "all", descending: false, expanded: null, retained: null, top: 0, left: 0}
    : name === "source"
      ? {top: 0, left: 0, lines: null, reveal: false, file: null, back: [], composing: null}
      : {sort: "part", descending: false, collapsed: new Set(), top: 0, left: 0};
}

/** The domains the scope's schematic has. */
export const scopeDomains = computed(() => PF.instanceDomains(indexes.value.merged, scope.value) as Domain[]);
/** The domain the schematic shows: the chosen one where the scope has
 * both, else the one it has. */
export const shownDomain = computed<Domain>(() => {
  const has = scopeDomains.value;
  return has.length === 1 ? has[0] : domain.value;
});
export const shownDomains = computed<ReadonlySet<Domain>>(() =>
  view.value === "schematic" ? new Set([shownDomain.value]) : new Set(PF.DOMAINS),
);

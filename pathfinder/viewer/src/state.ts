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
import type {
  JsonValue,
  Built,
  Comment,
  CommentTarget,
  DuctUse,
  OnFace,
  RailItem,
  RailUse,
  Sheet,
} from "./design.gen.ts";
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
  | {kind: "section"; id: string; scope: string}
  | {kind: "mounting"; id: string; scope: string; what: string; record: MountingRecord};
/** Mounting hardware picked on a cabinet's plate, as the layout read it: a
 * duct, a rail, or an item on a rail or on the plate. */
export type MountingRecord =
  | ({kind: "duct"; id: string} & DuctUse)
  | ({kind: "rail"; id: string} & RailUse)
  | ({kind: "item"} & (RailItem | Pick<OnFace, "id" | "part">))
  | {kind: "unit"; id: string; part?: JsonValue; label?: string};
export type SelectionKind = Selection["kind"];
export const NOTHING: Selection = {kind: "none"};

/** What is followed, and everything it lights: one node named by one of
 * its nets, a port's immediate connections, one conductor, or one signal. */
export interface Trace {
  /** One starting net per circuit, also used to name a multi-level trace. */
  rootNets?: string[];
  /** The exact local highlight to restore when leaving a full node. */
  direct?: Trace;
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
  /** The viewer the build's page is assembled with. */
  viewer?: string;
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
/** Which selection the current drawing can locate, once it has rendered. */
export const drawnPart = signal<string | null>(null);
export const view = signal<View>("schematic");
/** The last drawing (not a report) shown: what a link from a report draws in. */
export const lastDrawing = signal<View>("schematic");
/** The preferred domain for the schematic and the selection's details. */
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
/** Interfaces opened to inspect individual wires on the schematic. */
export const openInterfaces = signal<ReadonlySet<string>>(new Set());
export const freshness = signal<Freshness>({state: "checking"});
export {theme} from "./theme.tsx";

/** What `pf watch` keeps of the comments: every one, and which sessions
 * it can start. Null where nothing keeps them (a file, the site). */
export interface Served {
  version: number;
  file?: string | null;
  comments: Comment[];
  /** Where a T3 Code thread is started, where `pf watch --t3` allows
   * one, and the agent a copied command starts. */
  sessions?: {t3?: "here" | "worktree" | null; agent?: string};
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
  query: string;
  toggled: Set<string>;
  sort: string;
  outcome: string;
  descending: boolean;
  expanded: string | null;
  retained: unknown;
  top: number;
  left: number;
}
/** Lines of a sheet picked in Source: from the first to the last, the one
 * a shift-click extends from, and the column a name led to. */
export interface SourceLines {
  from: number;
  to: number;
  anchor: number;
  column?: number;
}
export interface SourceState {
  top: number;
  left: number;
  lines: SourceLines | null;
  /** Bring the lines picked into view when the sheet is drawn next. */
  reveal: boolean;
  /** A file a name led to, or null for the open module's own sheet. */
  file: string | null;
  /** Where each name followed was read: what Back returns to. */
  back: {file: string | null; lines: SourceLines | null; top: number}[];
  /** The comment being written under lines, and what is typed in it. */
  composing: {file: string; from: number; to: number; draft: string; focus: boolean} | null;
}
export interface BomState {
  sort: string;
  descending: boolean;
  filter: string;
  expandedRows: ReadonlySet<string>;
  top: number;
  left: number;
}
export type ReportState = ValidationState | SourceState | BomState;

export const reportKey = (path: string, name: View) => JSON.stringify([path, name]);
export function freshReport(name: View): ReportState {
  return name === "validation"
    ? {
        sort: "outcome",
        outcome: "attention",
        query: "",
        toggled: new Set<string>(),
        descending: false,
        expanded: null,
        retained: null,
        top: 0,
        left: 0,
      }
    : name === "source"
      ? {top: 0, left: 0, lines: null, reveal: false, file: null, back: [], composing: null}
      : {sort: "part", descending: false, filter: "", expandedRows: new Set(), top: 0, left: 0};
}

/** The domains the scope's schematic has. */
export const scopeDomains = computed(() => PF.instanceDomains(indexes.value.merged, scope.value) as Domain[]);
/** The domain the schematic and inspector show: the chosen one where the scope has it,
 * else the first the scope has. */
export const shownDomain = computed<Domain>(() => {
  const has = scopeDomains.value;
  return has.length === 0 || has.includes(domain.value) ? domain.value : has[0];
});
/** Physical drawings keep the complete assembly in view. */
export const shownDomains = computed<ReadonlySet<Domain>>(() =>
  view.value === "schematic" ? new Set([shownDomain.value]) : new Set(PF.DOMAINS),
);

// --- The sidebar ----------------------------------------------------------------
// What the reader chose in the sidebar. Each is the reader's, not the
// selection's, and carries over to the next selection.

/** The first tab of a selection, whatever it is called (Pinout, IO,
 * Ends, Connections, Carries): the tab of what the selection is made of. */
export const FIRST_TAB = "first";
/** The tab the reader chose last, and the selection it was chosen on: a
 * tab is kept where it has something to show, and a dimmed one only for
 * the selection it was pressed on. */
export const sidebarTab = signal<{tab: string; on: string | null}>({tab: FIRST_TAB, on: null});
/** What the sidebar's picture shows: the layout or the 3D. */
export const pictureShows = signal<"layout" | "3d">("layout");
/** The side every part with sides is shown from, its Pinout table and its
 * drawing together: the kind of its view, `mating-face` or `wire-entry`. */
export const partSide = signal<string>("mating-face");
/** The face of a part the reader chose, by part, where its faces are no
 * sides: for example, a moulded cable's two ends. */
export const faceChosen = signal<ReadonlyMap<string, string>>(new Map());
/** Which of a part's models its 3D shows, by part: the part with what is
 * fitted to it, the part alone, or one fitted part alone. */
export const solidChosen = signal<ReadonlyMap<string, string>>(new Map());
/** The rows whose node's other signals are listed under them, by row. */
export const signalsListed = signal<ReadonlySet<string>>(new Set());
/** The groups of a table the reader closed, by part and group. */
export const groupsClosed = signal<ReadonlySet<string>>(new Set());

// --- Source and comments -----------------------------------------------------
/** The lines the + beside a number is being dragged over, in a file of
 * Source: picked as it goes, and commented on where it is let go. */
export const sourceDrag = signal<{file: string; from: number; to: number} | null>(null);
/** What Source said last, of a file it opened in the reader's editor, and
 * of the comment being written under lines. The view drawn again says
 * nothing until it is asked again. */
export const sourceSaid = signal("");
export const writerSaid = signal("");
/** Whether the list of comments is open. */
export const commentsOpen = signal(false);
/** What the comment being written in the composer is about, while it is
 * open; what is typed in it, and what it said of the last try to save. */
export const composing = signal<CommentTarget | null>(null);
export const composerText = signal("");
export const composerSaid = signal("");
/** Whether the list shows the resolved comments too. */
export const showResolved = signal(false);
/** The comments chosen in the list for a session, by id. */
export const checkedComments = signal<ReadonlySet<number>>(new Set());
/** The session the list started last, or why it could not. */
export type SessionStarted =
  | {via: "t3"; thread: string; link?: string | null}
  | {via: "command"; command: string; copied: boolean}
  | {via: "error"; error: string};
export const lastSession = signal<SessionStarted | null>(null);

// --- The sidebar's edges ---------------------------------------------------------
// The lengths the reader dragged the sidebar's edges to, in px, kept between
// selections and reloads. Null is the stylesheet's own length.

/** The sidebar's width, as its left edge was dragged. */
export const sidebarWidth = signal<number | null>(null);
/** The height of the sidebar's picture, as its upper edge was dragged. */
export const pictureHeight = signal<number | null>(null);

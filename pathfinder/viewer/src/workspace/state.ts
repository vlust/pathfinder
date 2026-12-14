/* The workspace's state: what `pf develop` says of the project, and what the
 * person has in front of them. Every piece is a signal; the views read
 * them and redraw when one they read changes.
 */
import {computed, signal} from "@preact/signals";
import type {CommentTarget} from "../design.gen.ts";

// --- What the server says ----------------------------------------------------
export type BuildState = "waiting" | "building" | "ready" | "failed";
/** How a design's build differs from the commit compared with, counted. */
export interface Counted {
  records: number;
  added: number;
  removed: number;
  changed: number;
  findings: number;
}
export interface DesignSummary {
  name: string;
  /** Its root sheet, from the project's folder. */
  root: string;
  /** The path of its root instance, once it has built. */
  instance: string | null;
  empty: boolean;
  state: BuildState;
  error: string | null;
  changes: Counted | null;
  findings: {fail: number; insufficient: number} | null;
  /** The commit it is compared with, once it is. */
  base: string | null;
}
export interface LibrarySummary {
  name: string;
  root: string;
  version: number;
}
export interface Base {
  reference: string;
  commit: string;
  subject: string;
}
export interface Summary {
  version: 1;
  revision: number;
  project: {name: string; path: string};
  trouble: string | null;
  git: {branch: string | null; reference: string; base: Base | null; files: number} | null;
  focus: string | null;
  designs: DesignSummary[];
  loadingLibraries: boolean;
  libraries: LibrarySummary[];
  sessions: {t3: "here" | "worktree" | null; agent: string};
}

export interface FileChange {
  path: string;
  status: "added" | "deleted" | "renamed" | "modified";
  from?: string;
  additions: number;
  deletions: number;
  binary: boolean;
  patch: string;
  untracked: boolean;
}
export interface FieldChange {
  field: string;
  old: unknown;
  new: unknown;
}
export interface RecordChange {
  kind: "instance" | "port" | "net" | "connection" | "type";
  id: string;
  change: "added" | "removed" | "changed";
  fields?: FieldChange[];
}
export interface FindingChange {
  id: string;
  check: string;
  message: string;
  subjects: string[];
  before: string | null;
  after: string | null;
}
export interface DesignChanges {
  base: string | null;
  records: RecordChange[];
  findings: FindingChange[];
}
export interface Changes {
  base: Base | null;
  reference: string;
  files: FileChange[];
  designs: Record<string, DesignChanges | null>;
  folders: {design: string; folder: string}[];
}

export interface Session {
  via: "t3" | "command";
  thread?: string;
  link?: string | null;
}
export interface WorkspaceComment {
  id: number;
  design: string;
  label: string;
  text: string;
  on: CommentTarget;
  state: "open" | "sent" | "resolved";
  created: number;
  session?: Session;
}
export interface ThreadInfo {
  title: string;
  status: string;
  link: string | null;
  updated: string | null;
}
export interface Threads {
  comments: WorkspaceComment[];
  sessions: {t3: "here" | "worktree" | null; agent: string};
}
export interface Message {
  role: "user" | "assistant" | string;
  text: string;
}
export interface Shown {
  thread: ThreadInfo & {id: string};
  messages: Message[];
}

export const summary = signal<Summary | null>(null);
/** Whether the server answers: false while it is restarting or gone. */
export const reachable = signal(true);
export const changes = signal<Changes | null>(null);
export const threads = signal<Threads | null>(null);

// --- What the person has in front of them --------------------------------
export type Environment = "design" | "library" | "changes";
export const environment = signal<Environment>("design");
export const design = signal<string | null>(null);
export const library = signal<string | null>(null);
export const designs = computed(() => summary.value?.designs ?? []);
export const libraries = computed(() => summary.value?.libraries ?? []);
export const current = computed(() => designs.value.find(one => one.name === design.value));
export const threadsOpen = signal(false);
export const comments = computed(() => (threads.value?.comments ?? []).filter(one => one.design === design.value));
export const session = computed(() => comments.value.find(one => one.session?.thread)?.session);
export const pending = computed(() => comments.value.filter(one => !one.session && one.state === "open"));

// A draft and any in-flight send stay with their design, even if the drawer closes.
export interface Target {
  on: CommentTarget;
  label: string;
}
function draft() {
  return {
    text: signal(""),
    target: signal<Target | null>(null),
    busy: signal(false),
    error: signal(""),
    command: signal(""),
    refresh: signal(0),
  };
}
const drafts = new Map<string, ReturnType<typeof draft>>();
export function forDesign(name: string) {
  let one = drafts.get(name);
  if (!one) {
    one = draft();
    drafts.set(name, one);
  }
  return one;
}
export function compose(name: string, target?: Target) {
  if (design.value !== name) return;
  if (target) forDesign(name).target.value = target;
  threadsOpen.value = true;
  requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>(".reply textarea")?.focus());
}

export const picked = signal<{design: string; kind: string; id: string} | null>(null);
export const scrolledTo = signal<{path: string; line: number} | null>(null);
export const said = signal<{text: string; error?: boolean} | null>(null);
export const receipt = signal<{design: string; sent: boolean} | null>(null);
export const delta = computed(() => (design.value ? changes.value?.designs[design.value] : null));
export const records = computed(() => (delta.value?.records.length ?? 0) + (delta.value?.findings.length ?? 0));

/** The design a file of the project is a sheet of: the one whose root's
 * folder holds it, the deepest where several do. Its label is its path
 * from that folder, as the build names it. */
export function sheetOf(path: string): {design: string; label: string} | null {
  const root = designs.value.find(one => one.root === path);
  if (root) return {design: root.name, label: path.split("/").at(-1)!};
  if (path === "pathfinder.json") return null;
  let best: {design: string; folder: string} | null = null;
  for (const one of changes.value?.folders ?? []) {
    const inside = one.folder === "" || path.startsWith(`${one.folder}/`);
    if (
      inside &&
      (!best || one.folder.length > best.folder.length || (one.folder === best.folder && one.design === design.value))
    )
      best = one;
  }
  if (!best) return null;
  return {design: best.design, label: best.folder ? path.slice(best.folder.length + 1) : path};
}
/** The file of the project a design's sheet is, by its label. */
export function fileOf(design: string, label: string): string {
  const folder = changes.value?.folders.find(one => one.design === design)?.folder ?? "";
  return folder ? `${folder}/${label}` : label;
}

// Shared files, such as the manifest, stay visible after this design's own sheets.
export const files = computed(() => {
  const own: FileChange[] = [],
    shared: FileChange[] = [];
  for (const file of changes.value?.files ?? []) {
    const sheet = sheetOf(file.path);
    if (!sheet) shared.push(file);
    else if (sheet.design === design.value) own.push(file);
  }
  return [...own, ...shared];
});

// A diff only takes the place of the drawing when there are files to read.
export const showingDiff = computed(() => environment.value === "changes" && files.value.length > 0);

export function showDrawing() {
  environment.value = "design";
  if (matchMedia("(max-width:1050px)").matches) threadsOpen.value = false;
}

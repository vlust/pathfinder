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
  threads: Record<string, ThreadInfo>;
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
/** The environments of the rail. Simulation is named, not built yet. */
export type Environment = "design" | "library" | "changes" | "simulation";
export const environment = signal<Environment>("design");
export const design = signal<string | null>(null);
export const library = signal<string | null>(null);
/** Whether the threads are open beside the environment, and which one. */
export const threadsOpen = signal(false);
/** A conversation is the comments one session was given: its key is the
 * thread's id, or `<design>#<comment>` for a comment no session has. */
export const conversation = signal<string | null>(null);
export const showResolved = signal(false);
/** The comments chosen to start one thread on. */
export const chosen = signal<ReadonlySet<string>>(new Set());
export const theme = signal<"dark" | "light">("dark");

// --- Changes --------------------------------------------------------------------
/** The design whose drawing the changes show, and the record picked in the
 * list, which the drawing selects and the sheets scroll to. */
export const reviewing = signal<string | null>(null);
export const picked = signal<{design: string; kind: string; id: string} | null>(null);
/** A file of the diff scrolled to, and the line: where a record is written. */
export const scrolledTo = signal<{path: string; line: number} | null>(null);
export const commitMessage = signal("");
export const said = signal<{text: string; error?: boolean} | null>(null);
/** The files left out of the next commit, by path. */
export const leftOut = signal<ReadonlySet<string>>(new Set());
/** Lines of a diff being asked about: the file, the new side's lines. */
export const asking = signal<{path: string; from: number; to: number; text: string} | null>(null);

// --- Derived --------------------------------------------------------------------
export const designs = computed(() => summary.value?.designs ?? []);
export const libraries = computed(() => summary.value?.libraries ?? []);
/** The comments a conversation holds, by its key. */
export const conversations = computed(() => {
  const all = new Map<string, WorkspaceComment[]>();
  for (const comment of threads.value?.comments ?? []) {
    const key = conversationKey(comment);
    all.set(key, [...(all.get(key) ?? []), comment]);
  }
  return all;
});
export const conversationKey = (comment: WorkspaceComment) =>
  comment.session?.thread ? comment.session.thread : `${comment.design}#${comment.id}`;
/** The comments not dealt with yet, which the rail counts. */
export const openComments = computed(() => (threads.value?.comments ?? []).filter(one => one.state !== "resolved"));

/** The design a file of the project is a sheet of: the one whose root's
 * folder holds it, the deepest where several do. Its label is its path
 * from that folder, as the build names it. */
export function sheetOf(path: string): {design: string; label: string} | null {
  let best: {design: string; folder: string} | null = null;
  for (const one of changes.value?.folders ?? []) {
    const inside = one.folder === "" || path.startsWith(`${one.folder}/`);
    if (inside && (!best || one.folder.length > best.folder.length)) best = one;
  }
  if (!best) return null;
  return {design: best.design, label: best.folder ? path.slice(best.folder.length + 1) : path};
}
/** The file of the project a design's sheet is, by its label. */
export function fileOf(design: string, label: string): string {
  const folder = changes.value?.folders.find(one => one.design === design)?.folder ?? "";
  return folder ? `${folder}/${label}` : label;
}
